use super::*;
use crate::respaldo::{
    CifradorArgon2AesGcm, CifradorMemoria, CifradorRespaldo, EncabezadoCifrado, ErrorCifrado,
    FORMATO_CIFRADO, ID_CIFRADO_AES_256_GCM, ID_KDF_ARGON2ID, TAMANO_ENCABEZADO,
    VERSION_FORMATO_ACTUAL, exportar_a_archivo, exportar_bytes_con_cifrador,
    importar_bytes_con_cifrador, validar_frase_doble,
};

/// Verifica que un mensaje de error sea claro y no exponga trazas técnicas (RNF-18).
fn asegurar_mensaje_sin_trazas(mensaje: &str) {
    assert!(!mensaje.trim().is_empty());
    let texto = mensaje.to_lowercase();
    let marcas = [
        "serde_json",
        "base64",
        "aes_gcm",
        "argon2",
        "rusqlite",
        "sqlite",
        "ring",
        "panic",
        "backtrace",
        "stack",
        "unwrap",
        "::",
        "errorcifrado",
        "errordominio",
        "fallo simulado",
    ];
    for marca in marcas {
        assert!(
            !texto.contains(marca),
            "El mensaje expone detalles técnicos ({marca}): {mensaje}"
        );
    }
}

/// Crea un repositorio destino con un evento previo para comprobar su integridad ante fallos.
fn preparar_destino_con_evento_previo(
    dir: &Path,
    nombre: &str,
) -> (RepositorioSqlite, Vec<EventoLibro>) {
    let mut destino = bd_en(dir, nombre);
    let disp = destino.dispositivo_id().unwrap();
    ejecutar_crear_cuenta(
        &mut destino,
        "Cuenta previa",
        "efectivo",
        "USD",
        "25.00",
        &disp,
    )
    .unwrap();
    let eventos = destino.obtener_eventos().unwrap();
    assert_eq!(eventos.len(), 1);
    (destino, eventos)
}

#[test]
fn importar_cantidad_declarada_excesiva_rechaza_sin_reservar_memoria() {
    let texto = "{\"formato\":\"cuentas-claras-libro\",\"version\":1,\"fecha_exportacion\":\"2026-11-26T00:00:00Z\",\"cantidad_eventos\":18446744073709551615}\n";
    assert!(parsear_eventos_ndjson(texto).is_err());
}

// =========================================================
// 1. PRUEBAS DE CONTRATO COMPARTIDAS Y PRIVACIDAD (RF-INT-06)
// =========================================================

