use crate::domain::{
    DatosGastoDeGrupoAplicado, EntradaHistorial, GeneradorId, RegistrarMovimiento, Reloj,
    RepositorioEventos, ejecutar_crear_cuenta, ejecutar_registrar_movimiento,
};
use crate::sqlite_repo::{EventoCambioRecibido, RepositorioSqlite};
use chrono::{DateTime, Utc};
use cuentas_claras_aplicacion::categorias::{
    archivar_categoria_jerarquica, crear_categoria_jerarquica, listar_categorias_jerarquicas,
};
use cuentas_claras_aplicacion::sugerencias::{
    categoria_efectiva_grupo, elegir_categoria_grupo, obtener_categoria_grupo,
    sugerir_categoria_con_catalogo, sugerir_categoria_para_gasto,
};
use rusqlite::{Connection, params};
use std::cell::Cell;
use std::path::PathBuf;
use std::time::Instant;

struct PuertosPrueba {
    seq: Cell<usize>,
}

impl PuertosPrueba {
    fn nuevo() -> Self {
        Self { seq: Cell::new(0) }
    }
}

impl Reloj for PuertosPrueba {
    fn ahora(&self) -> DateTime<Utc> {
        let s = self.seq.get() as i64;
        DateTime::parse_from_rfc3339("2026-11-01T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
            + chrono::Duration::seconds(s)
    }
}

impl GeneradorId for PuertosPrueba {
    fn nuevo_id(&self) -> String {
        let n = self.seq.get();
        self.seq.set(n + 1);
        format!("test-id-{n}")
    }
}

fn bd_temporal(prefijo: &str) -> (RepositorioSqlite, PathBuf) {
    let ruta = std::env::temp_dir().join(format!("{prefijo}_{}.sqlite", uuid::Uuid::new_v4()));
    (RepositorioSqlite::inicializar(ruta.clone()).unwrap(), ruta)
}

fn registrar_gasto(repo: &mut RepositorioSqlite, cuenta_id: &str, categoria: &str, nota: &str) {
    ejecutar_registrar_movimiento(
        repo,
        RegistrarMovimiento {
            cuenta_id,
            tipo_str: "gasto",
            monto_str: "10.00",
            fecha_str: "2026-11-10",
            categoria_str: categoria,
            nota_opt: Some(nota.to_string()),
            dispositivo_id: "pc",
        },
    )
    .unwrap();
}

#[test]
fn sugerencias_flujo_completo_sqlite_ejemplos_correcciones_empates_y_archivadas() {
    let (mut repo, ruta) = bd_temporal("sug_flujo");
    let puertos = PuertosPrueba::nuevo();
    let cuenta =
        ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "500.00", "pc").unwrap();
    let cta_id = cuenta.id().to_string();

    let cats = listar_categorias_jerarquicas(&repo).unwrap();
    let alim_id = cats
        .iter()
        .find(|c| c.nombre == "Alimentación")
        .unwrap()
        .id
        .clone();
    let trans_id = cats
        .iter()
        .find(|c| c.nombre == "Transporte")
        .unwrap()
        .id
        .clone();

    let mercado = crear_categoria_jerarquica(
        &mut repo,
        "Mercado",
        "gasto",
        Some(&alim_id),
        "pc",
        &puertos,
        &puertos,
    )
    .unwrap();
    let restaurantes = crear_categoria_jerarquica(
        &mut repo,
        "Restaurantes",
        "gasto",
        Some(&alim_id),
        "pc",
        &puertos,
        &puertos,
    )
    .unwrap();
    let delivery = crear_categoria_jerarquica(
        &mut repo,
        "Delivery",
        "gasto",
        Some(&alim_id),
        "pc",
        &puertos,
        &puertos,
    )
    .unwrap();
    let gasolina = crear_categoria_jerarquica(
        &mut repo,
        "Gasolina",
        "gasto",
        Some(&trans_id),
        "pc",
        &puertos,
        &puertos,
    )
    .unwrap();

    registrar_gasto(&mut repo, &cta_id, &mercado.id, "Mercado del sábado");
    registrar_gasto(
        &mut repo,
        &cta_id,
        &gasolina.id,
        "Gasolina bomba Las Mercedes",
    );
    registrar_gasto(&mut repo, &cta_id, &restaurantes.id, "Pizza con amigos");

