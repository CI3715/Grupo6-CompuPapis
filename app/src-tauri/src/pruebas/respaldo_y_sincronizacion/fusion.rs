use super::*;

// =========================================================
// 2. PRUEBAS DE FUSIÓN, IDEMPOTENCIA, CONFLICTO Y GRUPOS
// =========================================================

#[test]
fn importacion_revierte_todo_si_sqlite_falla_a_mitad_del_lote() {
    let dir = DirTemp::nuevo("rollback_importacion");
    let mut origen = bd_en(dir.path(), "origen");
    crear_cuenta_y_movimientos_base(&mut origen);
    let (archivo, _, _) =
        exportar_bytes(&origen, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    let mut destino = bd_en(dir.path(), "destino");
    let conn = rusqlite::Connection::open(dir.path().join("destino.sqlite")).unwrap();
    conn.execute_batch("CREATE TRIGGER fallo_importacion BEFORE INSERT ON eventos_libro WHEN (SELECT count(*) FROM eventos_libro) = 1 BEGIN SELECT RAISE(ABORT, 'fallo simulado'); END;").unwrap();
    assert!(importar_bytes(&mut destino, &archivo, None).is_err());
    assert!(destino.obtener_eventos().unwrap().is_empty());
    conn.execute_batch("DROP TRIGGER fallo_importacion;")
        .unwrap();
    assert_eq!(
        importar_bytes(&mut destino, &archivo, None).unwrap().nuevos,
        3
    );
}

#[test]
fn importar_restaura_tasas_y_saldos_en_instalacion_nueva() {
    use crate::domain::ejecutar_listar_tasas;
    use crate::tasas_monedas::{Reloj, ejecutar_registrar_tasa};
    struct RelojPrueba;
    impl Reloj for RelojPrueba {
        fn ahora(&self) -> chrono::DateTime<chrono::Utc> {
            chrono::Utc::now()
        }
    }
    let dir = DirTemp::nuevo("restaurar_tasas");
    let mut origen = bd_en(dir.path(), "origen");
    let cuenta = crear_cuenta_y_movimientos_base(&mut origen);
    ejecutar_registrar_tasa(
        &mut origen,
        "USD",
        "VES",
        "36.50",
        "2026-01-01",
        "BCV",
        "prueba",
        &RelojPrueba,
        &crate::GeneradorUuid,
    )
    .unwrap();
    let tasas = ejecutar_listar_tasas(&origen).unwrap();
    let (archivo, cantidad, _) =
        exportar_bytes(&origen, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    let mut destino = bd_en(dir.path(), "destino");
    assert_eq!(
        importar_bytes(&mut destino, &archivo, None).unwrap().nuevos,
        cantidad
    );
    assert_eq!(ejecutar_listar_tasas(&destino).unwrap(), tasas);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&destino, &cuenta)
            .unwrap()
            .saldo_actual,
        "151.67"
    );
    assert_eq!(
        importar_bytes(&mut destino, &archivo, None).unwrap().nuevos,
        0
    );
}

#[test]
fn importaciones_concurrentes_del_mismo_archivo_no_duplican() {
    let dir = DirTemp::nuevo("importacion_concurrente");
    let mut origen = bd_en(dir.path(), "origen");
    let cuenta = crear_cuenta_y_movimientos_base(&mut origen);
    let (archivo, _, _) =
        exportar_bytes(&origen, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    let repo1 = bd_en(dir.path(), "destino");
    let repo2 = bd_en(dir.path(), "destino");
    let barrera = std::sync::Arc::new(std::sync::Barrier::new(2));
    let hilos: Vec<_> = [repo1, repo2]
        .into_iter()
        .map(|mut repo| {
            let archivo = archivo.clone();
            let barrera = barrera.clone();
            std::thread::spawn(move || {
                barrera.wait();
                importar_bytes(&mut repo, &archivo, None).unwrap()
            })
        })
        .collect();
    let resultados: Vec<_> = hilos.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(resultados.iter().map(|r| r.nuevos).sum::<usize>(), 3);
    assert_eq!(resultados.iter().map(|r| r.ya_existian).sum::<usize>(), 3);
    let destino = bd_en(dir.path(), "destino");
    assert_eq!(destino.obtener_eventos().unwrap().len(), 3);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&destino, &cuenta)
            .unwrap()
            .saldo_actual,
        "151.67"
    );
}

#[test]
fn importar_eventos_repetidos_en_un_archivo() {
    let dir = DirTemp::nuevo("eventos_repetidos");
    let mut origen = bd_en(dir.path(), "origen");
    let mut destino = bd_en(dir.path(), "destino");

    let cid = crear_cuenta_y_movimientos_base(&mut origen);
    let antes = origen.obtener_eventos().unwrap();

    let mut eventos = antes.clone();
    let ev = antes[0].clone();
    let mut distinto = ev.clone();

    // Cambiamos los datos pero dejamos el mismo id
    let mut datos: serde_json::Value = serde_json::from_str(&ev.datos_json).unwrap();
    datos["nombre"] = serde_json::json!("Otra cuenta");
    distinto.datos_json = datos.to_string();

    eventos.push(ev.clone());
    eventos.push(distinto);

    let texto = crate::respaldo::serializar_eventos_ndjson(&eventos, ev.momento_registro).unwrap();

    let res = importar_bytes(&mut destino, texto.as_bytes(), None).unwrap();

    assert_eq!(res.nuevos, 3);
    assert_eq!(res.ya_existian, 1);
    assert_eq!(res.rechazados.len(), 1);
    assert_eq!(res.rechazados[0].evento_id, ev.id);
    assert!(!res.rechazados[0].motivo.is_empty());

    let despues = destino.obtener_eventos().unwrap();
    assert_eq!(despues.len(), antes.len());

    // Vemos si quedaron los eventos originales
    for e in &antes {
        let guardado = despues.iter().find(|d| d.id == e.id).unwrap();
        assert!(crate::domain::eventos_equivalentes(e, guardado));
    }

    let res = importar_bytes(&mut destino, texto.as_bytes(), None).unwrap();

    assert_eq!(res.nuevos, 0);
    assert_eq!(res.ya_existian, 4);
    assert_eq!(res.rechazados.len(), 1);
    assert_eq!(destino.obtener_eventos().unwrap(), despues);

    let det = ejecutar_obtener_detalle_cuenta(&destino, &cid).unwrap();
    assert_eq!(det.saldo_actual, "151.67");
}

#[test]
fn importar_evento_invalido_al_final() {
    let dir = DirTemp::nuevo("evento_invalido");
    let mut origen = bd_en(dir.path(), "origen");
    let mut destino = bd_en(dir.path(), "destino");

    crear_cuenta_y_movimientos_base(&mut origen);

    let disp = destino.dispositivo_id().unwrap();
    let cuenta =
        ejecutar_crear_cuenta(&mut destino, "Local", "efectivo", "USD", "50.00", &disp).unwrap();

    let antes = destino.obtener_eventos().unwrap();

    let (archivo, _, _) =
        exportar_bytes(&origen, false, None, None, ParametrosKdf::para_pruebas()).unwrap();

    let texto = String::from_utf8(archivo.clone()).unwrap();
    let mut lineas: Vec<&str> = texto.lines().collect();
    let ultimo: serde_json::Value = serde_json::from_str(lineas.pop().unwrap()).unwrap();

    let cambios = [
        ("id", "id-invalido"),
        ("dispositivo_origen", ""),
        ("momento_registro", "2026-11-21T12:00:00-04:00"),
    ];

    // Probamos cambiando un dato del ultimo evento
    for (campo, valor) in cambios {
        let mut dato = ultimo.clone();
        dato[campo] = serde_json::json!(valor);

        let texto = format!("{}\n{}\n", lineas.join("\n"), dato);

        assert!(importar_bytes(&mut destino, texto.as_bytes(), None).is_err());
        assert_eq!(destino.obtener_eventos().unwrap(), antes);
    }

    // Hacemos que el movimiento pertenezca a una cuenta que no existe
    let mut dato = ultimo;
    dato["datos"]["cuenta_id"] = serde_json::json!("00000000-0000-4000-8000-000000000001");

    let texto = format!("{}\n{}\n", lineas.join("\n"), dato);

    assert!(parsear_eventos_ndjson(&texto).is_ok());
    assert!(importar_bytes(&mut destino, texto.as_bytes(), None).is_err());
    assert_eq!(destino.obtener_eventos().unwrap(), antes);

    let det = ejecutar_obtener_detalle_cuenta(&destino, cuenta.id()).unwrap();
    assert_eq!(det.saldo_actual, "50.00");

    // Probamos con el archivo original
    let res = importar_bytes(&mut destino, &archivo, None).unwrap();

    assert_eq!(res.nuevos, 3);
    assert!(res.rechazados.is_empty());
    assert_eq!(destino.obtener_eventos().unwrap().len(), antes.len() + 3);
}