/// Verifica el contrato completo del puerto CifradorRespaldo contra cualquier adaptador.
fn verificar_contrato_cifrador(cifrador: &dyn CifradorRespaldo) {
    let plano = b"Efectivo USD|Mercado semanal|151.67|Salario";

    // 1) Ciclo de ida y vuelta y sal/nonce únicos en cada cifrado
    let c1 = cifrador.cifrar(plano, FRASE_PRUEBA).unwrap();
    let c2 = cifrador.cifrar(plano, FRASE_PRUEBA).unwrap();
    assert_ne!(c1, c2);
    assert!(es_archivo_cifrado(&c1));
    assert!(es_archivo_cifrado(&c2));

    let (enc1, _) = EncabezadoCifrado::desde_bytes(&c1).unwrap();
    let (enc2, _) = EncabezadoCifrado::desde_bytes(&c2).unwrap();
    assert_ne!(enc1.sal, enc2.sal);
    assert_ne!(enc1.nonce, enc2.nonce);
    assert_eq!(cifrador.descifrar(&c1, FRASE_PRUEBA).unwrap(), plano);
    assert_eq!(cifrador.descifrar(&c2, FRASE_PRUEBA).unwrap(), plano);

    // 2) Privacidad de la parte en claro (RF-INT-06)
    let texto_c1 = String::from_utf8_lossy(&c1);
    assert!(!texto_c1.contains("Efectivo USD"));
    assert!(!texto_c1.contains("Mercado semanal"));
    assert!(!texto_c1.contains("151.67"));
    assert!(!texto_c1.contains(FRASE_PRUEBA));

    // 3) Rechazo de frase demasiado corta (< 12 caracteres)
    let err_corta = cifrador.cifrar(plano, "muy-corta").unwrap_err();
    assert_eq!(err_corta, ErrorCifrado::FraseCorta);

    // 4) Rechazo de frase incorrecta con error tipado esperado
    let err_frase = cifrador.descifrar(&c1, FRASE_INCORRECTA).unwrap_err();
    assert_eq!(err_frase, ErrorCifrado::AutenticacionFallida);
    assert_eq!(err_frase.to_string(), MENSAJE_FRASE_O_DANADO);

    // 5) Detección de alteración en cuerpo cifrado, encabezado binario o archivo truncado
    let mut cuerpo_alterado = c1.clone();
    cuerpo_alterado[TAMANO_ENCABEZADO] ^= 0x01;
    assert_eq!(
        cifrador
            .descifrar(&cuerpo_alterado, FRASE_PRUEBA)
            .unwrap_err(),
        ErrorCifrado::AutenticacionFallida
    );

    let mut encabezado_alterado = c1.clone();
    encabezado_alterado[FORMATO_CIFRADO.len() + 10] ^= 0x01;
    assert_eq!(
        cifrador
            .descifrar(&encabezado_alterado, FRASE_PRUEBA)
            .unwrap_err(),
        ErrorCifrado::AutenticacionFallida
    );

    assert_eq!(
        cifrador.descifrar(&c1[..20], FRASE_PRUEBA).unwrap_err(),
        ErrorCifrado::FormatoInvalido
    );
    assert_eq!(
        cifrador
            .descifrar(&c1[..TAMANO_ENCABEZADO], FRASE_PRUEBA)
            .unwrap_err(),
        ErrorCifrado::FormatoInvalido
    );

    // 6) Rechazo de versión no soportada indicando versión del archivo y soportada
    let mut version_futura = c1.clone();
    let inicio_ver = FORMATO_CIFRADO.len();
    version_futura[inicio_ver..inicio_ver + 4].copy_from_slice(&99u32.to_be_bytes());
    let err_ver = cifrador
        .descifrar(&version_futura, FRASE_PRUEBA)
        .unwrap_err();
    assert_eq!(
        err_ver,
        ErrorCifrado::VersionNoSoportada {
            encontrada: 99,
            soportada: VERSION_FORMATO_ACTUAL,
        }
    );
    assert!(err_ver.to_string().contains("99"));
    assert!(err_ver.to_string().contains('1'));
}

#[test]
fn contrato_cifrador_real_argon2_aes_gcm() {
    let adaptador = CifradorArgon2AesGcm::con_parametros(ParametrosKdf::para_pruebas());
    verificar_contrato_cifrador(&adaptador);
}

#[test]
fn contrato_cifrador_falso_en_memoria() {
    let adaptador = CifradorMemoria::nuevo();
    verificar_contrato_cifrador(&adaptador);

    // Verifica exportación e importación completas usando el adaptador en memoria
    let dir = DirTemp::nuevo("cifrador_mem");
    let mut origen = bd_en(dir.path(), "origen");
    let cid = crear_cuenta_y_movimientos_base(&mut origen);
    let (bytes, _, _) = exportar_bytes_con_cifrador(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        &adaptador,
    )
    .unwrap();

    let mut destino = bd_en(dir.path(), "destino");
    let res =
        importar_bytes_con_cifrador(&mut destino, &bytes, Some(FRASE_PRUEBA), &adaptador).unwrap();
    assert_eq!(res.nuevos, 3);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&destino, &cid)
            .unwrap()
            .saldo_actual,
        "151.67"
    );
}