    let eventos_antes = repo.obtener_eventos().unwrap().len();

    // Tabla de casos del enunciado (Sección 2.4)
    let s1 = sugerir_categoria_para_gasto(&repo, "MERCADO DEL SÁBADO")
        .unwrap()
        .unwrap();
    assert_eq!(s1.etiqueta, "Alimentación › Mercado");
    assert_eq!(s1.origen, "historial_exacto");

    let s2 = sugerir_categoria_para_gasto(&repo, "mercado")
        .unwrap()
        .unwrap();
    assert_eq!(s2.etiqueta, "Alimentación › Mercado");
    assert_eq!(s2.origen, "historial_palabras");

    let s3 = sugerir_categoria_para_gasto(&repo, "gasolina")
        .unwrap()
        .unwrap();
    assert_eq!(s3.etiqueta, "Transporte › Gasolina");
    assert_eq!(s3.origen, "historial_palabras");

    let s4 = sugerir_categoria_para_gasto(&repo, "farmacia")
        .unwrap()
        .unwrap();
    assert_eq!(s4.etiqueta, "Salud");
    assert_eq!(s4.origen, "diccionario");

    assert!(
        sugerir_categoria_para_gasto(&repo, "regalo para ana")
            .unwrap()
            .is_none()
    );

    // Consultar sugerencias nunca escribe eventos en el libro
    assert_eq!(repo.obtener_eventos().unwrap().len(), eventos_antes);

    // Corrección del usuario gana sobre el diccionario de fábrica
    registrar_gasto(&mut repo, &cta_id, &mercado.id, "Farmacia central");
    let corregida = sugerir_categoria_para_gasto(&repo, "farmacia")
        .unwrap()
        .unwrap();
    assert_eq!(corregida.etiqueta, "Alimentación › Mercado");
    assert_eq!(corregida.origen, "historial_palabras");

    // Empate determinista a favor de la categoría usada más recientemente
    registrar_gasto(&mut repo, &cta_id, &restaurantes.id, "Café expreso");
    registrar_gasto(&mut repo, &cta_id, &mercado.id, "Café expreso");
    let empate = sugerir_categoria_para_gasto(&repo, "cafe expreso")
        .unwrap()
        .unwrap();
    assert_eq!(empate.categoria_id, mercado.id);

    // Categoría archivada nunca se sugiere
    registrar_gasto(&mut repo, &cta_id, &delivery.id, "Pedido nocturno");
    archivar_categoria_jerarquica(&mut repo, &delivery.id, "pc", &puertos, &puertos).unwrap();
    assert!(
        sugerir_categoria_para_gasto(&repo, "Pedido nocturno")
            .unwrap()
            .is_none()
    );

    let _ = std::fs::remove_file(ruta);
}

#[test]
fn sugerencias_actualizadas_tras_importar_y_sincronizar() {
    let (mut origen, ruta_origen) = bd_temporal("sug_origen");
    let (mut destino, ruta_destino) = bd_temporal("sug_destino");
    let cuenta =
        ejecutar_crear_cuenta(&mut origen, "Efectivo", "efectivo", "USD", "500.00", "pc").unwrap();

    assert!(
        sugerir_categoria_para_gasto(&destino, "Repuesto especial")
            .unwrap()
            .is_none()
    );

    registrar_gasto(&mut origen, cuenta.id(), "Transporte", "Repuesto especial");
    destino
        .fusionar_eventos(&origen.obtener_eventos().unwrap())
        .unwrap();
    assert_eq!(
        sugerir_categoria_para_gasto(&destino, "Repuesto especial")
            .unwrap()
            .unwrap()
            .etiqueta,
        "Transporte",
    );

    registrar_gasto(&mut origen, cuenta.id(), "Salud", "Repuesto especial");
    destino
        .fusionar_eventos_sync(&origen.obtener_eventos().unwrap())
        .unwrap();
    assert_eq!(
        sugerir_categoria_para_gasto(&destino, "Repuesto especial")
            .unwrap()
            .unwrap()
            .etiqueta,
        "Salud",
    );

    drop(destino);
    let _ = std::fs::remove_file(ruta_destino);
    let _ = std::fs::remove_file(ruta_origen);
}