#[test]
fn fusion_idempotente_archivo_antiguo_no_borra_y_conflicto_se_rechaza() {
    let dir = DirTemp::nuevo("fusion");
    let mut repo_a = bd_en(dir.path(), "a");
    let cid = crear_cuenta_y_movimientos_base(&mut repo_a);

    // Exportación inicial (3 eventos)
    let (respaldo_antiguo, total_exp, _) =
        exportar_bytes(&repo_a, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    assert_eq!(total_exp, 3);

    // Exportar no modifica el libro (RF-INT-01)
    assert_eq!(repo_a.obtener_eventos().unwrap().len(), 3);

    // Importar en instalación nueva (restauración completa)
    let mut repo_b = bd_en(dir.path(), "b");
    let r1 = importar_bytes(&mut repo_b, &respaldo_antiguo, None).unwrap();
    assert_eq!(r1.nuevos, 3);
    assert_eq!(r1.ya_existian, 0);
    assert!(r1.rechazados.is_empty());

    // Importar el mismo archivo dos veces -> 0 nuevos, 3 ya existían (RF-INT-02, ESC-04)
    let r2 = importar_bytes(&mut repo_b, &respaldo_antiguo, None).unwrap();
    assert_eq!(r2.nuevos, 0);
    assert_eq!(r2.ya_existian, 3);
    assert!(r2.rechazados.is_empty());

    // Agregar un movimiento nuevo en B y volver a importar el archivo ANTIGUO:
    // nunca borra eventos locales (INV-14)
    let disp_b = repo_b.dispositivo_id().unwrap();
    ejecutar_registrar_movimiento(
        &mut repo_b,
        RegistrarMovimiento {
            cuenta_id: &cid,
            tipo_str: "ingreso",
            monto_str: "50.00",
            fecha_str: "2026-11-22",
            categoria_str: "Ventas",
            nota_opt: None,
            dispositivo_id: &disp_b,
        },
    )
    .unwrap();
    let r_antiguo = importar_bytes(&mut repo_b, &respaldo_antiguo, None).unwrap();
    assert_eq!(r_antiguo.nuevos, 0);
    assert_eq!(r_antiguo.ya_existian, 3);
    assert_eq!(repo_b.obtener_eventos().unwrap().len(), 4);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&repo_b, &cid)
            .unwrap()
            .saldo_actual,
        "201.67"
    );

    // Conflicto: mismo identificador con contenido distinto -> rechazado con motivo;
    // el resto de eventos nuevos válidos sí se aplica normalmente (Sección 2.1 y 2.7)
    let mut eventos_existentes = repo_b.obtener_eventos().unwrap();
    let mut evento_conflictivo = eventos_existentes.remove(1);
    evento_conflictivo.datos_json = evento_conflictivo.datos_json.replace("100.00", "999.99");

    // Crear un cuarto evento válido en A y mezclarlo con el conflictivo
    let disp_a = repo_a.dispositivo_id().unwrap();
    ejecutar_registrar_movimiento(
        &mut repo_a,
        RegistrarMovimiento {
            cuenta_id: &cid,
            tipo_str: "gasto",
            monto_str: "10.00",
            fecha_str: "2026-11-23",
            categoria_str: "Transporte",
            nota_opt: Some("Bus".into()),
            dispositivo_id: &disp_a,
        },
    )
    .unwrap();
    let evento_nuevo_valido = repo_a.obtener_eventos().unwrap().pop().unwrap();

    let res_conflicto = repo_b
        .fusionar_eventos(&[evento_conflictivo.clone(), evento_nuevo_valido])
        .unwrap();
    assert_eq!(res_conflicto.nuevos, 1);
    assert_eq!(res_conflicto.rechazados.len(), 1);
    assert_eq!(res_conflicto.rechazados[0].evento_id, evento_conflictivo.id);
    assert!(!res_conflicto.rechazados[0].motivo.is_empty());

    // El saldo refleja 201.67 - 10.00 = 191.67 (el conflictivo 999.99 NO modificó el libro)
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&repo_b, &cid)
            .unwrap()
            .saldo_actual,
        "191.67"
    );
}

#[test]
fn fusion_en_distinto_orden() {
    use crate::domain::ejecutar_consultar_patrimonio;

    let dir = DirTemp::nuevo("orden_eventos");
    let mut a = bd_en(dir.path(), "a");
    let mut b = bd_en(dir.path(), "b");

    let disp = a.dispositivo_id().unwrap();
    let cuenta =
        ejecutar_crear_cuenta(&mut a, "Efectivo EUR", "efectivo", "EUR", "100.00", &disp).unwrap();

    let cid = cuenta.id();
    let inicial = a.obtener_eventos().unwrap();
    b.fusionar_eventos(&inicial).unwrap();

    let mut eventos = Vec::new();

    let tasas = [
        (4, "2026-11-20T16:00:00Z", "b", "9.00"),
        (3, "2026-11-21T16:00:00Z", "a", "8.00"),
        (1, "2026-11-21T16:00:00Z", "b", "2.00"),
        (2, "2026-11-21T16:00:00Z", "b", "3.00"),
    ];

    // Armamos los eventos de las tasas
    for (n, fecha, disp, valor) in tasas {
        let id = format!("00000000-0000-4000-8000-00000000000{}", n);
        let momento = chrono::DateTime::parse_from_rfc3339(fecha).unwrap();
        let momento = momento.with_timezone(&chrono::Utc);

        let datos = serde_json::json!({
            "id": id,
            "origen": "EUR",
            "destino": "USD",
            "valor": valor,
            "fecha": "2026-11-20",
            "fuente": "Prueba"
        });

        eventos.push(EventoLibro {
            id,
            tipo: "TasaRegistrada".into(),
            momento_registro: momento,
            dispositivo_origen: disp.into(),
            datos_json: datos.to_string(),
        });
    }

    // Pasamos los eventos al primer libro
    for ev in &eventos {
        let res = a.fusionar_eventos(std::slice::from_ref(ev)).unwrap();
        assert_eq!(res.nuevos, 1);
    }

    // Hacemos lo mismo pero al reves
    for i in (0..eventos.len()).rev() {
        let res = b.fusionar_eventos(&[eventos[i].clone()]).unwrap();
        assert_eq!(res.nuevos, 1);
    }

    assert_eq!(a.obtener_eventos().unwrap().len(), 5);
    assert_eq!(b.obtener_eventos().unwrap().len(), 5);

    let hoy = chrono::Local::now().date_naive();

    let det_a = ejecutar_obtener_detalle_cuenta(&a, cid).unwrap();
    let det_b = ejecutar_obtener_detalle_cuenta(&b, cid).unwrap();

    let pat_a = ejecutar_consultar_patrimonio(&a, None, hoy).unwrap();
    let pat_b = ejecutar_consultar_patrimonio(&b, None, hoy).unwrap();

    // Vemos si al final nos da lo mismo
    assert_eq!(det_a.saldo_actual, "100.00");
    assert_eq!(det_a.saldo_actual, det_b.saldo_actual);

    assert_eq!(pat_a.total.as_deref(), Some("300.00"));
    assert_eq!(pat_a.total, pat_b.total);

    assert_eq!(pat_a.filas[0].tasa.as_ref().unwrap().id, eventos[3].id);
    assert_eq!(pat_b.filas[0].tasa.as_ref().unwrap().id, eventos[3].id);
}

