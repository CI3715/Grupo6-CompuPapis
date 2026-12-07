//! Pruebas de integración para presupuestos con SQLite, respaldo, sincronización y diagnóstico.

use crate::GeneradorUuid;
use crate::diagnostico_libro::diagnosticar;
use crate::domain::{
    DatosPresupuestoDefinido, EventoLibro, Monto, Reloj, RepositorioEventos, TipoMovimiento,
    eventos_equivalentes, id_categoria_historica,
};
use crate::respaldo::{
    CifradorMemoria, ParametrosKdf, exportar_bytes, importar_bytes, importar_desde_archivo,
    serializar_eventos_ndjson,
};
use crate::sincronizacion_personal::{
    TransporteMemoria, ejecutar_sincronizacion_personal_con_cifrador,
};
use crate::sqlite_repo::RepositorioSqlite;
use chrono::{DateTime, Utc};
use cuentas_claras_aplicacion::categorias::crear_categoria_jerarquica;
use cuentas_claras_aplicacion::presupuestos::{
    cambiar_presupuesto, definir_presupuesto, listar_presupuestos_mes, quitar_presupuesto,
};
use rust_decimal::Decimal;
use std::path::PathBuf;

/// Reloj mutable en pruebas para simular operaciones en distintos meses.
struct RelojPrueba {
    actual: DateTime<Utc>,
}

impl RelojPrueba {
    /// Crea un reloj fijo desde una marca temporal RFC 3339.
    fn nuevo(rfc3339: &str) -> Self {
        Self {
            actual: DateTime::parse_from_rfc3339(rfc3339)
                .unwrap()
                .with_timezone(&Utc),
        }
    }

    /// Cambia la fecha actual del reloj para simular otro mes.
    fn fijar(&mut self, rfc3339: &str) {
        self.actual = DateTime::parse_from_rfc3339(rfc3339)
            .unwrap()
            .with_timezone(&Utc);
    }
}

impl Reloj for RelojPrueba {
    fn ahora(&self) -> DateTime<Utc> {
        self.actual
    }
}