#[test]
fn cifrado_ida_y_vuelta_con_parametros_de_produccion_y_sal_unica() {
    let plano = b"Contenido secreto del libro financiero personal";
    let c1 = cifrar(plano, FRASE_PRUEBA).unwrap();
    let c2 = cifrar(plano, FRASE_PRUEBA).unwrap();

    // Dos cifrados del mismo contenido con la misma frase generan salidas, sales y nonces distintos
    assert_ne!(c1, c2);
    assert!(es_archivo_cifrado(&c1));
    assert!(es_archivo_cifrado(&c2));

    let (enc1, _) = EncabezadoCifrado::desde_bytes(&c1).unwrap();
    let (enc2, _) = EncabezadoCifrado::desde_bytes(&c2).unwrap();
    assert_eq!(enc1.parametros_kdf, ParametrosKdf::estandar());
    assert_eq!(enc2.parametros_kdf, ParametrosKdf::estandar());
    assert_ne!(enc1.sal, enc2.sal);
    assert_ne!(enc1.nonce, enc2.nonce);

    // La parte en claro no revela ningún dato del contenido ni la frase
    let texto_c1 = String::from_utf8_lossy(&c1);
    assert!(!texto_c1.contains("Contenido secreto"));
    assert!(!texto_c1.contains("financiero"));
    assert!(!texto_c1.contains(FRASE_PRUEBA));

    // Descifrado exacto de ambas salidas
    assert_eq!(descifrar(&c1, FRASE_PRUEBA).unwrap(), plano);
    assert_eq!(descifrar(&c2, FRASE_PRUEBA).unwrap(), plano);
}

#[test]
fn dos_exportaciones_del_mismo_libro_generan_sal_y_nonce_unicos() {
    let dir = DirTemp::nuevo("exportacion_unica");
    let mut origen = bd_en(dir.path(), "origen");
    let cid = crear_cuenta_y_movimientos_base(&mut origen);

    // Dos exportaciones idénticas del mismo libro con la misma frase de paso
    let exportacion1 = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap()
    .0;
    let exportacion2 = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap()
    .0;

    assert_ne!(exportacion1, exportacion2);
    assert!(es_archivo_cifrado(&exportacion1));
    assert!(es_archivo_cifrado(&exportacion2));

    // Extrae el encabezado en claro de ambas exportaciones y comprueba sal y nonce únicos
    let (enc1, _) = EncabezadoCifrado::desde_bytes(&exportacion1).unwrap();
    let (enc2, _) = EncabezadoCifrado::desde_bytes(&exportacion2).unwrap();
    assert_ne!(enc1.sal, enc2.sal);
    assert_ne!(enc1.nonce, enc2.nonce);

    // Ninguna de las dos exportaciones filtra datos del libro ni la frase de paso
    for salida in [&exportacion1, &exportacion2] {
        let texto = String::from_utf8_lossy(salida);
        assert!(!texto.contains("Efectivo USD"));
        assert!(!texto.contains("Mercado semanal"));
        assert!(!texto.contains("151.67"));
        assert!(!texto.contains(FRASE_PRUEBA));
    }

    // Ambas exportaciones se descifran e importan correctamente
    for (nombre, salida) in [("destino1", &exportacion1), ("destino2", &exportacion2)] {
        let mut destino = bd_en(dir.path(), nombre);
        let res = importar_bytes(&mut destino, salida, Some(FRASE_PRUEBA)).unwrap();
        assert_eq!(res.nuevos, 3);
        assert_eq!(res.ya_existian, 0);
        assert!(res.rechazados.is_empty());
        let det = ejecutar_obtener_detalle_cuenta(&destino, &cid).unwrap();
        assert_eq!(det.saldo_actual, "151.67");
    }

    // Validación explícita del adaptador real a través del puerto CifradorRespaldo
    let adaptador_real = CifradorArgon2AesGcm::con_parametros(ParametrosKdf::para_pruebas());
    let (exportacion_puerto, _, _) = exportar_bytes_con_cifrador(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        &adaptador_real,
    )
    .unwrap();
    assert_ne!(exportacion_puerto, exportacion1);
    let (enc_puerto, _) = EncabezadoCifrado::desde_bytes(&exportacion_puerto).unwrap();
    assert_ne!(enc_puerto.sal, enc1.sal);
    assert_ne!(enc_puerto.nonce, enc1.nonce);

    let mut destino_puerto = bd_en(dir.path(), "destino_puerto");
    let res_puerto = importar_bytes_con_cifrador(
        &mut destino_puerto,
        &exportacion_puerto,
        Some(FRASE_PRUEBA),
        &adaptador_real,
    )
    .unwrap();
    assert_eq!(res_puerto.nuevos, 3);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&destino_puerto, &cid)
            .unwrap()
            .saldo_actual,
        "151.67"
    );
}