#[test]
fn gastos_de_grupo_descargados_en_dos_dispositivos_convergen_una_sola_vez() {
    let dir = DirTemp::nuevo("grupo_dedup");
    let mut disp1 = bd_en(dir.path(), "disp1");
    let mut disp2 = bd_en(dir.path(), "disp2");

    // Ambos parten de la misma cuenta USD
    let id1 = disp1.dispositivo_id().unwrap();
    let cuenta = ejecutar_crear_cuenta(
        &mut disp1,
        "Efectivo USD",
        "efectivo",
        "USD",
        "200.00",
        &id1,
    )
    .unwrap();
    let cid = cuenta.id().to_string();
    let (exp, _, _) =
        exportar_bytes(&disp1, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    importar_bytes(&mut disp2, &exp, None).unwrap();

    let grupo_id = Uuid::new_v4().to_string();
    let evento_servidor_id = Uuid::new_v4().to_string();
    let gasto_id = Uuid::new_v4().to_string();

    disp1.elegir_cuenta_grupo(&grupo_id, &cid).unwrap();
    disp2.elegir_cuenta_grupo(&grupo_id, &cid).unwrap();

    let cambio_servidor = EventoCambioRecibido {
        id: evento_servidor_id,
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id,
        grupo_nombre: "Viaje".into(),
        gasto_id,
        concepto: "Hotel".into(),
        fecha: "2026-11-20".into(),
        moneda: "USD".into(),
        monto_parte: "33.33".into(),
        incluye_centimos_redondeo: false,
    };

    // Ambos dispositivos descargan la misma parte del servidor por separado
    assert_eq!(
        disp1
            .aplicar_lote_cambios(1, vec![cambio_servidor.clone()])
            .unwrap(),
        1
    );
    assert_eq!(
        disp2
            .aplicar_lote_cambios(1, vec![cambio_servidor])
            .unwrap(),
        1
    );

    // Al fusionar disp2 en disp1, el evento derivado coincide y NO se duplica (Sección 2.1)
    let evs2 = disp2.obtener_eventos().unwrap();
    let res = disp1.fusionar_eventos(&evs2).unwrap();
    assert_eq!(res.nuevos, 0);
    assert_eq!(res.ya_existian, 2);
    assert!(res.rechazados.is_empty());

    let det = ejecutar_obtener_detalle_cuenta(&disp1, &cid).unwrap();
    assert_eq!(det.saldo_actual, "166.67");
    assert_eq!(det.movimientos.len(), 1);
}

#[test]
/// Comprueba el rechazo de un evento conflictivo con motivo mediante importar_bytes.
fn importar_archivo_con_conflicto_rechaza_con_motivo_sin_perder_locales() {
    let dir = DirTemp::nuevo("conflicto_extremo_a_extremo");
    let mut origen = bd_en(dir.path(), "origen");
    let cid = crear_cuenta_y_movimientos_base(&mut origen);

    let (respaldo_base, _, _) =
        exportar_bytes(&origen, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    let mut destino = bd_en(dir.path(), "destino");
    assert_eq!(
        importar_bytes(&mut destino, &respaldo_base, None)
            .unwrap()
            .nuevos,
        3
    );

    // Agrega un evento local en destino que debe conservarse tras la importación.
    let disp_dest = destino.dispositivo_id().unwrap();
    ejecutar_registrar_movimiento(
        &mut destino,
        RegistrarMovimiento {
            cuenta_id: &cid,
            tipo_str: "ingreso",
            monto_str: "50.00",
            fecha_str: "2026-11-22",
            categoria_str: "Ventas",
            nota_opt: None,
            dispositivo_id: &disp_dest,
        },
    )
    .unwrap();
    let eventos_locales_antes = destino.obtener_eventos().unwrap();
    assert_eq!(eventos_locales_antes.len(), 4);

    // Crea un movimiento nuevo válido en origen y altera otro ya existente.
    let disp_orig = origen.dispositivo_id().unwrap();
    ejecutar_registrar_movimiento(
        &mut origen,
        RegistrarMovimiento {
            cuenta_id: &cid,
            tipo_str: "gasto",
            monto_str: "10.00",
            fecha_str: "2026-11-23",
            categoria_str: "Transporte",
            nota_opt: Some("Bus".into()),
            dispositivo_id: &disp_orig,
        },
    )
    .unwrap();

    let mut eventos_origen = origen.obtener_eventos().unwrap();
    let id_conflictivo = eventos_origen[1].id.clone();
    eventos_origen[1].datos_json = eventos_origen[1].datos_json.replace("100.00", "999.99");

    let ndjson =
        crate::respaldo::serializar_eventos_ndjson(&eventos_origen, chrono::Utc::now()).unwrap();
    let res = importar_bytes(&mut destino, ndjson.as_bytes(), None).unwrap();

    assert_eq!(res.nuevos, 1);
    assert_eq!(res.ya_existian, 2);
    assert_eq!(res.rechazados.len(), 1);
    assert_eq!(res.rechazados[0].evento_id, id_conflictivo);
    assert_eq!(
        res.rechazados[0].motivo,
        "El identificador ya existe en el libro con un contenido distinto."
    );

    let eventos_destino = destino.obtener_eventos().unwrap();
    assert_eq!(eventos_destino.len(), 5);
    for ev_local in &eventos_locales_antes {
        assert!(eventos_destino.contains(ev_local));
    }
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&destino, &cid)
            .unwrap()
            .saldo_actual,
        "191.67"
    );
}