/// Crea y devuelve una carpeta temporal única para una prueba.
fn crear_directorio_temporal(prefijo: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cc-presupuestos-{prefijo}-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Registra categorías y eventos de definir, cambiar y quitar presupuestos.
fn poblar_historial_presupuestos(repo: &mut RepositorioSqlite, reloj: &mut RelojPrueba) {
    let comida = crear_categoria_jerarquica(
        repo,
        "Alimentación hogar",
        "gasto",
        None,
        "disp-a",
        reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let transporte = crear_categoria_jerarquica(
        repo,
        "Transporte diario",
        "gasto",
        None,
        "disp-a",
        reloj,
        &GeneradorUuid,
    )
    .unwrap();

    reloj.fijar("2026-10-15T12:00:00Z");
    definir_presupuesto(
        repo,
        &comida.id,
        "200",
        "USD",
        Some(75),
        "disp-a",
        reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto(
        repo,
        &transporte.id,
        "100",
        "USD",
        None,
        "disp-a",
        reloj,
        &GeneradorUuid,
    )
    .unwrap();

    reloj.fijar("2026-11-15T12:00:00Z");
    cambiar_presupuesto(
        repo,
        &comida.id,
        "320",
        "USD",
        Some(85),
        "disp-a",
        reloj,
        &GeneradorUuid,
    )
    .unwrap();

    reloj.fijar("2026-12-15T12:00:00Z");
    quitar_presupuesto(repo, &comida.id, "disp-a", reloj, &GeneradorUuid).unwrap();
}

#[test]
fn sqlite_exportacion_e_importacion_clara_y_cifrada_son_idempotentes() {
    let dir = crear_directorio_temporal("respaldo");
    let mut origen = RepositorioSqlite::inicializar(dir.join("origen.sqlite")).unwrap();
    let mut destino_claro =
        RepositorioSqlite::inicializar(dir.join("destino_claro.sqlite")).unwrap();
    let mut destino_cifrado =
        RepositorioSqlite::inicializar(dir.join("destino_cifrado.sqlite")).unwrap();

    let mut reloj = RelojPrueba::nuevo("2026-10-10T12:00:00Z");
    poblar_historial_presupuestos(&mut origen, &mut reloj);

    let originales = origen.obtener_eventos().unwrap();
    let (bytes_claros, cantidad_clara, _) =
        exportar_bytes(&origen, false, None, None, ParametrosKdf::para_pruebas()).unwrap();
    assert_eq!(cantidad_clara, originales.len());

    let res_claro_1 = importar_bytes(&mut destino_claro, &bytes_claros, None).unwrap();
    let res_claro_2 = importar_bytes(&mut destino_claro, &bytes_claros, None).unwrap();
    assert_eq!(res_claro_1.nuevos, originales.len());
    assert!(res_claro_1.rechazados.is_empty());
    assert_eq!(res_claro_2.nuevos, 0);
    assert_eq!(res_claro_2.ya_existian, originales.len());

    let frase = "frase-secreta-segura";
    let (bytes_cifrados, cantidad_cifrada, _) = exportar_bytes(
        &origen,
        true,
        Some(frase),
        Some(frase),
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();
    assert_eq!(cantidad_cifrada, originales.len());

    let res_cif_1 = importar_bytes(&mut destino_cifrado, &bytes_cifrados, Some(frase)).unwrap();
    let res_cif_2 = importar_bytes(&mut destino_cifrado, &bytes_cifrados, Some(frase)).unwrap();
    assert_eq!(res_cif_1.nuevos, originales.len());
    assert!(res_cif_1.rechazados.is_empty());
    assert_eq!(res_cif_2.nuevos, 0);
    assert_eq!(res_cif_2.ya_existian, originales.len());

    let restaurados_claros = destino_claro.obtener_eventos().unwrap();
    assert_eq!(originales.len(), restaurados_claros.len());
    assert!(
        originales
            .iter()
            .zip(&restaurados_claros)
            .all(|(a, b)| eventos_equivalentes(a, b))
    );

    for mes in ["2026-10", "2026-11", "2026-12"] {
        let esperado = listar_presupuestos_mes(&origen, Some(mes), &reloj).unwrap();
        assert_eq!(
            listar_presupuestos_mes(&destino_claro, Some(mes), &reloj).unwrap(),
            esperado
        );
        assert_eq!(
            listar_presupuestos_mes(&destino_cifrado, Some(mes), &reloj).unwrap(),
            esperado
        );
    }

    drop(origen);
    drop(destino_claro);
    drop(destino_cifrado);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sincronizacion_personal_entre_dos_dispositivos_iguala_presupuestos_e_historial() {
    let dir = crear_directorio_temporal("sync");
    let mut disp_a = RepositorioSqlite::inicializar(dir.join("disp_a.sqlite")).unwrap();
    let mut disp_b = RepositorioSqlite::inicializar(dir.join("disp_b.sqlite")).unwrap();
    let mut transporte_a = TransporteMemoria::nuevo();
    let mut transporte_b = transporte_a.clone();
    let cifrador = CifradorMemoria::nuevo();
    let frase = "frase-de-sincronizacion";

    let mut reloj = RelojPrueba::nuevo("2026-10-15T12:00:00Z");
    let servicios = crear_categoria_jerarquica(
        &mut disp_a,
        "Servicios del hogar",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto(
        &mut disp_a,
        &servicios.id,
        "150",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_sincronizacion_personal_con_cifrador(
        &mut disp_a,
        &mut transporte_a,
        &cifrador,
        "destino",
        frase,
    )
    .unwrap();
    ejecutar_sincronizacion_personal_con_cifrador(
        &mut disp_b,
        &mut transporte_b,
        &cifrador,
        "destino",
        frase,
    )
    .unwrap();

    reloj.fijar("2026-11-15T12:00:00Z");
    cambiar_presupuesto(
        &mut disp_b,
        &servicios.id,
        "220",
        "USD",
        Some(90),
        "disp-b",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    reloj.fijar("2026-12-15T12:00:00Z");
    quitar_presupuesto(&mut disp_b, &servicios.id, "disp-b", &reloj, &GeneradorUuid).unwrap();

    ejecutar_sincronizacion_personal_con_cifrador(
        &mut disp_b,
        &mut transporte_b,
        &cifrador,
        "destino",
        frase,
    )
    .unwrap();
    ejecutar_sincronizacion_personal_con_cifrador(
        &mut disp_a,
        &mut transporte_a,
        &cifrador,
        "destino",
        frase,
    )
    .unwrap();

    for mes in ["2026-10", "2026-11", "2026-12"] {
        assert_eq!(
            listar_presupuestos_mes(&disp_a, Some(mes), &reloj).unwrap(),
            listar_presupuestos_mes(&disp_b, Some(mes), &reloj).unwrap()
        );
    }

    let repetida = ejecutar_sincronizacion_personal_con_cifrador(
        &mut disp_a,
        &mut transporte_a,
        &cifrador,
        "destino",
        frase,
    )
    .unwrap();
    assert_eq!((repetida.enviados, repetida.recibidos), (0, 0));

    drop(disp_a);
    drop(disp_b);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn diagnostico_libro_reporta_compatible_con_eventos_de_presupuesto() {
    let dir = crear_directorio_temporal("diagnostico");
    let mut repo = RepositorioSqlite::inicializar(dir.join("diag.sqlite")).unwrap();
    let mut reloj = RelojPrueba::nuevo("2026-10-10T12:00:00Z");

    poblar_historial_presupuestos(&mut repo, &mut reloj);

    let eventos = repo.obtener_eventos().unwrap();
    let informe = diagnosticar(&eventos);
    assert!(informe.compatible);
    assert_eq!(informe.total_eventos, eventos.len());
    assert!(informe.primer_evento_incompatible.is_none());

    drop(repo);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn importacion_con_presupuesto_invalido_es_rechazada_y_conserva_libro_local() {
    let dir = crear_directorio_temporal("invalido");
    let mut local = RepositorioSqlite::inicializar(dir.join("local.sqlite")).unwrap();
    let reloj = RelojPrueba::nuevo("2026-10-15T12:00:00Z");

    let gasto = crear_categoria_jerarquica(
        &mut local,
        "Salud preventiva",
        "gasto",
        None,
        "disp-local",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto(
        &mut local,
        &gasto.id,
        "100",
        "USD",
        None,
        "disp-local",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let antes = local.obtener_eventos().unwrap();
    let id_salario = id_categoria_historica("Salario", &TipoMovimiento::Ingreso);

    // Construye respaldos con un presupuesto sobre categoría de ingreso y otro con monto cero.
    let evento_ingreso = EventoLibro {
        id: uuid::Uuid::new_v4().to_string(),
        tipo: "PresupuestoDefinido".to_string(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: "disp-externo".to_string(),
        datos_json: serde_json::to_string(&DatosPresupuestoDefinido {
            categoria_id: id_salario,
            monto: Monto::nuevo(Decimal::new(10000, 2), "USD").unwrap(),
            umbral_aviso: 80,
            mes_vigencia: "2026-10".to_string(),
        })
        .unwrap(),
    };
    let evento_monto_cero = EventoLibro {
        id: uuid::Uuid::new_v4().to_string(),
        tipo: "PresupuestoDefinido".to_string(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: "disp-externo".to_string(),
        datos_json: serde_json::to_string(&DatosPresupuestoDefinido {
            categoria_id: gasto.id,
            monto: Monto::nuevo(Decimal::ZERO, "USD").unwrap(),
            umbral_aviso: 80,
            mes_vigencia: "2026-11".to_string(),
        })
        .unwrap(),
    };

    for (nombre, evento_invalido) in [
        ("ingreso.ndjson", evento_ingreso),
        ("monto_cero.ndjson", evento_monto_cero),
    ] {
        let ruta = dir.join(nombre);
        let ndjson = serializar_eventos_ndjson(&[evento_invalido], reloj.ahora()).unwrap();
        std::fs::write(&ruta, ndjson).unwrap();

        assert!(importar_desde_archivo(&mut local, &ruta, None).is_err());
        assert_eq!(local.obtener_eventos().unwrap(), antes);
    }

    drop(local);
    std::fs::remove_dir_all(&dir).unwrap();
}