#[test]
fn cifrado_frase_incorrecta_y_archivo_alterado_fallan_sin_modificar_libro() {
    let dir = DirTemp::nuevo("cifrado_err");
    let mut origen = bd_en(dir.path(), "origen");
    let cid = crear_cuenta_y_movimientos_base(&mut origen);

    let (bytes_cifrados, _, _) = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();

    // Privacidad: el archivo cifrado no revela nombres de cuentas, notas ni frase (RF-INT-05, RF-INT-06)
    let texto_cifrado = String::from_utf8_lossy(&bytes_cifrados);
    assert!(!texto_cifrado.contains("Efectivo USD"));
    assert!(!texto_cifrado.contains("Mercado semanal"));
    assert!(!texto_cifrado.contains("151.67"));
    assert!(!texto_cifrado.contains(FRASE_PRUEBA));

    let (mut destino, eventos_previos) = preparar_destino_con_evento_previo(dir.path(), "destino");

    // 1) Frase incorrecta -> mensaje exacto, libro intacto
    let err_frase = importar_bytes(&mut destino, &bytes_cifrados, Some(FRASE_INCORRECTA))
        .expect_err("Debe fallar con frase incorrecta");
    assert_eq!(err_frase.mensaje, MENSAJE_FRASE_O_DANADO);
    asegurar_mensaje_sin_trazas(&err_frase.mensaje);
    assert_eq!(destino.obtener_eventos().unwrap(), eventos_previos);

    // 2) Alterar 1 byte del cuerpo cifrado binario -> falla verificación autenticada
    let mut bytes_alterados = bytes_cifrados.clone();
    let pos_cuerpo = TAMANO_ENCABEZADO + (bytes_alterados.len() - TAMANO_ENCABEZADO) / 2;
    bytes_alterados[pos_cuerpo] ^= 0x01;

    let err_alt = importar_bytes(&mut destino, &bytes_alterados, Some(FRASE_PRUEBA))
        .expect_err("Debe fallar si el ciphertext fue alterado");
    assert_eq!(err_alt.mensaje, MENSAJE_FRASE_O_DANADO);
    asegurar_mensaje_sin_trazas(&err_alt.mensaje);
    assert_eq!(destino.obtener_eventos().unwrap(), eventos_previos);

    // 3) Alterar parámetro KDF en el encabezado binario (bytes 41..45) -> falla AAD
    let mut bytes_aad = bytes_cifrados.clone();
    bytes_aad[41..45].copy_from_slice(&2u32.to_be_bytes());
    let err_aad = importar_bytes(&mut destino, &bytes_aad, Some(FRASE_PRUEBA))
        .expect_err("Debe fallar si se alteró el encabezado");
    assert_eq!(err_aad.mensaje, MENSAJE_FRASE_O_DANADO);
    asegurar_mensaje_sin_trazas(&err_aad.mensaje);
    assert_eq!(destino.obtener_eventos().unwrap(), eventos_previos);

    // 4) Versión no soportada en el encabezado binario (bytes 31..35)
    let mut bytes_ver = bytes_cifrados.clone();
    bytes_ver[31..35].copy_from_slice(&99u32.to_be_bytes());
    let err_ver = importar_bytes(&mut destino, &bytes_ver, Some(FRASE_PRUEBA))
        .expect_err("Debe rechazar versión no soportada");
    assert_eq!(
        err_ver.mensaje,
        "Versión de formato no soportada: el archivo tiene la versión 99 y esta aplicación soporta la versión 1."
    );
    asegurar_mensaje_sin_trazas(&err_ver.mensaje);
    assert_eq!(destino.obtener_eventos().unwrap(), eventos_previos);

    // 5) Con frase correcta restaura todo conservando el evento previo
    let res = importar_bytes(&mut destino, &bytes_cifrados, Some(FRASE_PRUEBA)).unwrap();
    assert_eq!(res.nuevos, 3);
    assert_eq!(res.ya_existian, 0);
    assert!(res.rechazados.is_empty());
    assert_eq!(destino.obtener_eventos().unwrap().len(), 4);
    let det = ejecutar_obtener_detalle_cuenta(&destino, &cid).unwrap();
    assert_eq!(det.saldo_actual, "151.67");
}