#[test]
/// Comprueba que fusionar_eventos devuelva un error controlado ante fallos de SQLite.
fn fusionar_eventos_oculta_errores_internos_de_sqlite() {
    let dir = DirTemp::nuevo("fusion_error_sqlite");
    let mut origen = bd_en(dir.path(), "origen");
    crear_cuenta_y_movimientos_base(&mut origen);
    let eventos = origen.obtener_eventos().unwrap();

    let mut destino = bd_en(dir.path(), "destino");
    let conn = rusqlite::Connection::open(dir.path().join("destino.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER fallo_fusion BEFORE INSERT ON eventos_libro
         BEGIN SELECT RAISE(ABORT, 'fallo interno sqlite'); END;",
    )
    .unwrap();

    let mensaje = destino
        .fusionar_eventos(&eventos)
        .expect_err("Debe fallar cuando SQLite aborta la inserción");
    let en_minusculas = mensaje.to_lowercase();
    assert!(!mensaje.trim().is_empty());
    assert!(!en_minusculas.contains("sqlite"));
    assert!(!en_minusculas.contains("rusqlite"));
    assert!(!en_minusculas.contains("fallo interno"));
    assert!(!en_minusculas.contains("abort"));
    assert!(destino.obtener_eventos().unwrap().is_empty());
}

// ---------------------------------------------------------
// Gastos de grupo elegidos en cuentas distintas (conflicto Entrega 8)
// ---------------------------------------------------------

/// Huella ordenada de todos los eventos: id, tipo, momento, origen y datos.
fn huella_eventos(repo: &RepositorioSqlite) -> Vec<String> {
    let mut huella: Vec<String> = repo
        .obtener_eventos()
        .unwrap()
        .iter()
        .map(|e| {
            format!(
                "{}|{}|{}|{}|{}",
                e.id,
                e.tipo,
                e.momento_registro.to_rfc3339(),
                e.dispositivo_origen,
                e.datos_json
            )
        })
        .collect();
    huella.sort();
    huella
}

/// Saldo y cantidad de movimientos de las dos cuentas.
fn saldos_y_conteos(
    repo: &RepositorioSqlite,
    c1: &str,
    c2: &str,
) -> (String, usize, String, usize) {
    let d1 = ejecutar_obtener_detalle_cuenta(repo, c1).unwrap();
    let d2 = ejecutar_obtener_detalle_cuenta(repo, c2).unwrap();
    (
        d1.saldo_actual,
        d1.movimientos.len(),
        d2.saldo_actual,
        d2.movimientos.len(),
    )
}

/// Dos dispositivos con las mismas cuentas (Efectivo y Banco). Cada uno elige una
/// cuenta distinta para el grupo y ambos descargan la misma parte del servidor
/// antes de sincronizar entre ellos.
fn escenario_cuentas_distintas(
    dir: &Path,
) -> (
    RepositorioSqlite,
    RepositorioSqlite,
    String,
    String,
    EventoCambioRecibido,
) {
    let mut a = bd_en(dir, "a");
    let mut b = bd_en(dir, "b");
    let disp = a.dispositivo_id().unwrap();
    let c1 = ejecutar_crear_cuenta(&mut a, "Efectivo", "efectivo", "USD", "200.00", &disp)
        .unwrap()
        .id()
        .to_string();
    let c2 = ejecutar_crear_cuenta(&mut a, "Banco", "efectivo", "USD", "200.00", &disp)
        .unwrap()
        .id()
        .to_string();
    let inicial = a.obtener_eventos().unwrap();
    b.fusionar_eventos(&inicial).unwrap();

    let grupo = Uuid::new_v4().to_string();
    a.elegir_cuenta_grupo(&grupo, &c1).unwrap();
    b.elegir_cuenta_grupo(&grupo, &c2).unwrap();

    let cambio = EventoCambioRecibido {
        id: Uuid::new_v4().to_string(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: grupo,
        grupo_nombre: "Viaje".into(),
        gasto_id: Uuid::new_v4().to_string(),
        concepto: "Hotel".into(),
        fecha: "2026-11-20".into(),
        moneda: "USD".into(),
        monto_parte: "33.33".into(),
        incluye_centimos_redondeo: false,
    };
    assert_eq!(a.aplicar_lote_cambios(1, vec![cambio.clone()]).unwrap(), 1);
    assert_eq!(b.aplicar_lote_cambios(1, vec![cambio.clone()]).unwrap(), 1);
    (a, b, c1, c2, cambio)
}

/// Sincroniza primero -> segundo y luego segundo -> primero.
/// Devuelve (nuevos, rechazados) de cada paso.
fn intercambiar(
    primero: &mut RepositorioSqlite,
    segundo: &mut RepositorioSqlite,
) -> [(usize, usize); 2] {
    let r1 = segundo
        .fusionar_eventos(&primero.obtener_eventos().unwrap())
        .unwrap();
    let r2 = primero
        .fusionar_eventos(&segundo.obtener_eventos().unwrap())
        .unwrap();
    [
        (r1.nuevos, r1.rechazados.len()),
        (r2.nuevos, r2.rechazados.len()),
    ]
}

fn comprobar_convergencia(a: &RepositorioSqlite, b: &RepositorioSqlite, c1: &str, c2: &str) {
    assert_eq!(
        huella_eventos(a),
        huella_eventos(b),
        "ambos libros deben tener exactamente los mismos eventos"
    );
    let (a1, am1, a2, am2) = saldos_y_conteos(a, c1, c2);
    let (b1, bm1, b2, bm2) = saldos_y_conteos(b, c1, c2);
    assert_eq!(
        a1, b1,
        "saldo de la primera cuenta distinto entre dispositivos"
    );
    assert_eq!(
        a2, b2,
        "saldo de la segunda cuenta distinto entre dispositivos"
    );
    assert_eq!((am1, am2), (bm1, bm2));
    assert_eq!(am1 + am2, 1, "el gasto debe aplicarse una sola vez");
    let mut saldos = vec![a1, a2];
    saldos.sort();
    assert_eq!(saldos, vec!["166.67".to_string(), "200.00".to_string()]);
}

fn ejecutar_convergencia_cuentas_distintas(a_primero: bool) {
    let dir = DirTemp::nuevo("grupo_convergencia");
    let (mut a, mut b, c1, c2, cambio) = escenario_cuentas_distintas(dir.path());

    let pasos = if a_primero {
        intercambiar(&mut a, &mut b)
    } else {
        intercambiar(&mut b, &mut a)
    };
    assert_eq!(pasos[0].1, 0, "el primer paso no debe rechazar eventos");
    assert_eq!(pasos[1].1, 0, "el segundo paso no debe rechazar eventos");
    comprobar_convergencia(&a, &b, &c1, &c2);

    // Repetir la sincronización y volver a descargar la parte: no cambia nada.
    let antes = huella_eventos(&a);
    let repeticion = if a_primero {
        intercambiar(&mut a, &mut b)
    } else {
        intercambiar(&mut b, &mut a)
    };
    assert_eq!(repeticion, [(0, 0), (0, 0)]);
    assert_eq!(a.aplicar_lote_cambios(1, vec![cambio.clone()]).unwrap(), 0);
    assert_eq!(b.aplicar_lote_cambios(1, vec![cambio]).unwrap(), 0);
    assert_eq!(huella_eventos(&a), antes);
    comprobar_convergencia(&a, &b, &c1, &c2);
}

#[test]
fn gasto_de_grupo_en_cuentas_distintas_converge_sincronizando_a_luego_b() {
    ejecutar_convergencia_cuentas_distintas(true);
}

#[test]
fn gasto_de_grupo_en_cuentas_distintas_converge_sincronizando_b_luego_a() {
    ejecutar_convergencia_cuentas_distintas(false);
}

// ---------------------------------------------------------
// Conflicto heredado: mismo id, cuentas distintas (formato anterior)
// ---------------------------------------------------------

/// Construye el evento tal como lo generaba la versión anterior: el id del evento y
/// el movimiento se derivan solo del id del servidor, sin la cuenta.
fn evento_gasto_grupo_formato_anterior(
    repo: &RepositorioSqlite,
    cuenta_id: &str,
    evento_servidor_id: &str,
    grupo_id: &str,
) -> crate::domain::EventoLibro {
    let momento_cuenta = repo
        .obtener_eventos()
        .unwrap()
        .into_iter()
        .find(|e| e.tipo == "CuentaCreada" && e.datos_json.contains(cuenta_id))
        .unwrap()
        .momento_registro;
    let datos = crate::domain::DatosGastoDeGrupoAplicado {
        movimiento_id: crate::domain::id_derivado_evento_servidor(
            "cuentas-claras:gasto-grupo-mov",
            evento_servidor_id,
        ),
        cuenta_id: cuenta_id.to_string(),
        evento_servidor_id: evento_servidor_id.to_string(),
        grupo_id: grupo_id.to_string(),
        gasto_id: "gasto-heredado".to_string(),
        concepto: "Viaje · Hotel".to_string(),
        fecha: "2026-11-20".to_string(),
        monto: crate::domain::Monto::nuevo(
            "33.33".parse::<rust_decimal::Decimal>().unwrap(),
            "USD",
        )
        .unwrap(),
        incluye_centimos_redondeo: false,
        categoria_id: None,
        categoria: None,
    };
    crate::domain::EventoLibro {
        id: crate::domain::id_derivado_evento_servidor(
            "cuentas-claras:gasto-grupo-ev",
            evento_servidor_id,
        ),
        tipo: "GastoDeGrupoAplicado".into(),
        momento_registro: momento_cuenta + chrono::Duration::milliseconds(1),
        dispositivo_origen: "servidor".into(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    }
}

/// Dos libros que ya tienen el conflicto: mismo id de evento, una variante apunta a
/// Efectivo (libro A) y la otra a Banco (libro B).
fn escenario_conflicto_heredado(
    dir: &Path,
) -> (RepositorioSqlite, RepositorioSqlite, String, String, String) {
    let mut a = bd_en(dir, "a");
    let mut b = bd_en(dir, "b");
    let disp = a.dispositivo_id().unwrap();
    let c1 = ejecutar_crear_cuenta(&mut a, "Efectivo", "efectivo", "USD", "200.00", &disp)
        .unwrap()
        .id()
        .to_string();
    let c2 = ejecutar_crear_cuenta(&mut a, "Banco", "efectivo", "USD", "200.00", &disp)
        .unwrap()
        .id()
        .to_string();
    b.fusionar_eventos(&a.obtener_eventos().unwrap()).unwrap();

    let servidor_id = Uuid::new_v4().to_string();
    let grupo = Uuid::new_v4().to_string();
    let ev_a = evento_gasto_grupo_formato_anterior(&a, &c1, &servidor_id, &grupo);
    let ev_b = evento_gasto_grupo_formato_anterior(&b, &c2, &servidor_id, &grupo);
    assert_eq!(
        ev_a.id, ev_b.id,
        "el conflicto heredado comparte id de evento"
    );
    assert_ne!(ev_a.datos_json, ev_b.datos_json);
    assert_eq!(a.fusionar_eventos(&[ev_a]).unwrap().nuevos, 1);
    assert_eq!(b.fusionar_eventos(&[ev_b]).unwrap().nuevos, 1);
    (a, b, c1, c2, servidor_id)
}

#[test]
fn conflicto_heredado_se_informa_en_ambos_sentidos_y_no_modifica_los_libros() {
    let dir = DirTemp::nuevo("conflicto_heredado");
    let (mut a, mut b, c1, c2, _) = escenario_conflicto_heredado(dir.path());
    let eventos_a = a.obtener_eventos().unwrap();
    let eventos_b = b.obtener_eventos().unwrap();
    let saldos_a = saldos_y_conteos(&a, &c1, &c2);
    let saldos_b = saldos_y_conteos(&b, &c1, &c2);

    // Se informa en cada sentido y se repite igual al volver a sincronizar.
    for _ in 0..2 {
        let r_a = a.fusionar_eventos(&eventos_b).unwrap();
        let r_b = b.fusionar_eventos(&eventos_a).unwrap();
        assert_eq!((r_a.nuevos, r_a.rechazados.len()), (0, 1));
        assert_eq!((r_b.nuevos, r_b.rechazados.len()), (0, 1));
    }

    // Ningún evento existente se reemplaza, se borra ni se modifica.
    assert_eq!(a.obtener_eventos().unwrap(), eventos_a);
    assert_eq!(b.obtener_eventos().unwrap(), eventos_b);
    assert_eq!(saldos_y_conteos(&a, &c1, &c2), saldos_a);
    assert_eq!(saldos_y_conteos(&b, &c1, &c2), saldos_b);
}

#[test]
fn fusion_interrumpida_con_conflicto_heredado_no_deja_cambios_parciales() {
    let dir = DirTemp::nuevo("conflicto_interrumpido");
    let (mut a, mut b, _c1, _c2, _) = escenario_conflicto_heredado(dir.path());
    let disp = a.dispositivo_id().unwrap();
    ejecutar_crear_cuenta(&mut a, "Extra 1", "efectivo", "USD", "10.00", &disp).unwrap();
    ejecutar_crear_cuenta(&mut a, "Extra 2", "efectivo", "USD", "20.00", &disp).unwrap();
    let eventos_a = a.obtener_eventos().unwrap();
    let antes_b = b.obtener_eventos().unwrap();

    // Falla al insertar el segundo evento nuevo (B ya tiene 2 cuentas y recibe 2 más).
    let conn = rusqlite::Connection::open(dir.path().join("b.sqlite")).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER fallo_fusion BEFORE INSERT ON eventos_libro \
         WHEN (SELECT count(*) FROM eventos_libro WHERE tipo = 'CuentaCreada') = 3 \
         BEGIN SELECT RAISE(ABORT, 'fallo simulado'); END;",
    )
    .unwrap();
    assert!(b.fusionar_eventos(&eventos_a).is_err());
    assert_eq!(
        b.obtener_eventos().unwrap(),
        antes_b,
        "una fusión interrumpida no puede dejar eventos a medias"
    );

    // Al reintentar sin el fallo se completa y el conflicto se sigue informando.
    conn.execute_batch("DROP TRIGGER fallo_fusion;").unwrap();
    let r = b.fusionar_eventos(&eventos_a).unwrap();
    assert_eq!(r.nuevos, 2);
    assert_eq!(r.rechazados.len(), 1);
    let propio_antes = antes_b
        .iter()
        .find(|e| e.tipo == "GastoDeGrupoAplicado")
        .unwrap();
    let propio_despues = b
        .obtener_eventos()
        .unwrap()
        .into_iter()
        .find(|e| e.tipo == "GastoDeGrupoAplicado")
        .unwrap();
    assert_eq!(&propio_despues, propio_antes, "el evento propio no se toca");
    let r2 = b.fusionar_eventos(&eventos_a).unwrap();
    assert_eq!((r2.nuevos, r2.rechazados.len()), (0, 1));
}

// ---------------------------------------------------------
// Dos variantes del mismo gasto con ids de evento distintos
// ---------------------------------------------------------

/// Igual que el evento del formato anterior, pero con un id de evento propio de la
/// cuenta (así lo generará el formato nuevo). El movimiento sigue siendo el mismo.
fn evento_gasto_grupo_variante(
    repo: &RepositorioSqlite,
    cuenta_id: &str,
    evento_servidor_id: &str,
    grupo_id: &str,
) -> crate::domain::EventoLibro {
    let mut ev = evento_gasto_grupo_formato_anterior(repo, cuenta_id, evento_servidor_id, grupo_id);
    ev.id = crate::domain::id_derivado_evento_servidor(
        &format!("prueba:variante:{cuenta_id}"),
        evento_servidor_id,
    );
    ev
}

fn ejecutar_variantes_con_ids_distintos(a_primero: bool) {
    let dir = DirTemp::nuevo("variantes_ids_distintos");
    let mut a = bd_en(dir.path(), "a");
    let mut b = bd_en(dir.path(), "b");
    let disp = a.dispositivo_id().unwrap();
    let c1 = ejecutar_crear_cuenta(&mut a, "Efectivo", "efectivo", "USD", "200.00", &disp)
        .unwrap()
        .id()
        .to_string();
    let c2 = ejecutar_crear_cuenta(&mut a, "Banco", "efectivo", "USD", "200.00", &disp)
        .unwrap()
        .id()
        .to_string();
    b.fusionar_eventos(&a.obtener_eventos().unwrap()).unwrap();

    let servidor_id = Uuid::new_v4().to_string();
    let grupo = Uuid::new_v4().to_string();
    let ev_a = evento_gasto_grupo_variante(&a, &c1, &servidor_id, &grupo);
    let ev_b = evento_gasto_grupo_variante(&b, &c2, &servidor_id, &grupo);
    assert_ne!(ev_a.id, ev_b.id);
    assert_eq!(a.fusionar_eventos(&[ev_a]).unwrap().nuevos, 1);
    assert_eq!(b.fusionar_eventos(&[ev_b]).unwrap().nuevos, 1);

    let pasos = if a_primero {
        intercambiar(&mut a, &mut b)
    } else {
        intercambiar(&mut b, &mut a)
    };
    assert_eq!(
        pasos,
        [(1, 0), (1, 0)],
        "cada libro recibe la variante ajena sin rechazos"
    );
    comprobar_convergencia(&a, &b, &c1, &c2);

    let antes = huella_eventos(&a);
    let repeticion = if a_primero {
        intercambiar(&mut a, &mut b)
    } else {
        intercambiar(&mut b, &mut a)
    };
    assert_eq!(repeticion, [(0, 0), (0, 0)]);
    assert_eq!(huella_eventos(&a), antes);
    comprobar_convergencia(&a, &b, &c1, &c2);
}

#[test]
fn variantes_con_ids_distintos_se_proyectan_una_sola_vez_a_luego_b() {
    ejecutar_variantes_con_ids_distintos(true);
}

#[test]
fn variantes_con_ids_distintos_se_proyectan_una_sola_vez_b_luego_a() {
    ejecutar_variantes_con_ids_distintos(false);
}

#[test]
fn id_de_evento_de_gasto_de_grupo_depende_de_la_cuenta_y_es_estable() {
    let servidor = Uuid::new_v4().to_string();
    let c1 = Uuid::new_v4().to_string();
    let c2 = Uuid::new_v4().to_string();
    let id1 = crate::domain::id_evento_gasto_grupo(&servidor, &c1);
    assert_eq!(id1, crate::domain::id_evento_gasto_grupo(&servidor, &c1));
    assert_ne!(id1, crate::domain::id_evento_gasto_grupo(&servidor, &c2));
    assert_ne!(
        id1,
        crate::domain::id_derivado_evento_servidor("cuentas-claras:gasto-grupo-ev", &servidor),
        "no debe coincidir con el id del formato anterior"
    );
}

// ---------------------------------------------------------
// Partes pendientes (el usuario elige la cuenta después de descargar)
// ---------------------------------------------------------

/// A eligió Efectivo y aplicó el gasto. B descargó la misma parte sin cuenta elegida,
/// así que la tiene pendiente.
fn escenario_parte_pendiente(
    dir: &Path,
) -> (
    RepositorioSqlite,
    RepositorioSqlite,
    String,
    String,
    String,
    EventoCambioRecibido,
) {
    let mut a = bd_en(dir, "a");
    let mut b = bd_en(dir, "b");
    let disp = a.dispositivo_id().unwrap();
    let c1 = ejecutar_crear_cuenta(&mut a, "Efectivo", "efectivo", "USD", "200.00", &disp)
        .unwrap()
        .id()
        .to_string();
    let c2 = ejecutar_crear_cuenta(&mut a, "Banco", "efectivo", "USD", "200.00", &disp)
        .unwrap()
        .id()
        .to_string();
    b.fusionar_eventos(&a.obtener_eventos().unwrap()).unwrap();

    let grupo = Uuid::new_v4().to_string();
    a.elegir_cuenta_grupo(&grupo, &c1).unwrap();
    let cambio = EventoCambioRecibido {
        id: Uuid::new_v4().to_string(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: grupo.clone(),
        grupo_nombre: "Viaje".into(),
        gasto_id: Uuid::new_v4().to_string(),
        concepto: "Hotel".into(),
        fecha: "2026-11-20".into(),
        moneda: "USD".into(),
        monto_parte: "33.33".into(),
        incluye_centimos_redondeo: false,
    };
    assert_eq!(a.aplicar_lote_cambios(1, vec![cambio.clone()]).unwrap(), 1);
    b.aplicar_lote_cambios(1, vec![cambio.clone()]).unwrap();
    assert_eq!(b.listar_pendientes_aplicar().unwrap().len(), 1);
    (a, b, c1, c2, grupo, cambio)
}

fn contar_gastos_grupo(repo: &RepositorioSqlite) -> usize {
    repo.obtener_eventos()
        .unwrap()
        .iter()
        .filter(|e| e.tipo == "GastoDeGrupoAplicado")
        .count()
}

#[test]
fn parte_pendiente_ya_aplicada_por_fusion_no_crea_una_segunda_variante() {
    let dir = DirTemp::nuevo("pendiente_ya_aplicada");
    let (mut a, mut b, c1, c2, grupo, _) = escenario_parte_pendiente(dir.path());

    // El gasto llega por fusión antes de que B elija cuenta.
    b.fusionar_eventos(&a.obtener_eventos().unwrap()).unwrap();
    assert_eq!(contar_gastos_grupo(&b), 1);

    // B elige otra cuenta: la parte pendiente se da por atendida sin crear otro evento.
    assert_eq!(b.elegir_cuenta_grupo(&grupo, &c2).unwrap(), 0);
    assert!(b.listar_pendientes_aplicar().unwrap().is_empty());
    assert_eq!(contar_gastos_grupo(&b), 1, "no debe haber segunda variante");

    let r = a.fusionar_eventos(&b.obtener_eventos().unwrap()).unwrap();
    assert_eq!((r.nuevos, r.rechazados.len()), (0, 0));
    comprobar_convergencia(&a, &b, &c1, &c2);
}

#[test]
fn parte_pendiente_y_descarga_directa_con_la_misma_cuenta_generan_el_mismo_evento() {
    let dir = DirTemp::nuevo("pendiente_misma_cuenta");
    let (mut a, mut b, c1, c2, grupo, _) = escenario_parte_pendiente(dir.path());

    // B elige la misma cuenta que A antes de sincronizar.
    assert_eq!(b.elegir_cuenta_grupo(&grupo, &c1).unwrap(), 1);
    assert!(b.listar_pendientes_aplicar().unwrap().is_empty());

    assert_eq!(intercambiar(&mut a, &mut b), [(0, 0), (0, 0)]);
    assert_eq!(contar_gastos_grupo(&a), 1);
    assert_eq!(contar_gastos_grupo(&b), 1);
    comprobar_convergencia(&a, &b, &c1, &c2);
}

fn ejecutar_pendiente_con_cuentas_distintas(a_primero: bool) {
    let dir = DirTemp::nuevo("pendiente_cuentas_distintas");
    let (mut a, mut b, c1, c2, grupo, cambio) = escenario_parte_pendiente(dir.path());

    // B elige Banco antes de sincronizar; A aplicó el gasto a Efectivo.
    assert_eq!(b.elegir_cuenta_grupo(&grupo, &c2).unwrap(), 1);

    let pasos = if a_primero {
        intercambiar(&mut a, &mut b)
    } else {
        intercambiar(&mut b, &mut a)
    };
    assert_eq!((pasos[0].1, pasos[1].1), (0, 0), "no debe haber rechazos");
    comprobar_convergencia(&a, &b, &c1, &c2);

    let antes = huella_eventos(&a);
    let repeticion = if a_primero {
        intercambiar(&mut a, &mut b)
    } else {
        intercambiar(&mut b, &mut a)
    };
    assert_eq!(repeticion, [(0, 0), (0, 0)]);
    assert_eq!(a.aplicar_lote_cambios(1, vec![cambio.clone()]).unwrap(), 0);
    assert_eq!(b.aplicar_lote_cambios(1, vec![cambio]).unwrap(), 0);
    assert_eq!(huella_eventos(&a), antes);
    comprobar_convergencia(&a, &b, &c1, &c2);
}

#[test]
fn parte_pendiente_con_cuenta_distinta_converge_sincronizando_a_luego_b() {
    ejecutar_pendiente_con_cuentas_distintas(true);
}

#[test]
fn parte_pendiente_con_cuenta_distinta_converge_sincronizando_b_luego_a() {
    ejecutar_pendiente_con_cuentas_distintas(false);
}

#[test]
fn evento_de_resolucion_de_gasto_de_grupo_se_valida_por_sus_campos() {
    let tipo = "GastoDeGrupoCuentaResuelta";
    assert!(crate::domain::datos_evento_validos(
        tipo,
        r#"{"evento_servidor_id":"s","cuenta_id":"c"}"#
    ));
    assert!(!crate::domain::datos_evento_validos(
        tipo,
        r#"{"evento_servidor_id":"","cuenta_id":"c"}"#
    ));
    assert!(!crate::domain::datos_evento_validos(
        tipo,
        r#"{"cuenta_id":"c"}"#
    ));
}

// ---------------------------------------------------------
// Resolución del usuario: a qué cuenta se aplica un gasto de grupo
// ---------------------------------------------------------

/// Evento de resolución escrito `segundos` después del último evento del libro.
fn evento_resolucion(
    repo: &RepositorioSqlite,
    evento_servidor_id: &str,
    cuenta_id: &str,
    segundos: i64,
) -> crate::domain::EventoLibro {
    let ultimo = repo
        .obtener_eventos()
        .unwrap()
        .iter()
        .map(|e| e.momento_registro)
        .max()
        .unwrap();
    let datos = crate::domain::DatosGastoDeGrupoCuentaResuelta {
        evento_servidor_id: evento_servidor_id.to_string(),
        cuenta_id: cuenta_id.to_string(),
    };
    crate::domain::EventoLibro {
        id: Uuid::new_v4().to_string(),
        tipo: "GastoDeGrupoCuentaResuelta".into(),
        momento_registro: ultimo + chrono::Duration::seconds(segundos),
        dispositivo_origen: repo.dispositivo_id().unwrap(),
        datos_json: serde_json::to_string(&datos).unwrap(),
    }
}

/// La cuenta que hoy conserva 200.00 (la que no recibió el gasto).
fn cuenta_sin_gasto(repo: &RepositorioSqlite, c1: &str, c2: &str) -> String {
    let d1 = ejecutar_obtener_detalle_cuenta(repo, c1).unwrap();
    if d1.saldo_actual == "200.00" {
        c1.to_string()
    } else {
        c2.to_string()
    }
}

#[test]
fn resolucion_mueve_el_gasto_a_la_cuenta_elegida_y_ambos_dispositivos_convergen() {
    let dir = DirTemp::nuevo("resolucion_mueve");
    let (mut a, mut b, c1, c2, cambio) = escenario_cuentas_distintas(dir.path());
    intercambiar(&mut a, &mut b);
    comprobar_convergencia(&a, &b, &c1, &c2);

    let destino = cuenta_sin_gasto(&a, &c1, &c2);
    let resolucion = evento_resolucion(&a, &cambio.id, &destino, 1);
    assert_eq!(a.fusionar_eventos(&[resolucion]).unwrap().nuevos, 1);

    // La resolución viaja como cualquier otro evento: B la recibe, A no recibe nada.
    assert_eq!(intercambiar(&mut a, &mut b), [(1, 0), (0, 0)]);
    comprobar_convergencia(&a, &b, &c1, &c2);
    for repo in [&a, &b] {
        let detalle = ejecutar_obtener_detalle_cuenta(repo, &destino).unwrap();
        assert_eq!(
            detalle.saldo_actual, "166.67",
            "el gasto debe estar en la cuenta elegida"
        );
    }

    // Nada se borra: las dos variantes del gasto siguen en el libro.
    assert_eq!(contar_gastos_grupo(&a), 2);
    assert_eq!(contar_gastos_grupo(&b), 2);

    // Repetir la sincronización no cambia nada.
    let antes = huella_eventos(&a);
    assert_eq!(intercambiar(&mut a, &mut b), [(0, 0), (0, 0)]);
    assert_eq!(huella_eventos(&a), antes);
}

#[test]
fn resolucion_hacia_una_cuenta_inexistente_se_ignora_sin_romper_el_libro() {
    let dir = DirTemp::nuevo("resolucion_inexistente");
    let (mut a, mut b, c1, c2, cambio) = escenario_cuentas_distintas(dir.path());
    intercambiar(&mut a, &mut b);
    let saldos = saldos_y_conteos(&a, &c1, &c2);

    let resolucion = evento_resolucion(&a, &cambio.id, "cuenta-que-no-existe", 1);
    assert_eq!(a.fusionar_eventos(&[resolucion]).unwrap().nuevos, 1);
    assert_eq!(saldos_y_conteos(&a, &c1, &c2), saldos);

    assert_eq!(intercambiar(&mut a, &mut b), [(1, 0), (0, 0)]);
    comprobar_convergencia(&a, &b, &c1, &c2);
}

#[test]
fn con_varias_resoluciones_gana_la_ultima_sin_importar_el_orden_de_llegada() {
    let dir = DirTemp::nuevo("resolucion_ultima_gana");
    let (mut a, mut b, c1, c2, cambio) = escenario_cuentas_distintas(dir.path());
    intercambiar(&mut a, &mut b);

    let primera = evento_resolucion(&a, &cambio.id, &c1, 1);
    let segunda = evento_resolucion(&a, &cambio.id, &c2, 2);
    a.fusionar_eventos(std::slice::from_ref(&primera)).unwrap();
    a.fusionar_eventos(std::slice::from_ref(&segunda)).unwrap();
    b.fusionar_eventos(&[segunda]).unwrap();
    b.fusionar_eventos(&[primera]).unwrap();

    assert_eq!(intercambiar(&mut a, &mut b), [(0, 0), (0, 0)]);
    comprobar_convergencia(&a, &b, &c1, &c2);
    for repo in [&a, &b] {
        assert_eq!(
            ejecutar_obtener_detalle_cuenta(repo, &c2)
                .unwrap()
                .saldo_actual,
            "166.67"
        );
        assert_eq!(
            ejecutar_obtener_detalle_cuenta(repo, &c1)
                .unwrap()
                .saldo_actual,
            "200.00"
        );
    }
}

// ---------------------------------------------------------
// Operación "resolver": el usuario decide la cuenta de un gasto de grupo
// ---------------------------------------------------------

fn crear_trigger_de_fallo(dir: &Path, bd: &str, nombre: &str, tipo: &str) -> rusqlite::Connection {
    let conn = rusqlite::Connection::open(dir.join(format!("{bd}.sqlite"))).unwrap();
    conn.execute_batch(&format!(
        "CREATE TRIGGER {nombre} BEFORE INSERT ON eventos_libro \
         WHEN NEW.tipo = '{tipo}' \
         BEGIN SELECT RAISE(ABORT, 'fallo simulado'); END;"
    ))
    .unwrap();
    conn
}

#[test]
fn resolver_cuenta_registra_un_evento_nuevo_y_ambos_dispositivos_convergen() {
    let dir = DirTemp::nuevo("resolver_convergen");
    let (mut a, mut b, c1, c2, cambio) = escenario_cuentas_distintas(dir.path());
    intercambiar(&mut a, &mut b);
    comprobar_convergencia(&a, &b, &c1, &c2);
    let destino = cuenta_sin_gasto(&a, &c1, &c2);
    let antes = a.obtener_eventos().unwrap();

    a.resolver_cuenta_gasto_grupo(&cambio.id, &destino).unwrap();

    // Solo se agrega un evento; ninguno existente cambia ni se borra.
    let despues = a.obtener_eventos().unwrap();
    assert_eq!(despues.len(), antes.len() + 1);
    for e in &antes {
        assert!(
            despues.contains(e),
            "un evento existente cambió o desapareció"
        );
    }
    assert_eq!(
        despues
            .iter()
            .filter(|e| e.tipo == "GastoDeGrupoCuentaResuelta")
            .count(),
        1
    );

    // La resolución llega al otro dispositivo por la sincronización normal.
    assert_eq!(intercambiar(&mut a, &mut b), [(1, 0), (0, 0)]);
    comprobar_convergencia(&a, &b, &c1, &c2);
    for repo in [&a, &b] {
        let detalle = ejecutar_obtener_detalle_cuenta(repo, &destino).unwrap();
        assert_eq!(detalle.saldo_actual, "166.67");
    }
    let huella = huella_eventos(&a);
    assert_eq!(intercambiar(&mut a, &mut b), [(0, 0), (0, 0)]);
    assert_eq!(huella_eventos(&a), huella);
}

#[test]
fn resolver_cuenta_rechaza_gasto_o_cuenta_inexistente_sin_tocar_el_libro() {
    let dir = DirTemp::nuevo("resolver_invalido");
    let (mut a, mut b, c1, _c2, cambio) = escenario_cuentas_distintas(dir.path());
    intercambiar(&mut a, &mut b);
    let antes = huella_eventos(&a);

    assert!(
        a.resolver_cuenta_gasto_grupo("gasto-que-no-existe", &c1)
            .is_err()
    );
    assert!(
        a.resolver_cuenta_gasto_grupo(&cambio.id, "cuenta-que-no-existe")
            .is_err()
    );
    assert_eq!(huella_eventos(&a), antes);
}

#[test]
fn conflicto_heredado_se_resuelve_con_un_evento_nuevo_sin_tocar_el_evento_en_conflicto() {
    let dir = DirTemp::nuevo("heredado_resuelto");
    let (mut a, mut b, c1, c2, servidor_id) = escenario_conflicto_heredado(dir.path());
    let gasto = |r: &RepositorioSqlite| {
        r.obtener_eventos()
            .unwrap()
            .into_iter()
            .find(|e| e.tipo == "GastoDeGrupoAplicado")
            .unwrap()
    };
    let en_conflicto_a = gasto(&a);
    let en_conflicto_b = gasto(&b);
    assert_ne!(
        saldos_y_conteos(&a, &c1, &c2),
        saldos_y_conteos(&b, &c1, &c2),
        "antes de resolver los saldos difieren"
    );

    // El usuario de A decide que el gasto va a Banco (c2).
    a.resolver_cuenta_gasto_grupo(&servidor_id, &c2).unwrap();

    // El conflicto sigue informándose (mismo id, contenido distinto), pero la
    // resolución se acepta y llega a B.
    assert_eq!(intercambiar(&mut a, &mut b), [(1, 1), (0, 1)]);
    assert_eq!(
        saldos_y_conteos(&a, &c1, &c2),
        saldos_y_conteos(&b, &c1, &c2)
    );
    for repo in [&a, &b] {
        assert_eq!(
            ejecutar_obtener_detalle_cuenta(repo, &c1)
                .unwrap()
                .saldo_actual,
            "200.00"
        );
        assert_eq!(
            ejecutar_obtener_detalle_cuenta(repo, &c2)
                .unwrap()
                .saldo_actual,
            "166.67"
        );
    }

    // Cada libro conserva su propio evento en conflicto, sin modificar.
    assert_eq!(gasto(&a), en_conflicto_a);
    assert_eq!(gasto(&b), en_conflicto_b);
    assert_ne!(en_conflicto_a, en_conflicto_b);

    // Repetir la sincronización no cambia nada.
    assert_eq!(intercambiar(&mut a, &mut b), [(0, 1), (0, 1)]);
    assert_eq!(
        saldos_y_conteos(&a, &c1, &c2),
        saldos_y_conteos(&b, &c1, &c2)
    );
}

#[test]
fn interrupcion_al_guardar_la_resolucion_no_deja_cambios_y_se_puede_reintentar() {
    let dir = DirTemp::nuevo("resolucion_interrumpida_local");
    let (mut a, _b, c1, c2, servidor_id) = escenario_conflicto_heredado(dir.path());
    let antes = a.obtener_eventos().unwrap();
    let saldos = saldos_y_conteos(&a, &c1, &c2);

    let conn = crear_trigger_de_fallo(
        dir.path(),
        "a",
        "fallo_resolucion",
        "GastoDeGrupoCuentaResuelta",
    );
    assert!(a.resolver_cuenta_gasto_grupo(&servidor_id, &c2).is_err());
    assert_eq!(
        a.obtener_eventos().unwrap(),
        antes,
        "no debe quedar nada a medias"
    );
    assert_eq!(saldos_y_conteos(&a, &c1, &c2), saldos);

    conn.execute_batch("DROP TRIGGER fallo_resolucion;")
        .unwrap();
    a.resolver_cuenta_gasto_grupo(&servidor_id, &c2).unwrap();
    assert_eq!(a.obtener_eventos().unwrap().len(), antes.len() + 1);
}

#[test]
fn interrupcion_al_recibir_la_resolucion_no_deja_cambios_parciales() {
    let dir = DirTemp::nuevo("resolucion_interrumpida_recepcion");
    let (mut a, mut b, c1, c2, servidor_id) = escenario_conflicto_heredado(dir.path());
    let disp = a.dispositivo_id().unwrap();
    ejecutar_crear_cuenta(&mut a, "Extra", "efectivo", "USD", "10.00", &disp).unwrap();
    a.resolver_cuenta_gasto_grupo(&servidor_id, &c2).unwrap();
    let eventos_a = a.obtener_eventos().unwrap();
    let antes_b = b.obtener_eventos().unwrap();

    // B recibe primero la cuenta extra y falla al guardar la resolución.
    let conn = crear_trigger_de_fallo(
        dir.path(),
        "b",
        "fallo_recepcion",
        "GastoDeGrupoCuentaResuelta",
    );
    assert!(b.fusionar_eventos(&eventos_a).is_err());
    assert_eq!(
        b.obtener_eventos().unwrap(),
        antes_b,
        "la cuenta extra tampoco puede quedar guardada"
    );

    conn.execute_batch("DROP TRIGGER fallo_recepcion;").unwrap();
    let r = b.fusionar_eventos(&eventos_a).unwrap();
    assert_eq!((r.nuevos, r.rechazados.len()), (2, 1));
    a.fusionar_eventos(&b.obtener_eventos().unwrap()).unwrap();
    assert_eq!(
        saldos_y_conteos(&a, &c1, &c2),
        saldos_y_conteos(&b, &c1, &c2)
    );
}

#[test]
fn conflicto_heredado_se_marca_como_resuelto_solo_despues_de_la_resolucion() {
    let dir = DirTemp::nuevo("heredado_marca_resuelto");
    let (mut a, mut b, _c1, c2, servidor_id) = escenario_conflicto_heredado(dir.path());

    // Antes de resolver: se informa como conflicto pendiente.
    let r = a.fusionar_eventos(&b.obtener_eventos().unwrap()).unwrap();
    assert_eq!(r.rechazados.len(), 1);
    assert!(!r.rechazados[0].resuelto);
    assert_eq!(r.rechazados[0].tipo, "GastoDeGrupoAplicado");

    // A resuelve. Al volver a ver el evento en conflicto de B, se informa como resuelto.
    a.resolver_cuenta_gasto_grupo(&servidor_id, &c2).unwrap();
    let r = a.fusionar_eventos(&b.obtener_eventos().unwrap()).unwrap();
    assert_eq!((r.nuevos, r.rechazados.len()), (0, 1));
    assert!(r.rechazados[0].resuelto);

    // B recibe la resolución y el evento en conflicto en el mismo lote: también resuelto.
    let r = b.fusionar_eventos(&a.obtener_eventos().unwrap()).unwrap();
    assert_eq!((r.nuevos, r.rechazados.len()), (1, 1));
    assert!(r.rechazados[0].resuelto);

    // Y sigue así en sincronizaciones posteriores.
    let r = b.fusionar_eventos(&a.obtener_eventos().unwrap()).unwrap();
    assert_eq!((r.nuevos, r.rechazados.len()), (0, 1));
    assert!(r.rechazados[0].resuelto);
}

#[test]
fn resolver_por_id_de_conflicto_equivale_a_resolver_por_gasto_del_servidor() {
    let dir = DirTemp::nuevo("resolver_por_id_conflicto");
    let (mut a, mut b, c1, c2, _servidor_id) = escenario_conflicto_heredado(dir.path());
    let id_conflicto = a
        .obtener_eventos()
        .unwrap()
        .into_iter()
        .find(|e| e.tipo == "GastoDeGrupoAplicado")
        .unwrap()
        .id;
    let evento_propio_antes = a
        .obtener_eventos()
        .unwrap()
        .into_iter()
        .find(|e| e.id == id_conflicto)
        .unwrap();

    a.resolver_conflicto_gasto_grupo(&id_conflicto, &c2)
        .unwrap();

    assert_eq!(intercambiar(&mut a, &mut b), [(1, 1), (0, 1)]);
    assert_eq!(
        saldos_y_conteos(&a, &c1, &c2),
        saldos_y_conteos(&b, &c1, &c2)
    );
    for repo in [&a, &b] {
        assert_eq!(
            ejecutar_obtener_detalle_cuenta(repo, &c2)
                .unwrap()
                .saldo_actual,
            "166.67"
        );
        assert_eq!(
            ejecutar_obtener_detalle_cuenta(repo, &c1)
                .unwrap()
                .saldo_actual,
            "200.00"
        );
    }
    // El evento en conflicto de A no se tocó.
    let evento_propio_despues = a
        .obtener_eventos()
        .unwrap()
        .into_iter()
        .find(|e| e.id == id_conflicto)
        .unwrap();
    assert_eq!(evento_propio_despues, evento_propio_antes);
}

#[test]
fn resolver_por_id_rechaza_eventos_que_no_son_gastos_de_grupo_sin_tocar_el_libro() {
    let dir = DirTemp::nuevo("resolver_id_invalido");
    let (mut a, _b, c1, _c2, _servidor_id) = escenario_conflicto_heredado(dir.path());
    let antes = huella_eventos(&a);
    let id_cuenta = a
        .obtener_eventos()
        .unwrap()
        .into_iter()
        .find(|e| e.tipo == "CuentaCreada")
        .unwrap()
        .id;

    assert!(a.resolver_conflicto_gasto_grupo(&id_cuenta, &c1).is_err());
    assert!(
        a.resolver_conflicto_gasto_grupo("evento-que-no-existe", &c1)
            .is_err()
    );
    assert_eq!(huella_eventos(&a), antes);
}