#[test]
fn categoria_de_grupo_en_sqlite_aplica_solo_a_partes_futuras_y_aisla_usuarios() {
    let (mut repo, ruta) = bd_temporal("cat_grupo_e9");
    let cuenta =
        ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "200.00", "pc").unwrap();
    let cta_id = cuenta.id().to_string();

    let mut ana = repo
        .para_usuario(&uuid::Uuid::new_v4().to_string())
        .unwrap();
    let mut beto = repo
        .para_usuario(&uuid::Uuid::new_v4().to_string())
        .unwrap();

    ana.elegir_cuenta_grupo("g1", &cta_id).unwrap();
    beto.elegir_cuenta_grupo("g1", &cta_id).unwrap();

    // Por defecto usa «Otros gastos»
    assert_eq!(obtener_categoria_grupo(&ana, "g1").unwrap(), None);
    assert_eq!(
        categoria_efectiva_grupo(&ana, "g1").unwrap(),
        "Otros gastos"
    );

    let parte = |id: &str, concepto: &str, cursor: i64| EventoCambioRecibido {
        id: id.into(),
        cursor,
        tipo: "gasto_grupo".into(),
        grupo_id: "g1".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: format!("gg-{id}"),
        concepto: concepto.into(),
        fecha: "2026-11-15".into(),
        moneda: "USD".into(),
        monto_parte: "10.00".into(),
        incluye_centimos_redondeo: false,
    };

    // Parte 1 sin elegir categoría -> «Otros gastos»
    assert_eq!(
        ana.aplicar_lote_cambios(1, vec![parte("p1", "Regalo para Ana", 1)])
            .unwrap(),
        1
    );

    // Las partes grupales no alimentan sugerencias
    assert!(
        sugerir_categoria_para_gasto(&ana, "regalo para ana")
            .unwrap()
            .is_none()
    );

    // Ana cambia a Transporte: solo aplica a partes futuras; Beto sigue con «Otros gastos»
    elegir_categoria_grupo(&ana, "g1", Some("Transporte")).unwrap();
    assert_eq!(obtener_categoria_grupo(&beto, "g1").unwrap(), None);

    assert_eq!(
        ana.aplicar_lote_cambios(2, vec![parte("p2", "Peaje", 2)])
            .unwrap(),
        1
    );
    assert_eq!(
        beto.aplicar_lote_cambios(1, vec![parte("pb1", "Hotel", 1)])
            .unwrap(),
        1
    );

    // Restablecer a None vuelve a «Otros gastos»
    assert_eq!(elegir_categoria_grupo(&ana, "g1", None).unwrap(), None);
    assert_eq!(
        categoria_efectiva_grupo(&ana, "g1").unwrap(),
        "Otros gastos"
    );

    let aplicadas: Vec<(String, Option<String>)> = repo
        .obtener_eventos()
        .unwrap()
        .into_iter()
        .filter(|e| e.tipo == "GastoDeGrupoAplicado")
        .map(|e| {
            let d: DatosGastoDeGrupoAplicado = serde_json::from_str(&e.datos_json).unwrap();
            (d.evento_servidor_id, d.categoria)
        })
        .collect();

    assert_eq!(
        aplicadas,
        vec![
            ("p1".to_string(), Some("Otros gastos".to_string())),
            ("p2".to_string(), Some("Transporte".to_string())),
            ("pb1".to_string(), Some("Otros gastos".to_string())),
        ]
    );

    let _ = std::fs::remove_file(ruta);
}