#[test]
fn cifrado_truncado_falla_con_mensaje_esperado_sin_modificar_libro() {
    let dir = DirTemp::nuevo("cifrado_truncado");
    let mut origen = bd_en(dir.path(), "origen");
    crear_cuenta_y_movimientos_base(&mut origen);

    let (bytes_cifrados, _, _) = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    let (mut destino, eventos_previos) = preparar_destino_con_evento_previo(dir.path(), "destino");

    // Truncamiento en prefijo, encabezado binario y datos cifrados.
    let cortes = [
        20,
        40,
        TAMANO_ENCABEZADO,
        TAMANO_ENCABEZADO + 8,
        bytes_cifrados.len() - 10,
    ];
    for largo in cortes {
        let err = importar_bytes(&mut destino, &bytes_cifrados[..largo], Some(FRASE_PRUEBA))
            .expect_err("Debe rechazar el respaldo cifrado truncado");
        assert_eq!(err.mensaje, MENSAJE_FRASE_O_DANADO);
        asegurar_mensaje_sin_trazas(&err.mensaje);
        assert_eq!(destino.obtener_eventos().unwrap(), eventos_previos);
    }
}

#[test]
fn cifrado_etiqueta_gcm_alterada_falla_sin_modificar_libro() {
    let dir = DirTemp::nuevo("cifrado_tag_gcm");
    let mut origen = bd_en(dir.path(), "origen");
    crear_cuenta_y_movimientos_base(&mut origen);

    let (bytes_cifrados, _, _) = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert!(bytes_cifrados.len() > TAMANO_ENCABEZADO + 16);

    let (mut destino, eventos_previos) = preparar_destino_con_evento_previo(dir.path(), "destino");

    // Altera bytes dentro de los últimos 16 bytes (etiqueta AES-GCM).
    for offset in [16, 1] {
        let mut alterado = bytes_cifrados.clone();
        let pos = alterado.len() - offset;
        alterado[pos] ^= 0x01;

        let err = importar_bytes(&mut destino, &alterado, Some(FRASE_PRUEBA))
            .expect_err("Debe rechazar etiqueta GCM alterada");
        assert_eq!(err.mensaje, MENSAJE_FRASE_O_DANADO);
        asegurar_mensaje_sin_trazas(&err.mensaje);
        assert_eq!(destino.obtener_eventos().unwrap(), eventos_previos);
    }
}

#[test]
fn cifrado_formato_invalido_falla_sin_trazas_ni_modificar_libro() {
    let dir = DirTemp::nuevo("cifrado_formato_inv");
    let mut origen = bd_en(dir.path(), "origen");
    crear_cuenta_y_movimientos_base(&mut origen);

    let (bytes_cifrados, _, _) = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    let (mut destino, eventos_previos) = preparar_destino_con_evento_previo(dir.path(), "destino");

    // Prepara alteraciones al inicio, al final y reemplazo completo del identificador de formato.
    let mut alterado_inicio = bytes_cifrados.clone();
    alterado_inicio[0] ^= 0x01;

    let mut alterado_sufijo = bytes_cifrados.clone();
    alterado_sufijo[25] ^= 0x01;

    let mut formato_ajeno = bytes_cifrados.clone();
    let reemplazo = b"formato-desconocido-respaldo-01";
    assert_eq!(reemplazo.len(), FORMATO_CIFRADO.len());
    formato_ajeno[..FORMATO_CIFRADO.len()].copy_from_slice(reemplazo);

    for caso in [&alterado_inicio, &alterado_sufijo, &formato_ajeno] {
        let err_imp = importar_bytes(&mut destino, caso, Some(FRASE_PRUEBA))
            .expect_err("Debe rechazar identificador de formato alterado");
        assert_eq!(err_imp.mensaje, MENSAJE_FRASE_O_DANADO);
        asegurar_mensaje_sin_trazas(&err_imp.mensaje);
        assert_eq!(destino.obtener_eventos().unwrap(), eventos_previos);

        let err_desc = descifrar(caso, FRASE_PRUEBA).expect_err("descifrar debe rechazar formato");
        asegurar_mensaje_sin_trazas(&err_desc.mensaje);
    }

    // Sin frase previa, un archivo binario con formato desconocido sigue siendo rechazado claramente.
    let err_sin_frase = importar_bytes(&mut destino, &formato_ajeno, None)
        .expect_err("Debe rechazar formato ajeno sin frase");
    asegurar_mensaje_sin_trazas(&err_sin_frase.mensaje);
    assert_eq!(destino.obtener_eventos().unwrap(), eventos_previos);
}

