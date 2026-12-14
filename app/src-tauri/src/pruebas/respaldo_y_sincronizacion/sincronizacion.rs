use super::*;
use crate::domain::ErrorDominio;
use crate::sincronizacion_personal::{
    AlmacenSecretosSo, CLAVE_SECRETO_FRASE, CLAVE_SECRETO_GIT_TOKEN, CredencialesGit,
    limpiar_configuracion_sync, obtener_estado_config_sync,
};
use std::collections::HashSet;

/// Recorre un directorio y agrega todas las rutas de archivos encontradas.
fn recolectar_archivos_recursivo(dir: &Path, salida: &mut Vec<PathBuf>) {
    let Ok(entradas) = std::fs::read_dir(dir) else {
        return;
    };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if ruta.is_dir() {
            recolectar_archivos_recursivo(&ruta, salida);
        } else if ruta.is_file() {
            salida.push(ruta);
        }
    }
}

/// Lista los nombres de scripts temporales de GIT_ASKPASS presentes en el directorio temporal.
fn listar_scripts_askpass_en_temp() -> HashSet<String> {
    let Ok(entradas) = std::fs::read_dir(std::env::temp_dir()) else {
        return HashSet::new();
    };
    entradas
        .flatten()
        .filter_map(|entrada| {
            let nombre = entrada.file_name().to_string_lossy().to_string();
            if nombre.starts_with("cc_askpass_") {
                Some(nombre)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn publicacion_fallida_no_marca_lote_local_como_leido() {
    struct FalloPublicacion(TransporteMemoria);
    impl TransporteSincronizacion for FalloPublicacion {
        fn preparar(&mut self) -> Result<(), ErrorTransporte> {
            self.0.preparar()
        }
        fn listar_lotes(&self) -> Result<Vec<ReferenciaLote>, ErrorTransporte> {
            self.0.listar_lotes()
        }
        fn leer_lote(&self, lote: &ReferenciaLote) -> Result<Vec<u8>, ErrorTransporte> {
            self.0.leer_lote(lote)
        }
        fn escribir_lote(
            &mut self,
            dispositivo: &str,
            nombre: &str,
            datos: &[u8],
        ) -> Result<(), ErrorTransporte> {
            self.0.escribir_lote(dispositivo, nombre, datos)
        }
        fn publicar(
            &mut self,
            _: &str,
        ) -> Result<crate::sincronizacion_personal::ResultadoPublicacion, ErrorTransporte> {
            Err(ErrorTransporte::DestinoInaccesible("fallo simulado".into()))
        }
    }
    let dir = DirTemp::nuevo("fallo_publicacion");
    let mut repo = bd_en(dir.path(), "origen");
    crear_cuenta_y_movimientos_base(&mut repo);
    let mut transporte = FalloPublicacion(TransporteMemoria::nuevo());
    assert!(
        ejecutar_sincronizacion_personal(
            &mut repo,
            &mut transporte,
            "destino",
            FRASE_PRUEBA,
            ParametrosKdf::para_pruebas()
        )
        .is_err()
    );
    assert!(repo.lotes_leidos_destino("destino").unwrap().is_empty());
    assert!(repo.eventos_enviados_destino("destino").unwrap().is_empty());
    let mut recuperacion = transporte.0;
    ejecutar_sincronizacion_personal(
        &mut repo,
        &mut recuperacion,
        "destino",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    let mut otro = bd_en(dir.path(), "otro");
    ejecutar_sincronizacion_personal(
        &mut otro,
        &mut recuperacion,
        "destino",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(otro.obtener_eventos().unwrap().len(), 3);
}

// =========================================================
// 3. CONTRATO COMÚN PARA LOS 3 ADAPTADORES DE TRANSPORTE (RNF-14, RNF-15)
//    + CONVERGENCIA DEL EJEMPLO 2.6 EN AMBOS ÓRDENES + INCREMENTALIDAD (RNF-10)
// =========================================================

/// Prueba de contrato que TODOS los adaptadores de TransporteSincronizacion deben superar:
/// - Lectura/escritura por carpeta de dispositivo sin sobrescribir lotes inmutables
/// - Convergencia exacta tipo Ejemplo 2.6 (laptop y teléfono offline) en ambos órdenes
/// - Sincronización idempotente (repetir = 0 enviados, 0 recibidos)
/// - Solo envía eventos nuevos (RNF-10)
/// - Unión de un tercer dispositivo nuevo trae todo el libro
fn ejecutar_contrato_transporte<F, T>(mut crear_transporte: F, orden_telefono_primero: bool)
where
    F: FnMut(&str) -> T,
    T: TransporteSincronizacion,
{
    let dir = DirTemp::nuevo("contrato");
    let mut laptop = bd_en(dir.path(), "laptop");
    let mut telefono = bd_en(dir.path(), "telefono");
    let mut tablet_nueva = bd_en(dir.path(), "tablet_nueva");

    // Estado inicial compartido: Efectivo USD con saldo 151.67
    let cid = crear_cuenta_y_movimientos_base(&mut laptop);
    let (base_bytes, _, _) =
        exportar_bytes(&laptop, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    importar_bytes(&mut telefono, &base_bytes, None).unwrap();

    // Primera sincronización base para que ambos partan con los 3 eventos ya publicados en destino
    let mut t_l = crear_transporte("laptop");
    let mut t_t = crear_transporte("telefono");
    let clave_dest = "destino-contrato";

    ejecutar_sincronizacion_personal(
        &mut laptop,
        &mut t_l,
        clave_dest,
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    ejecutar_sincronizacion_personal(
        &mut telefono,
        &mut t_t,
        clave_dest,
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();

    // Sin conexión, laptop registra almuerzo 20.00 y café 5.00 (-> 126.67)
    let id_laptop = laptop.dispositivo_id().unwrap();
    ejecutar_registrar_movimiento(
        &mut laptop,
        RegistrarMovimiento {
            cuenta_id: &cid,
            tipo_str: "gasto",
            monto_str: "20.00",
            fecha_str: "2026-11-24",
            categoria_str: "Alimentación",
            nota_opt: Some("Almuerzo".into()),
            dispositivo_id: &id_laptop,
        },
    )
    .unwrap();
    ejecutar_registrar_movimiento(
        &mut laptop,
        RegistrarMovimiento {
            cuenta_id: &cid,
            tipo_str: "gasto",
            monto_str: "5.00",
            fecha_str: "2026-11-24",
            categoria_str: "Alimentación",
            nota_opt: Some("Café".into()),
            dispositivo_id: &id_laptop,
        },
    )
    .unwrap();
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&laptop, &cid)
            .unwrap()
            .saldo_actual,
        "126.67"
    );

    // Sin conexión, teléfono registra ingreso 50.00 y gasto 10.00 (-> 191.67)
    let id_tel = telefono.dispositivo_id().unwrap();
    ejecutar_registrar_movimiento(
        &mut telefono,
        RegistrarMovimiento {
            cuenta_id: &cid,
            tipo_str: "ingreso",
            monto_str: "50.00",
            fecha_str: "2026-11-24",
            categoria_str: "Ventas",
            nota_opt: None,
            dispositivo_id: &id_tel,
        },
    )
    .unwrap();
    ejecutar_registrar_movimiento(
        &mut telefono,
        RegistrarMovimiento {
            cuenta_id: &cid,
            tipo_str: "gasto",
            monto_str: "10.00",
            fecha_str: "2026-11-24",
            categoria_str: "Transporte",
            nota_opt: None,
            dispositivo_id: &id_tel,
        },
    )
    .unwrap();
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&telefono, &cid)
            .unwrap()
            .saldo_actual,
        "191.67"
    );

    // Sincronizar en el orden indicado (RNF-10: solo envía 2 eventos nuevos por dispositivo)
    if !orden_telefono_primero {
        let inf1 = ejecutar_sincronizacion_personal(
            &mut laptop,
            &mut t_l,
            clave_dest,
            FRASE_PRUEBA,
            ParametrosKdf::para_pruebas(),
        )
        .unwrap();
        assert_eq!(inf1.enviados, 2);
        assert_eq!(inf1.recibidos, 0);

        let inf2 = ejecutar_sincronizacion_personal(
            &mut telefono,
            &mut t_t,
            clave_dest,
            FRASE_PRUEBA,
            ParametrosKdf::para_pruebas(),
        )
        .unwrap();
        assert_eq!(inf2.enviados, 2);
        assert_eq!(inf2.recibidos, 2);

        let inf3 = ejecutar_sincronizacion_personal(
            &mut laptop,
            &mut t_l,
            clave_dest,
            FRASE_PRUEBA,
            ParametrosKdf::para_pruebas(),
        )
        .unwrap();
        assert_eq!(inf3.enviados, 0);
        assert_eq!(inf3.recibidos, 2);
    } else {
        let inf1 = ejecutar_sincronizacion_personal(
            &mut telefono,
            &mut t_t,
            clave_dest,
            FRASE_PRUEBA,
            ParametrosKdf::para_pruebas(),
        )
        .unwrap();
        assert_eq!(inf1.enviados, 2);
        assert_eq!(inf1.recibidos, 0);

        let inf2 = ejecutar_sincronizacion_personal(
            &mut laptop,
            &mut t_l,
            clave_dest,
            FRASE_PRUEBA,
            ParametrosKdf::para_pruebas(),
        )
        .unwrap();
        assert_eq!(inf2.enviados, 2);
        assert_eq!(inf2.recibidos, 2);

        let inf3 = ejecutar_sincronizacion_personal(
            &mut telefono,
            &mut t_t,
            clave_dest,
            FRASE_PRUEBA,
            ParametrosKdf::para_pruebas(),
        )
        .unwrap();
        assert_eq!(inf3.enviados, 0);
        assert_eq!(inf3.recibidos, 2);
    }

    // Ambos convergen exactamente a 7 eventos y saldo 166.67
    assert_eq!(laptop.obtener_eventos().unwrap().len(), 7);
    assert_eq!(telefono.obtener_eventos().unwrap().len(), 7);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&laptop, &cid)
            .unwrap()
            .saldo_actual,
        "166.67"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&telefono, &cid)
            .unwrap()
            .saldo_actual,
        "166.67"
    );

    // Repetir sincronización no cambia nada (0 enviados, 0 recibidos)
    let inf_rep_l = ejecutar_sincronizacion_personal(
        &mut laptop,
        &mut t_l,
        clave_dest,
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(inf_rep_l.enviados, 0);
    assert_eq!(inf_rep_l.recibidos, 0);

    // Un dispositivo nuevo (tablet) se une configurando mismo destino y frase -> trae todo el libro
    let mut t_tab = crear_transporte("tablet");
    let inf_tab = ejecutar_sincronizacion_personal(
        &mut tablet_nueva,
        &mut t_tab,
        clave_dest,
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(inf_tab.enviados, 0);
    assert_eq!(inf_tab.recibidos, 7);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&tablet_nueva, &cid)
            .unwrap()
            .saldo_actual,
        "166.67"
    );
    assert_eq!(
        ejecutar_listar_cuentas(&tablet_nueva)
            .unwrap()
            .cuentas
            .len(),
        1
    );

    // Verifica que un lote existente no puede sobrescribirse (inmutabilidad de lotes)
    let lotes = t_tab.listar_lotes().unwrap();
    assert!(!lotes.is_empty());
    let primero = &lotes[0];
    let err_sobrescribir = t_tab.escribir_lote(
        &primero.dispositivo_id,
        &primero.nombre_archivo,
        b"alteracion",
    );
    assert!(err_sobrescribir.is_err());
}

#[test]
fn contrato_transporte_memoria_ambos_ordenes_y_privacidad() {
    let mem1 = TransporteMemoria::nuevo();
    ejecutar_contrato_transporte(|_| mem1.clone(), false);

    // Todos los lotes almacenados en el destino están cifrados y no revelan datos del libro
    for bytes in mem1.todos_los_bytes() {
        assert!(es_archivo_cifrado(&bytes));
        let texto = String::from_utf8_lossy(&bytes);
        assert!(!texto.contains("Efectivo USD"));
        assert!(!texto.contains("Almuerzo"));
        assert!(!texto.contains(FRASE_PRUEBA));
    }

    let mem2 = TransporteMemoria::nuevo();
    ejecutar_contrato_transporte(|_| mem2.clone(), true);
}

#[test]
fn contrato_transporte_carpeta_compartida_ambos_ordenes_y_escritura_atomica() {
    let dir1 = DirTemp::nuevo("carpeta_1");
    ejecutar_contrato_transporte(
        |_| TransporteCarpeta::nuevo(dir1.path().to_path_buf()),
        false,
    );

    // Verificar que los archivos .tmp-* son ignorados (nunca se lee un archivo a medio escribir)
    let disp_dir = dir1.path().join("dispositivos").join("otro-disp");
    std::fs::create_dir_all(&disp_dir).unwrap();
    std::fs::write(disp_dir.join(".lote.tmp-incompleto"), b"basura parcial").unwrap();
    let tc = TransporteCarpeta::nuevo(dir1.path().to_path_buf());
    let lotes = tc.listar_lotes().unwrap();
    assert!(
        lotes
            .iter()
            .all(|l| !l.nombre_archivo.starts_with('.') && l.nombre_archivo.ends_with(".ccsync"))
    );

    let dir2 = DirTemp::nuevo("carpeta_2");
    ejecutar_contrato_transporte(
        |_| TransporteCarpeta::nuevo(dir2.path().to_path_buf()),
        true,
    );
}

#[test]
fn contrato_git_nativo_entre_dispositivos_en_ambos_ordenes() {
    for orden_tel_primero in [false, true] {
        let dir = DirTemp::nuevo("git_nativo_contrato");
        let remoto = dir.path().join("remoto.git");
        assert!(
            Command::new("git")
                .args(["init", "--bare", remoto.to_str().unwrap()])
                .status()
                .unwrap()
                .success()
        );
        let url = remoto.to_string_lossy().to_string();
        ejecutar_contrato_transporte(
            |nombre| {
                crate::sincronizacion_personal::git_nativo::TransporteGitNativo::nuevo(
                    url.clone(),
                    "main".into(),
                    dir.path().join(format!("clon_{nombre}")),
                    None,
                )
            },
            orden_tel_primero,
        );
    }
}

#[test]
fn git_nativo_no_guarda_credenciales_en_configuracion() {
    use crate::sincronizacion_personal::git_nativo::TransporteGitNativo;
    let dir = DirTemp::nuevo("git_nativo_privacidad");
    let remoto = dir.path().join("remoto.git");
    assert!(
        Command::new("git")
            .args(["init", "--bare", remoto.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    let clon = dir.path().join("clon");
    let mut transporte = TransporteGitNativo::nuevo(
        remoto.to_string_lossy().into(),
        "main".into(),
        clon.clone(),
        Some(CredencialesGit {
            usuario: "usuario-privado-prueba".into(),
            secreto: "token-privado-prueba".into(),
        }),
    );
    transporte.preparar().unwrap();
    transporte
        .escribir_lote("dispositivo", "1.ccsync", b"lote-cifrado")
        .unwrap();
    transporte.publicar("sincronizar").unwrap();
    let config = std::fs::read_to_string(clon.join(".git/config")).unwrap();
    assert!(!config.contains("usuario-privado-prueba"));
    assert!(!config.contains("token-privado-prueba"));
}

#[test]
fn git_nativo_reintenta_clonado_interrumpido_sin_borrar_carpetas_ajenas() {
    use crate::sincronizacion_personal::git_nativo::TransporteGitNativo;
    let dir = DirTemp::nuevo("git_nativo_reintento");
    let remoto = dir.path().join("todavia-no-existe.git");
    let clon = dir.path().join("padre").join("clon");
    let mut transporte = TransporteGitNativo::nuevo(
        remoto.to_string_lossy().into(),
        "main".into(),
        clon.clone(),
        None,
    );
    assert!(transporte.preparar().is_err());
    assert!(!clon.exists());
    assert!(
        Command::new("git")
            .args(["init", "--bare", remoto.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    transporte.preparar().unwrap();
    assert!(clon.join(".git").is_dir());
    let ajena = dir.path().join("ajena");
    std::fs::create_dir(&ajena).unwrap();
    std::fs::write(ajena.join("datos"), b"conservar").unwrap();
    let mut otro = TransporteGitNativo::nuevo(
        remoto.to_string_lossy().into(),
        "main".into(),
        ajena.clone(),
        None,
    );
    assert!(otro.preparar().is_err());
    assert_eq!(std::fs::read(ajena.join("datos")).unwrap(), b"conservar");
}

#[test]
fn git_nativo_reintenta_cuando_otro_dispositivo_publica() {
    use crate::sincronizacion_personal::ResultadoPublicacion;
    use crate::sincronizacion_personal::git_nativo::TransporteGitNativo;
    let dir = DirTemp::nuevo("git_nativo_concurrencia");
    let remoto = dir.path().join("remoto.git");
    assert!(
        Command::new("git")
            .args(["init", "--bare", remoto.to_str().unwrap()])
            .status()
            .unwrap()
            .success()
    );
    let url = remoto.to_string_lossy().to_string();
    let mut a = TransporteGitNativo::nuevo(url.clone(), "main".into(), dir.path().join("a"), None);
    a.preparar().unwrap();
    a.escribir_lote("a", "inicio.ccsync", b"cifrado-inicial")
        .unwrap();
    assert_eq!(
        a.publicar("inicio").unwrap(),
        ResultadoPublicacion::Publicado
    );
    let mut b = TransporteGitNativo::nuevo(url, "main".into(), dir.path().join("b"), None);
    b.preparar().unwrap();
    a.escribir_lote("a", "a.ccsync", b"cifrado-a").unwrap();
    b.escribir_lote("b", "b.ccsync", b"cifrado-b").unwrap();
    assert_eq!(a.publicar("a").unwrap(), ResultadoPublicacion::Publicado);
    assert_eq!(
        b.publicar("b").unwrap(),
        ResultadoPublicacion::RemotoActualizado
    );
    b.preparar().unwrap();
    assert_eq!(
        b.publicar("fusion").unwrap(),
        ResultadoPublicacion::Publicado
    );
    a.preparar().unwrap();
    assert_eq!(a.listar_lotes().unwrap(), b.listar_lotes().unwrap());
    assert_eq!(a.listar_lotes().unwrap().len(), 3);
}

#[test]
/// Verifica el contrato Git en ambos órdenes sin exponer credenciales en disco ni lotes.
fn contrato_transporte_git_real_ambos_ordenes_y_sin_credenciales_en_disco() {
    const USUARIO_GIT_PRUEBA: &str = "usuario_git_prueba_exclusivo";
    const TOKEN_GIT_PRUEBA: &str = "ghp_token_git_prueba_exclusivo_98765";

    for usar_credenciales in [false, true] {
        for orden_tel_primero in [false, true] {
            let scripts_previos = listar_scripts_askpass_en_temp();
            let dir = DirTemp::nuevo("git_contrato");
            let remoto_bare = dir.path().join("remoto.git");
            let ok = Command::new("git")
                .args(["init", "--bare", remoto_bare.to_str().unwrap()])
                .output()
                .expect("git debe estar instalado para las pruebas de contrato Git")
                .status
                .success();
            assert!(ok, "Falló git init --bare");

            let url = remoto_bare.to_string_lossy().to_string();
            ejecutar_contrato_transporte(
                |nombre_instancia| {
                    let credenciales = if usar_credenciales {
                        Some(CredencialesGit {
                            usuario: USUARIO_GIT_PRUEBA.into(),
                            secreto: TOKEN_GIT_PRUEBA.into(),
                        })
                    } else {
                        None
                    };
                    TransporteGit::nuevo(
                        url.clone(),
                        "main".into(),
                        dir.path().join(format!("clon_{nombre_instancia}")),
                        credenciales,
                    )
                },
                orden_tel_primero,
            );

            // Verificar privacidad: todos los archivos publicados en el repositorio Git están cifrados
            let clon_laptop = dir.path().join("clon_laptop");
            let t_git = TransporteGit::nuevo(url.clone(), "main".into(), clon_laptop.clone(), None);
            let lotes = t_git.listar_lotes().unwrap();
            assert!(lotes.len() >= 3);
            for lote in &lotes {
                let bytes = t_git.leer_lote(lote).unwrap();
                assert!(es_archivo_cifrado(&bytes));
                let s = String::from_utf8_lossy(&bytes);
                assert!(!s.contains("Efectivo USD"));
                assert!(!s.contains("Almuerzo"));
                assert!(!s.contains(FRASE_PRUEBA));
                assert!(!s.contains(USUARIO_GIT_PRUEBA));
                assert!(!s.contains(TOKEN_GIT_PRUEBA));
            }

            // Ninguna credencial ni frase aparece en .git/config, URL remota ni lotes en disco.
            for nombre_clon in ["clon_laptop", "clon_telefono", "clon_tablet"] {
                let ruta_clon = dir.path().join(nombre_clon);
                let ruta_config = ruta_clon.join(".git/config");
                let git_config = std::fs::read_to_string(&ruta_config).unwrap();
                assert!(!git_config.contains(FRASE_PRUEBA));
                assert!(!git_config.contains(USUARIO_GIT_PRUEBA));
                assert!(!git_config.contains(TOKEN_GIT_PRUEBA));

                // Confirma que la URL remota de cada clon no incluye credenciales.
                let salida_url = Command::new("git")
                    .args([
                        "-C",
                        ruta_clon.to_str().unwrap(),
                        "remote",
                        "get-url",
                        "origin",
                    ])
                    .output()
                    .unwrap();
                assert!(salida_url.status.success());
                let url_remota = String::from_utf8(salida_url.stdout).unwrap();
                let url_remota = url_remota.trim();
                assert_eq!(url_remota, url);
                assert!(!url_remota.contains(FRASE_PRUEBA));
                assert!(!url_remota.contains(USUARIO_GIT_PRUEBA));
                assert!(!url_remota.contains(TOKEN_GIT_PRUEBA));

                // Comprueba que los archivos de lote en disco estén cifrados y sin secretos.
                let mut lotes_en_disco = Vec::new();
                recolectar_archivos_recursivo(&ruta_clon.join("dispositivos"), &mut lotes_en_disco);
                assert!(!lotes_en_disco.is_empty());
                for archivo in lotes_en_disco {
                    let bytes = std::fs::read(&archivo).unwrap();
                    assert!(es_archivo_cifrado(&bytes));
                    let texto = String::from_utf8_lossy(&bytes);
                    assert!(!texto.contains("Efectivo USD"));
                    assert!(!texto.contains("Almuerzo"));
                    assert!(!texto.contains(FRASE_PRUEBA));
                    assert!(!texto.contains(USUARIO_GIT_PRUEBA));
                    assert!(!texto.contains(TOKEN_GIT_PRUEBA));
                }
            }

            // Ninguna credencial ni frase aparece en los archivos del repositorio remoto/destino
            let mut archivos_remoto = Vec::new();
            recolectar_archivos_recursivo(&remoto_bare, &mut archivos_remoto);
            assert!(!archivos_remoto.is_empty());
            for archivo in archivos_remoto {
                let bytes = std::fs::read(&archivo).unwrap();
                let texto = String::from_utf8_lossy(&bytes);
                assert!(!texto.contains(FRASE_PRUEBA));
                assert!(!texto.contains(USUARIO_GIT_PRUEBA));
                assert!(!texto.contains(TOKEN_GIT_PRUEBA));
            }

            // Ningún script temporal GIT_ASKPASS queda residual tras sincronizar
            let scripts_despues = listar_scripts_askpass_en_temp();
            let scripts_residuales: Vec<_> = scripts_despues.difference(&scripts_previos).collect();
            assert!(
                scripts_residuales.is_empty(),
                "Quedaron scripts temporales residuales: {:?}",
                scripts_residuales
            );
        }
    }
}

#[test]
fn reintento_ante_remoto_actualizado_y_errores_sin_perdida_de_datos() {
    let dir = DirTemp::nuevo("reintento");
    let mut repo = bd_en(dir.path(), "disp");
    let cid = crear_cuenta_y_movimientos_base(&mut repo);

    let mut transporte = TransporteMemoria::nuevo();
    // 1) Sin conexión: informa error claro y no pierde nada
    transporte.establecer_inaccesible(true);
    let err_offline = ejecutar_sincronizacion_personal(
        &mut repo,
        &mut transporte,
        "dest-err",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .expect_err("Debe fallar cuando el destino es inaccesible");
    assert!(err_offline.mensaje.contains("reintentará"));
    assert_eq!(repo.obtener_eventos().unwrap().len(), 3);

    // 2) Credenciales inválidas: informa error claro y conserva los pendientes
    transporte.establecer_inaccesible(false);
    transporte.establecer_credenciales_invalidas(true);
    let err_cred = ejecutar_sincronizacion_personal(
        &mut repo,
        &mut transporte,
        "dest-err",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .expect_err("Debe fallar con credenciales rechazadas");
    assert_eq!(err_cred.campo, "credenciales");
    assert!(err_cred.mensaje.contains("rechazadas"));

    // 3) Al volver la red con conflicto concurrente simulado (RemotoActualizado), reintenta y publica los 3 pendientes
    transporte.establecer_credenciales_invalidas(false);
    transporte.simular_conflicto_remoto(2);
    let inf = ejecutar_sincronizacion_personal(
        &mut repo,
        &mut transporte,
        "dest-err",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(inf.enviados, 3);
    assert_eq!(transporte.total_lotes(), 1);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&repo, &cid)
            .unwrap()
            .saldo_actual,
        "151.67"
    );
}

#[test]
fn git_conserva_carpeta_existente_que_no_es_repositorio() {
    let dir = DirTemp::nuevo("git_carpeta_existente");
    let clon = dir.path().join("clon");
    std::fs::create_dir(&clon).unwrap();
    std::fs::write(clon.join("archivo"), b"conservar").unwrap();
    let mut transporte = TransporteGit::nuevo("remoto".into(), "main".into(), clon.clone(), None);
    assert!(transporte.preparar().is_err());
    assert_eq!(std::fs::read(clon.join("archivo")).unwrap(), b"conservar");
}

#[test]
/// Comprueba que los secretos de sincronización no se guardan en SQLite ni en eventos.
fn secretos_no_se_guardan_en_sqlite_ni_en_url_git() {
    let dir = DirTemp::nuevo("secretos");
    let mut repo = bd_en(dir.path(), "secretos");
    crear_cuenta_y_movimientos_base(&mut repo);
    let secretos = AlmacenSecretosMemoria::default();

    // Rechaza URL con credenciales incrustadas
    assert!(
        validar_url_sin_credenciales("https://usuario:token123@github.com/u/repo.git").is_err()
    );
    assert!(validar_url_sin_credenciales("https://github.com/u/repo.git").is_ok());
    assert!(validar_url_sin_credenciales("https://token123@github.com/u/repo.git").is_err());
    assert!(validar_url_sin_credenciales("ssh://git@github.com/u/repo.git").is_ok());
    assert!(validar_url_sin_credenciales("ssh://git:secreto@github.com/u/repo.git").is_err());

    let usuario_git = "usuario_git_sqlite_prueba";
    let token_git = "ghp_token_super_secreto_12345";
    let cfg = ConfigSyncPersonal {
        tipo: TipoDestinoSync::Git,
        destino: "https://github.com/beto/cuentas-claras-sync.git".into(),
        rama: Some("main".into()),
        usuario_git: Some(usuario_git.into()),
    };
    let estado =
        guardar_configuracion_sync(&repo, &secretos, &cfg, Some(FRASE_PRUEBA), Some(token_git))
            .unwrap();
    assert!(estado.configurado);
    assert!(estado.tiene_frase);
    assert!(estado.tiene_credencial_git);

    // El secreto vive en AlmacenSecretos, jamás en el archivo SQLite
    let sqlite_bytes = std::fs::read(dir.path().join("secretos.sqlite")).unwrap();
    let sqlite_str = String::from_utf8_lossy(&sqlite_bytes);
    assert!(!sqlite_str.contains(FRASE_PRUEBA));
    assert!(!sqlite_str.contains(token_git));
    assert_eq!(
        secretos.leer("frase_paso_sync").unwrap().as_deref(),
        Some(FRASE_PRUEBA)
    );

    // Comprueba que los eventos persistidos del libro no contienen secretos ni credenciales.
    let eventos = repo.obtener_eventos().unwrap();
    assert_eq!(eventos.len(), 3);
    for ev in &eventos {
        for secreto in [FRASE_PRUEBA, token_git, usuario_git] {
            assert!(!ev.id.contains(secreto));
            assert!(!ev.tipo.contains(secreto));
            assert!(!ev.dispositivo_origen.contains(secreto));
            assert!(!ev.datos_json.contains(secreto));
        }
    }
}

#[test]
fn sincronizacion_incremental_solo_envia_eventos_faltantes_rnf10() {
    let dir = DirTemp::nuevo("rnf10");
    let mut repo = bd_en(dir.path(), "grande");
    let disp = repo.dispositivo_id().unwrap();
    let cuenta = ejecutar_crear_cuenta(
        &mut repo,
        "Cuenta Principal",
        "banco",
        "USD",
        "1000.00",
        &disp,
    )
    .unwrap();
    let cid = cuenta.id().to_string();

    // Crear 25 movimientos iniciales
    for i in 0..25 {
        ejecutar_registrar_movimiento(
            &mut repo,
            RegistrarMovimiento {
                cuenta_id: &cid,
                tipo_str: "gasto",
                monto_str: "1.00",
                fecha_str: "2026-11-20",
                categoria_str: "Otros gastos",
                nota_opt: Some(format!("Gasto #{i}")),
                dispositivo_id: &disp,
            },
        )
        .unwrap();
    }

    let mut transporte = TransporteMemoria::nuevo();
    let inf1 = ejecutar_sincronizacion_personal(
        &mut repo,
        &mut transporte,
        "dest-rnf10",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(inf1.enviados, 26);

    // Agregar solo 2 eventos nuevos
    for i in 0..2 {
        ejecutar_registrar_movimiento(
            &mut repo,
            RegistrarMovimiento {
                cuenta_id: &cid,
                tipo_str: "gasto",
                monto_str: "5.00",
                fecha_str: "2026-11-21",
                categoria_str: "Alimentación",
                nota_opt: Some(format!("Nuevo #{i}")),
                dispositivo_id: &disp,
            },
        )
        .unwrap();
    }

    let inf2 = ejecutar_sincronizacion_personal(
        &mut repo,
        &mut transporte,
        "dest-rnf10",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(inf2.enviados, 2);

    // Verificar que el segundo lote realmente contiene SOLO 2 eventos, no los 28
    let lotes = transporte.listar_lotes().unwrap();
    assert_eq!(lotes.len(), 2);
    let mut tamanos: Vec<usize> = lotes
        .iter()
        .map(|l| {
            let bytes = transporte.leer_lote(l).unwrap();
            let plano = String::from_utf8(descifrar(&bytes, FRASE_PRUEBA).unwrap()).unwrap();
            parsear_eventos_ndjson(&plano).unwrap().1.len()
        })
        .collect();
    tamanos.sort();
    assert_eq!(tamanos, vec![2, 26]);
}

#[test]
fn validacion_de_transporte_rechaza_lotes_y_dispositivos_con_rutas_inseguras() {
    let mut mem = TransporteMemoria::nuevo();
    let res = mem.escribir_lote("../escape", "lote.ccsync", b"x");
    assert!(matches!(res, Err(ErrorTransporte::ErrorOperacion(_))));
    let res2 = mem.leer_lote(&ReferenciaLote {
        dispositivo_id: "d1".into(),
        nombre_archivo: "inexistente.ccsync".into(),
    });
    assert!(res2.is_err());

    // Verificar también que un texto plano corrupto es rechazado por parsear_eventos_ndjson
    let err = parsear_eventos_ndjson("{\"formato\":\"cuentas-claras-libro\",\"version\":2,\"fecha_exportacion\":\"2026-11-26T00:00:00Z\",\"cantidad_eventos\":0}\n")
        .expect_err("Debe rechazar versión 2");
    assert!(err.mensaje.contains('2'));
    assert!(err.mensaje.contains('1'));
    // Evitar warnings de importación no usada si cambian helpers
    let _ = std::mem::size_of::<EventoLibro>();
    let _ = cifrar_con_parametros as fn(&[u8], &str, ParametrosKdf) -> _;
}

/// Verifica el contrato básico de guardar, leer, sobrescribir y eliminar secretos.
fn ejecutar_contrato_almacen_secretos(almacen: &dyn AlmacenSecretos) {
    // 1) Ausencia inicial e idempotencia al eliminar claves inexistentes
    assert_eq!(almacen.leer(CLAVE_SECRETO_FRASE).unwrap(), None);
    assert_eq!(almacen.leer(CLAVE_SECRETO_GIT_TOKEN).unwrap(), None);
    almacen.eliminar(CLAVE_SECRETO_FRASE).unwrap();
    almacen.eliminar(CLAVE_SECRETO_GIT_TOKEN).unwrap();

    // 2) Guardar y leer frase de paso y token de Git
    almacen.guardar(CLAVE_SECRETO_FRASE, FRASE_PRUEBA).unwrap();
    almacen
        .guardar(CLAVE_SECRETO_GIT_TOKEN, "ghp_token_contrato_001")
        .unwrap();
    assert_eq!(
        almacen.leer(CLAVE_SECRETO_FRASE).unwrap().as_deref(),
        Some(FRASE_PRUEBA)
    );
    assert_eq!(
        almacen.leer(CLAVE_SECRETO_GIT_TOKEN).unwrap().as_deref(),
        Some("ghp_token_contrato_001")
    );

    // 3) Actualizar (sobrescribir) claves existentes
    let frase_nueva = "nueva-frase-secreta-actualizada-2026";
    let token_nuevo = "ghp_token_contrato_002";
    almacen.guardar(CLAVE_SECRETO_FRASE, frase_nueva).unwrap();
    almacen
        .guardar(CLAVE_SECRETO_GIT_TOKEN, token_nuevo)
        .unwrap();
    assert_eq!(
        almacen.leer(CLAVE_SECRETO_FRASE).unwrap().as_deref(),
        Some(frase_nueva)
    );
    assert_eq!(
        almacen.leer(CLAVE_SECRETO_GIT_TOKEN).unwrap().as_deref(),
        Some(token_nuevo)
    );

    // 4) Eliminar una clave mantiene intacta la otra y permite repetir borrado
    almacen.eliminar(CLAVE_SECRETO_FRASE).unwrap();
    assert_eq!(almacen.leer(CLAVE_SECRETO_FRASE).unwrap(), None);
    assert_eq!(
        almacen.leer(CLAVE_SECRETO_GIT_TOKEN).unwrap().as_deref(),
        Some(token_nuevo)
    );
    almacen.eliminar(CLAVE_SECRETO_FRASE).unwrap();

    almacen.eliminar(CLAVE_SECRETO_GIT_TOKEN).unwrap();
    assert_eq!(almacen.leer(CLAVE_SECRETO_GIT_TOKEN).unwrap(), None);
}

#[test]
fn contrato_almacen_secretos_memoria() {
    let almacen = AlmacenSecretosMemoria::default();
    ejecutar_contrato_almacen_secretos(&almacen);
}

#[test]
#[ignore = "requiere llavero del sistema operativo activo"]
fn contrato_almacen_secretos_so() {
    struct LimpiadorSecretos<'a>(&'a dyn AlmacenSecretos);

    impl Drop for LimpiadorSecretos<'_> {
        fn drop(&mut self) {
            let _ = self.0.eliminar(CLAVE_SECRETO_FRASE);
            let _ = self.0.eliminar(CLAVE_SECRETO_GIT_TOKEN);
        }
    }

    let id_unico = format!("prueba-contrato-so-{}", Uuid::new_v4());
    let almacen = AlmacenSecretosSo::nuevo(&id_unico);
    #[cfg(not(target_os = "android"))]
    match almacen.comprobar_escritura_para_prueba() {
        Ok(()) => {}
        Err(keyring::Error::NoStorageAccess(error)) => {
            eprintln!("OMITIDA: el llavero del sistema denegó el acceso ({error}).");
            return;
        }
        // GNOME Keyring devuelve esta denegación como error genérico de D-Bus.
        #[cfg(target_os = "linux")]
        Err(keyring::Error::PlatformFailure(error))
            if error.to_string() == "DBus error: Cannot create an item in a locked collection" =>
        {
            eprintln!("OMITIDA: la colección del llavero de Linux está bloqueada.");
            return;
        }
        Err(error) => panic!("Error inesperado al comprobar el acceso al llavero: {error}"),
    }
    let _limpiador = LimpiadorSecretos(&almacen);
    ejecutar_contrato_almacen_secretos(&almacen);
}

#[test]
fn limpiar_configuracion_sync_elimina_config_local_y_secretos() {
    let dir = DirTemp::nuevo("limpiar_sync");
    let repo = bd_en(dir.path(), "limpiar");
    let secretos = AlmacenSecretosMemoria::default();
    let cfg = ConfigSyncPersonal {
        tipo: TipoDestinoSync::Git,
        destino: "https://github.com/beto/cuentas-claras-sync.git".into(),
        rama: Some("main".into()),
        usuario_git: Some("beto".into()),
    };

    let guardado = guardar_configuracion_sync(
        &repo,
        &secretos,
        &cfg,
        Some(FRASE_PRUEBA),
        Some("ghp_token_limpieza_12345"),
    )
    .unwrap();
    assert!(guardado.configurado);
    assert!(guardado.tiene_frase);
    assert!(guardado.tiene_credencial_git);

    limpiar_configuracion_sync(&repo, &secretos).unwrap();

    let estado = obtener_estado_config_sync(&repo, &secretos).unwrap();
    assert!(!estado.configurado);
    assert!(!estado.tiene_frase);
    assert!(!estado.tiene_credencial_git);
    assert_eq!(estado.destino, None);
    assert_eq!(secretos.leer(CLAVE_SECRETO_FRASE).unwrap(), None);
    assert_eq!(secretos.leer(CLAVE_SECRETO_GIT_TOKEN).unwrap(), None);

    // Repetir la limpieza es seguro cuando las claves ya no existen
    limpiar_configuracion_sync(&repo, &secretos).unwrap();
}

#[test]
fn fallo_almacen_secretos_no_se_silencia_y_devuelve_mensaje_claro() {
    struct AlmacenSecretosConFallo;

    impl AlmacenSecretos for AlmacenSecretosConFallo {
        fn guardar(&self, _: &str, _: &str) -> Result<(), ErrorDominio> {
            Err(ErrorDominio::nuevo(
                "secretos",
                "keyring::Error::PlatformFailure(dbus: ghp_secreto_filtrado_999)",
            ))
        }

        fn leer(&self, _: &str) -> Result<Option<String>, ErrorDominio> {
            Err(ErrorDominio::nuevo(
                "secretos",
                "keyring::Error::PlatformFailure(dbus: ghp_secreto_filtrado_999)",
            ))
        }

        fn eliminar(&self, _: &str) -> Result<(), ErrorDominio> {
            Err(ErrorDominio::nuevo(
                "secretos",
                "keyring::Error::PlatformFailure(dbus: ghp_secreto_filtrado_999)",
            ))
        }
    }

    let dir = DirTemp::nuevo("fallo_secretos");
    let repo = bd_en(dir.path(), "fallo");
    let almacen = AlmacenSecretosConFallo;

    let err_estado = obtener_estado_config_sync(&repo, &almacen)
        .expect_err("No debe silenciar el fallo al leer el almacén");
    assert_eq!(err_estado.campo, "secretos");
    assert!(!err_estado.mensaje.is_empty());
    assert!(!err_estado.mensaje.contains("keyring"));
    assert!(!err_estado.mensaje.contains("PlatformFailure"));
    assert!(!err_estado.mensaje.contains("dbus"));
    assert!(!err_estado.mensaje.contains("ghp_secreto_filtrado_999"));

    let err_limpiar = limpiar_configuracion_sync(&repo, &almacen)
        .expect_err("No debe silenciar el fallo al eliminar secretos");
    assert_eq!(err_limpiar.campo, "secretos");
    assert!(!err_limpiar.mensaje.is_empty());
    assert!(!err_limpiar.mensaje.contains("keyring"));
    assert!(!err_limpiar.mensaje.contains("PlatformFailure"));
    assert!(!err_limpiar.mensaje.contains("dbus"));
    assert!(!err_limpiar.mensaje.contains("ghp_secreto_filtrado_999"));
}

#[test]
fn carpeta_compartida_se_recupera_de_lote_truncado_a_medio_sincronizar() {
    let dir = DirTemp::nuevo("carpeta_drive_truncado");
    let carpeta_sync = dir.path().join("carpeta_drive");
    std::fs::create_dir_all(&carpeta_sync).unwrap();
    let mut repo_a = bd_en(dir.path(), "disp_a");
    let mut repo_b = bd_en(dir.path(), "disp_b");
    let cuenta_id = crear_cuenta_y_movimientos_base(&mut repo_a);

    // 1) Dispositivo A publica un lote cifrado válido en la carpeta compartida.
    let mut transp_a = TransporteCarpeta::nuevo(carpeta_sync.clone());
    let inf_a = ejecutar_sincronizacion_personal(
        &mut repo_a,
        &mut transp_a,
        "dest-drive-truncado",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(inf_a.enviados, 3);

    // 2) Simular archivo .ccsync a medio sincronizar por Drive (truncado) y un temporal residual.
    let lotes = transp_a.listar_lotes().unwrap();
    assert_eq!(lotes.len(), 1);
    let ruta_lote = carpeta_sync
        .join("dispositivos")
        .join(&lotes[0].dispositivo_id)
        .join(&lotes[0].nombre_archivo);
    let bytes_completos = std::fs::read(&ruta_lote).unwrap();
    let ruta_temporal_drive = ruta_lote.with_extension("tmp");
    std::fs::write(&ruta_temporal_drive, b"archivo temporal incompleto").unwrap();
    std::fs::write(&ruta_lote, &bytes_completos[..bytes_completos.len() / 2]).unwrap();

    // 3) Dispositivo B falla de forma controlada sin mutar el libro ni marcar el lote como leído.
    let mut transp_b = TransporteCarpeta::nuevo(carpeta_sync.clone());
    let err = ejecutar_sincronizacion_personal(
        &mut repo_b,
        &mut transp_b,
        "dest-drive-truncado",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .expect_err("Un lote .ccsync truncado debe rechazarse sin corromper el libro");
    assert!(!err.mensaje.is_empty());
    assert!(repo_b.obtener_eventos().unwrap().is_empty());

    // 4) Drive termina de descargar el archivo completo: el siguiente intento recupera todo.
    std::fs::write(&ruta_lote, &bytes_completos).unwrap();
    let _ = std::fs::remove_file(&ruta_temporal_drive);
    let inf_b = ejecutar_sincronizacion_personal(
        &mut repo_b,
        &mut transp_b,
        "dest-drive-truncado",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(inf_b.recibidos, 3);
    assert_eq!(inf_b.enviados, 0);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&repo_b, &cuenta_id)
            .unwrap()
            .saldo_actual,
        "151.67"
    );

    // 5) Repetir la sincronización es idempotente: no duplica ni reenvía eventos.
    let inf_b2 = ejecutar_sincronizacion_personal(
        &mut repo_b,
        &mut transp_b,
        "dest-drive-truncado",
        FRASE_PRUEBA,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(inf_b2.recibidos, 0);
    assert_eq!(inf_b2.enviados, 0);
    assert_eq!(repo_b.obtener_eventos().unwrap().len(), 3);
}