#[test]
fn rendimiento_motor_sugerencias_con_50000_movimientos_menor_a_200_ms() {
    let (repo, ruta) = bd_temporal("perf_motor");
    let categorias = listar_categorias_jerarquicas(&repo).unwrap();
    let base = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    const TEXTOS: [&str; 8] = [
        "Mercado del sábado",
        "Gasolina bomba Las Mercedes",
        "Pizza con amigos",
        "Delivery de sushi",
        "Taxi al aeropuerto",
        "Farmacia central",
        "Pago de internet",
        "Cine del domingo",
    ];
    const CATS: [&str; 4] = ["Alimentación", "Transporte", "Salud", "Entretenimiento"];

    let mut historial = Vec::with_capacity(50_000);
    for i in 0..50_000usize {
        historial.push(EntradaHistorial {
            evento_id: format!("ev-{i:05}"),
            movimiento_id: format!("m-{i:05}"),
            texto: format!("{} {}", TEXTOS[i % 8], i % 97),
            categoria: CATS[i % 4].to_string(),
            categoria_id: None,
            fecha: Some("2026-11-01".to_string()),
            momento_registro: base + chrono::Duration::seconds(i as i64),
            dispositivo_origen: "perf".to_string(),
        });
    }

    let inicio = Instant::now();
    let sugerencia = sugerir_categoria_con_catalogo("gasolina", &historial, &categorias);
    let duracion = inicio.elapsed();

    assert!(sugerencia.is_some());
    let limite_ms = if cfg!(debug_assertions) { 2_000 } else { 200 };
    assert!(
        duracion.as_millis() < limite_ms,
        "La sugerencia con 50.000 movimientos tardó {duracion:?} (límite: {limite_ms} ms)"
    );

    let _ = std::fs::remove_file(ruta);
}

/// Prueba de rendimiento completa contra SQLite real en modo release:
/// cargo test --release --manifest-path app/src-tauri/Cargo.toml rendimiento_completo_sqlite -- --ignored --nocapture
#[test]
#[ignore]
fn rendimiento_completo_sqlite_con_50000_movimientos() {
    let (repo, ruta) = bd_temporal("perf_sqlite");
    let base = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    const TEXTOS: [&str; 8] = [
        "Mercado del sábado",
        "Gasolina",
        "Pizza con amigos",
        "Delivery de sushi",
        "Taxi al aeropuerto",
        "Farmacia",
        "Suscripción de música",
        "Café con leche",
    ];
    const CATS: [&str; 4] = ["Alimentación", "Transporte", "Salud", "Entretenimiento"];

    let mut conn = Connection::open(&ruta).unwrap();
    let tx = conn.transaction().unwrap();
    {
        let mut stmt = tx
            .prepare(
                "INSERT INTO eventos_libro (id, tipo, momento_registro, dispositivo_origen, datos_json)
                 VALUES (?1, 'MovimientoRegistrado', ?2, 'perf', ?3)",
            )
            .unwrap();
        for i in 0..50_000usize {
            let momento = (base + chrono::Duration::seconds(i as i64)).to_rfc3339();
            let datos = serde_json::json!({
                "movimiento_id": format!("m{i}"),
                "cuenta_id": "c",
                "tipo": "gasto",
                "monto": {"cantidad": "1.00", "moneda": "USD"},
                "fecha": "2026-01-01",
                "categoria": CATS[i % 4],
                "nota": format!("{} {}", TEXTOS[i % 8], i % 97)
            });
            stmt.execute(params![format!("ev{i:05}"), momento, datos.to_string()])
                .unwrap();
        }
    }
    tx.commit().unwrap();
    drop(conn);

    let mut maximo = std::time::Duration::ZERO;
    for (texto, origen) in [
        ("gasolina 5", Some("historial_exacto")),
        ("gasolina", Some("historial_palabras")),
        ("regalo para ana", None),
    ] {
        let inicio = Instant::now();
        let sugerencia = sugerir_categoria_para_gasto(&repo, texto).unwrap();
        let duracion = inicio.elapsed();
        assert_eq!(
            sugerencia.as_ref().map(|s| s.origen.as_str()),
            origen,
            "Consulta: {texto}"
        );
        if let Some(sugerencia) = sugerencia {
            assert_eq!(sugerencia.etiqueta, "Transporte");
        }
        println!("Caso de uso completo con SQLite y 50.000 movimientos ({texto}): {duracion:?}");
        maximo = maximo.max(duracion);
    }
    let _ = std::fs::remove_file(ruta);
    assert!(
        maximo.as_millis() < 200,
        "La sugerencia completa tardó hasta {maximo:?} (límite: 200 ms)"
    );
}