#[test]
fn importar_error_sqlite_oculta_trazas_y_conserva_libro() {
    let dir = DirTemp::nuevo("importar_err_sqlite");
    let mut origen = bd_en(dir.path(), "origen");
    crear_cuenta_y_movimientos_base(&mut origen);

    let (archivo, _, _) =
        exportar_bytes(&origen, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    let (mut destino, eventos_previos) = preparar_destino_con_evento_previo(dir.path(), "destino");

    // Fuerza un error interno en SQLite durante la inserción de eventos.
    let conn = rusqlite::Connection::open(dir.path().join("destino.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER fallo_importacion BEFORE INSERT ON eventos_libro
         BEGIN SELECT RAISE(ABORT, 'fallo simulado'); END;",
    )
    .unwrap();

    let err = importar_bytes(&mut destino, &archivo, None)
        .expect_err("Debe fallar cuando SQLite aborta la transacción");
    assert_eq!(err.campo, "importacion");
    asegurar_mensaje_sin_trazas(&err.mensaje);
    assert_eq!(destino.obtener_eventos().unwrap(), eventos_previos);
}

#[test]
fn validar_frase_doble_rechaza_corta_y_confirmacion_distinta() {
    // Rechaza frases con menos de 12 caracteres útiles sobre el campo frase.
    for frase_corta in ["corta", "   abc123   ", "12345678901"] {
        let err = validar_frase_doble(frase_corta, frase_corta).unwrap_err();
        assert_eq!(err.campo, "frase");
    }

    // Rechaza confirmaciones distintas sobre el campo confirmacion.
    let err_distinta = validar_frase_doble(FRASE_PRUEBA, FRASE_INCORRECTA).unwrap_err();
    assert_eq!(err_distinta.campo, "confirmacion");

    let frase_con_espacio = format!("{FRASE_PRUEBA} ");
    let err_espacio = validar_frase_doble(FRASE_PRUEBA, &frase_con_espacio).unwrap_err();
    assert_eq!(err_espacio.campo, "confirmacion");

    // Acepta frases válidas cuando ambas coinciden exactamente.
    assert!(validar_frase_doble(FRASE_PRUEBA, FRASE_PRUEBA).is_ok());
}

#[test]
fn exportacion_cifrada_no_incluye_secretos_ni_frase() {
    let dir = DirTemp::nuevo("sin_secretos_cifrado");
    let mut repo = bd_en(dir.path(), "libro");
    crear_cuenta_y_movimientos_base(&mut repo);

    // Registra un token Git simulado en secretos y define un token de sesión.
    let token_git = "ghp_token_git_secreto_123456";
    let token_sesion = "jwt_token_sesion_secreto_999";
    let almacen = AlmacenSecretosMemoria::default();
    let config = ConfigSyncPersonal {
        tipo: TipoDestinoSync::Git,
        destino: "https://github.com/ejemplo/respaldo.git".to_string(),
        rama: Some("main".to_string()),
        usuario_git: Some("usuario-prueba".to_string()),
    };
    guardar_configuracion_sync(
        &repo,
        &almacen,
        &config,
        Some(FRASE_PRUEBA),
        Some(token_git),
    )
    .unwrap();
    std::fs::write(dir.path().join(".sesion_token"), token_sesion).unwrap();

    // Exporta cifrado y verifica ausencia de secretos fuera y dentro del respaldo.
    let (bytes, _, _) = exportar_bytes(
        &repo,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();

    let salida_cruda = String::from_utf8_lossy(&bytes);
    assert!(!salida_cruda.contains(token_git));
    assert!(!salida_cruda.contains(token_sesion));
    assert!(!salida_cruda.contains(FRASE_PRUEBA));

    let plano = descifrar(&bytes, FRASE_PRUEBA).unwrap();
    let texto_plano = String::from_utf8(plano).unwrap();
    assert!(!texto_plano.contains(token_git));
    assert!(!texto_plano.contains(token_sesion));
    assert!(!texto_plano.contains(FRASE_PRUEBA));
}

#[test]
fn encabezado_cifrado_expone_solo_metadatos_criptograficos() {
    let dir = DirTemp::nuevo("encabezado_rf_int_06");
    let mut repo = bd_en(dir.path(), "libro");
    crear_cuenta_y_movimientos_base(&mut repo);

    let params = ParametrosKdf::para_pruebas();
    let (bytes, _, _) =
        exportar_bytes(&repo, true, Some(FRASE_PRUEBA), Some(FRASE_PRUEBA), params).unwrap();

    assert_eq!(&bytes[..FORMATO_CIFRADO.len()], FORMATO_CIFRADO.as_bytes());

    // Comprueba los campos en claro de EncabezadoCifrado.
    let (encabezado, carga) = EncabezadoCifrado::desde_bytes(&bytes).unwrap();
    assert_eq!(encabezado.version, VERSION_FORMATO_ACTUAL);
    assert_eq!(encabezado.algoritmo_kdf, ID_KDF_ARGON2ID);
    assert_eq!(encabezado.algoritmo_cifrado, ID_CIFRADO_AES_256_GCM);
    assert_eq!(encabezado.parametros_kdf, params);
    assert_eq!(encabezado.sal.len(), 16);
    assert_ne!(encabezado.sal, [0u8; 16]);
    assert_eq!(encabezado.nonce.len(), 12);
    assert_ne!(encabezado.nonce, [0u8; 12]);
    assert!(!carga.is_empty());

    // Verifica que el encabezado en claro no filtra metadatos ni datos del libro.
    let claro = String::from_utf8_lossy(&bytes[..TAMANO_ENCABEZADO]);
    for dato_sensible in [
        "Efectivo USD",
        "Mercado semanal",
        "151.67",
        "Salario",
        "cuentas-claras-libro",
        "cantidad_eventos",
        FRASE_PRUEBA,
    ] {
        assert!(!claro.contains(dato_sensible));
    }
}

#[test]
fn exportacion_cifrada_no_muta_el_libro() {
    let dir = DirTemp::nuevo("no_mutacion_cifrada");
    let mut repo = bd_en(dir.path(), "libro");
    crear_cuenta_y_movimientos_base(&mut repo);

    let antes = repo.obtener_eventos().unwrap();
    exportar_bytes(
        &repo,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    let ruta = dir.path().join("respaldo.ccbackup");
    exportar_a_archivo(&repo, &ruta, true, Some(FRASE_PRUEBA), Some(FRASE_PRUEBA)).unwrap();
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
/// Comprueba que importar dos veces el mismo respaldo cifrado es idempotente.
fn importacion_doble_respaldo_cifrado_es_idempotente() {
    let dir = DirTemp::nuevo("doble_importacion_cifrada");
    let mut origen = bd_en(dir.path(), "origen");
    let cid = crear_cuenta_y_movimientos_base(&mut origen);

    let (bytes_cifrados, cantidad, _) = exportar_bytes(
        &origen,
        true,
        Some(FRASE_PRUEBA),
        Some(FRASE_PRUEBA),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(cantidad, 3);

    let mut destino = bd_en(dir.path(), "destino");
    let primera = importar_bytes(&mut destino, &bytes_cifrados, Some(FRASE_PRUEBA)).unwrap();
    assert_eq!(primera.nuevos, 3);
    assert_eq!(primera.ya_existian, 0);
    assert!(primera.rechazados.is_empty());

    let eventos_despues_primera = destino.obtener_eventos().unwrap();

    // Repite la importación del mismo respaldo cifrado para confirmar idempotencia (ESC-04).
    let segunda = importar_bytes(&mut destino, &bytes_cifrados, Some(FRASE_PRUEBA)).unwrap();
    assert_eq!(segunda.nuevos, 0);
    assert_eq!(segunda.ya_existian, 3);
    assert!(segunda.rechazados.is_empty());
    assert_eq!(destino.obtener_eventos().unwrap(), eventos_despues_primera);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&destino, &cid)
            .unwrap()
            .saldo_actual,
        "151.67"
    );
}
