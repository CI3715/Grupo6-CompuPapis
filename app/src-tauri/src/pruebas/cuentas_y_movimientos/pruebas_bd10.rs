use crate::GeneradorUuid;
use crate::domain::*;
use crate::sqlite_repo::{EventoCambioRecibido, RepositorioSqlite};
use chrono::{DateTime, Local, NaiveDate, Utc};
use cuentas_claras_aplicacion::categorias::crear_categoria_jerarquica;
use cuentas_claras_aplicacion::consultas_informes::{
    consultar_datos_informes_locales, consultar_evolucion_mensual,
    consultar_evolucion_mensual_filtrada, consultar_gastos_por_categoria,
    consultar_gastos_por_categoria_filtrados, consultar_saldos_mensuales,
    consultar_saldos_mensuales_filtrados,
};
use cuentas_claras_aplicacion::tasas_monedas::{ejecutar_eliminar_tasa, ejecutar_registrar_tasa};
use cuentas_claras_aplicacion::transferencias::registrar_transferencia_local;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::cell::Cell;
use std::path::PathBuf;

#[path = "pruebas_csv.rs"]
mod pruebas_csv;

#[path = "pruebas_comparacion.rs"]
mod pruebas_comparacion;

#[path = "pruebas_migraciones.rs"]
mod pruebas_migraciones;

#[path = "pruebas_integridad.rs"]
mod pruebas_integridad;

#[path = "pruebas_concurrencia.rs"]
mod pruebas_concurrencia;

struct LibroPrueba(PathBuf);

impl LibroPrueba {
    fn nuevo() -> Self {
        let ruta = std::env::temp_dir().join(format!("bd10-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&ruta).unwrap();
        Self(ruta)
    }

    fn abrir(&self) -> RepositorioSqlite {
        RepositorioSqlite::inicializar(self.0.join("libro.sqlite")).unwrap()
    }
}

impl Drop for LibroPrueba {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct RelojPrueba(&'static str);

impl Reloj for RelojPrueba {
    fn ahora(&self) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(self.0)
            .unwrap()
            .with_timezone(&Utc)
    }
}

const INICIO: RelojPrueba = RelojPrueba("2026-10-01T12:00:00Z");
const RELOJ: RelojPrueba = RelojPrueba("2026-12-01T12:00:00Z");

fn cuenta(repo: &mut RepositorioSqlite, nombre: &str, moneda: &str) -> String {
    ejecutar_crear_cuenta_con_puertos(
        repo,
        nombre,
        "banco",
        moneda,
        "100.00",
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id()
    .to_string()
}

fn movimiento(
    repo: &mut RepositorioSqlite,
    cuenta_id: &str,
    tipo: &str,
    monto: &str,
    fecha: &str,
    categoria: &str,
    nota: &str,
) -> String {
    let detalle = ejecutar_registrar_movimiento_con_puertos(
        repo,
        RegistrarMovimiento {
            cuenta_id,
            tipo_str: tipo,
            monto_str: monto,
            fecha_str: fecha,
            categoria_str: categoria,
            nota_opt: Some(nota.to_string()),
            dispositivo_id: "prueba",
        },
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    detalle
        .movimientos
        .iter()
        .find(|m| m.nota.as_deref() == Some(nota))
        .unwrap()
        .id
        .clone()
}

fn evento(tipo: &str, datos: Value) -> EventoLibro {
    EventoLibro {
        id: uuid::Uuid::new_v4().to_string(),
        tipo: tipo.to_string(),
        momento_registro: RELOJ.ahora(),
        dispositivo_origen: "prueba".to_string(),
        datos_json: datos.to_string(),
    }
}

struct RepoMemoria {
    eventos: Result<Vec<EventoLibro>, String>,
    lecturas: Cell<usize>,
}

impl RepositorioEventos for RepoMemoria {
    fn guardar_evento(&mut self, _: &EventoLibro) -> Result<(), String> {
        Err("El repo de prueba es de solo lectura".into())
    }

    fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
        self.lecturas.set(self.lecturas.get() + 1);
        self.eventos.clone()
    }
}

#[test]
fn consulta_informes_libro_vacio() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();
    let datos = consultar_datos_informes_locales(&repo).unwrap();

    assert!(datos.cuentas.is_empty());
    assert!(datos.datos_gastos.gastos.is_empty());
    assert!(datos.datos_gastos.ajustes.is_empty());
    assert!(datos.historial_presupuestos.is_empty());
    assert_eq!(datos.datos_gastos.moneda_base, "USD");
    assert!(repo.obtener_eventos().unwrap().is_empty());
}

#[test]
fn consulta_informes_desde_sqlite() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Banco", "USD");
    let euros = cuenta(&mut repo, "Euros", "EUR");
    let vacia = cuenta(&mut repo, "Ahorros", "USD");
    let padre = crear_categoria_jerarquica(
        &mut repo,
        "Viajes",
        "gasto",
        None,
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap()
    .id;
    let hija = crear_categoria_jerarquica(
        &mut repo,
        "Hotel",
        "gasto",
        Some(&padre),
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    let gasto = movimiento(
        &mut repo,
        &banco,
        "gasto",
        "20.50",
        "2026-11-15",
        &hija,
        "Hotel",
    );
    let ingreso = movimiento(
        &mut repo,
        &euros,
        "ingreso",
        "50.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );

    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &banco,
        &gasto,
        "12.50",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();
    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &euros,
        &ingreso,
        "45.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    repo.guardar_evento_local(&evento(
        "PresupuestoDefinido",
        json!({
            "categoria_id": padre, "monto": {"cantidad": "100.00", "moneda": "USD"},
            "mes_vigencia": "2026-10", "umbral_aviso": 80
        }),
    ))
    .unwrap();
    repo.guardar_evento_local(&evento(
        "PresupuestoCambiado",
        json!({
            "categoria_id": padre, "monto": {"cantidad": "150.00", "moneda": "USD"},
            "mes_vigencia": "2026-11", "umbral_aviso": 85
        }),
    ))
    .unwrap();

    repo.guardar_moneda_grupo("grupo-1", "USD").unwrap();
    repo.elegir_cuenta_grupo_verificada("grupo-1", &banco)
        .unwrap();
    let parte = EventoCambioRecibido {
        id: "parte-1".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "grupo-1".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: "gasto-grupo-1".into(),
        concepto: "Cena".into(),
        fecha: "2026-11-20".into(),
        moneda: "USD".into(),
        monto_parte: "7.25".into(),
        incluye_centimos_redondeo: false,
    };
    assert_eq!(
        repo.aplicar_lote_cambios(1, vec![parte.clone()]).unwrap(),
        1
    );
    assert_eq!(repo.aplicar_lote_cambios(1, vec![parte]).unwrap(), 0);
    let antes = repo.obtener_eventos().unwrap();
    drop(repo);

    let repo = dir.abrir();
    let datos = consultar_datos_informes_locales(&repo).unwrap();
    assert_eq!(datos.cuentas.len(), 3);
    let banco = datos.cuentas.iter().find(|c| c.id == banco).unwrap();
    let euros = datos.cuentas.iter().find(|c| c.id == euros).unwrap();
    let vacia = datos.cuentas.iter().find(|c| c.id == vacia).unwrap();
    assert!(vacia.movimientos.is_empty());
    assert_eq!(banco.saldo_inicial, Decimal::from(100));
    assert_eq!(
        banco.fecha_creacion,
        INICIO.ahora().with_timezone(&Local).date_naive()
    );
    assert_eq!(banco.movimientos.len(), 3);
    assert_eq!(euros.moneda, "EUR");
    assert_eq!(euros.movimientos.len(), 2);
    assert!(datos.datos_gastos.tasas.is_empty());

    let original = banco.movimientos.iter().find(|m| m.id == gasto).unwrap();
    assert_eq!(original.monto, Decimal::new(-2050, 2));
    assert_eq!(original.monto_vigente, Decimal::new(1250, 2));
    assert_eq!(original.categoria_id.as_deref(), Some(hija.as_str()));
    let ajuste = banco.movimientos.iter().find(|m| m.es_ajuste).unwrap();
    assert_eq!(ajuste.tipo_original, Some(TipoMovimiento::Gasto));
    assert_eq!(ajuste.referencia_id.as_deref(), Some(gasto.as_str()));
    assert_eq!(ajuste.fecha_original.to_string(), "2026-11-15");
    assert_eq!(ajuste.monto, Decimal::from(8));
    let pago = euros.movimientos.iter().find(|m| m.id == ingreso).unwrap();
    assert_eq!(pago.monto, Decimal::from(50));
    assert_eq!(pago.monto_vigente, Decimal::from(45));
    // Vemos tambien la correccion del ingreso
    let ajuste_ingreso = euros.movimientos.iter().find(|m| m.es_ajuste).unwrap();
    assert_eq!(ajuste_ingreso.tipo_original, Some(TipoMovimiento::Ingreso));
    assert_eq!(
        ajuste_ingreso.referencia_id.as_deref(),
        Some(ingreso.as_str())
    );
    assert_eq!(ajuste_ingreso.monto, Decimal::from(-5));
    assert_eq!(datos.datos_gastos.gastos.len(), 2);
    assert_eq!(datos.datos_gastos.ajustes.len(), 1);
    let grupo = datos
        .datos_gastos
        .gastos
        .iter()
        .find(|g| g.es_gasto_de_grupo)
        .unwrap();
    assert_eq!(grupo.monto_vigente, Decimal::new(725, 2));
    let cat = datos
        .datos_gastos
        .categorias
        .iter()
        .find(|c| c.id == hija)
        .unwrap();
    assert_eq!(cat.padre_id.as_deref(), Some(padre.as_str()));
    // Vemos que se conserve el historial de los presupuestos
    assert_eq!(datos.historial_presupuestos.len(), 2);
    assert_eq!(datos.historial_presupuestos[0].mes_vigencia, "2026-10");
    assert_eq!(
        datos.historial_presupuestos[1]
            .monto
            .as_ref()
            .unwrap()
            .cantidad(),
        Decimal::from(150)
    );
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    // Cambiamos el orden de los eventos para ver so obtenemos los mismos datos
    let mut eventos = antes.clone();
    eventos.reverse();
    let memoria = RepoMemoria {
        eventos: Ok(eventos),
        lecturas: Cell::new(0),
    };
    let otros = consultar_datos_informes_locales(&memoria).unwrap();
    // Comprobamos el orden de los eventos para ver si obtenemos los datos
    assert_eq!(memoria.lecturas.get(), 1);
    assert_eq!(otros.cuentas, datos.cuentas);
    assert_eq!(otros.datos_gastos.gastos, datos.datos_gastos.gastos);
    assert_eq!(otros.datos_gastos.categorias, datos.datos_gastos.categorias);
    assert_eq!(
        otros.historial_presupuestos.len(),
        datos.historial_presupuestos.len()
    );
}

#[test]
fn consulta_informes_conserva_valoraciones() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let cta = cuenta(&mut repo, "Dolares", "USD");
    let tasa = ejecutar_registrar_tasa(
        &mut repo,
        "USD",
        "VES",
        "887.00",
        "2026-11-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();
    let gasto = movimiento(
        &mut repo,
        &cta,
        "gasto",
        "30.00",
        "2026-11-10",
        "Alimentación",
        "Pizza",
    );
    ejecutar_eliminar_tasa(&mut repo, &tasa.id, "prueba", &RELOJ, &GeneradorUuid).unwrap();
    let nueva = ejecutar_registrar_tasa(
        &mut repo,
        "USD",
        "VES",
        "900.00",
        "2026-11-09",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();
    let antes = repo.obtener_eventos().unwrap();
    let datos = consultar_datos_informes_locales(&repo).unwrap();
    let gastos = &datos.datos_gastos;
    assert!(gastos.tasas.iter().any(|t| t.id == nueva.id));
    assert!(!gastos.tasas.iter().any(|t| t.id == tasa.id));
    let original = gastos
        .gastos
        .iter()
        .find(|g| g.movimiento_id == gasto)
        .unwrap();
    let valor = tasa_para_gasto(original, "VES", gastos)
        .unwrap()
        .tasa
        .unwrap();
    assert_eq!(valor.id, tasa.id);
    assert_eq!(valor.valor, Decimal::from(887));
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn consulta_informes_error_de_lectura() {
    let repo = RepoMemoria {
        eventos: Err("Error de lectura".into()),
        lecturas: Cell::new(0),
    };
    let error = consultar_datos_informes_locales(&repo).unwrap_err();
    assert_eq!(error.campo, "almacenamiento");
    assert_eq!(repo.lecturas.get(), 1);
}

#[test]
fn consulta_informes_libro_inconsistente() {
    let repo = RepoMemoria {
        eventos: Ok(vec![evento("CuentaCreada", json!({}))]),
        lecturas: Cell::new(0),
    };
    assert!(consultar_datos_informes_locales(&repo).is_err());
}

fn dia_cierre(fecha: &str) -> NaiveDate {
    NaiveDate::parse_from_str(fecha, "%Y-%m-%d").unwrap()
}

fn saldo_cierre(cierre: &CierreSaldosMensual, id: &str) -> Option<Decimal> {
    cierre
        .cuentas
        .iter()
        .find(|c| c.cuenta_id == id)
        .map(|c| c.saldo)
}

#[test]
fn saldos_mensuales_desde_sqlite() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Banco mensual", "USD");
    let vacia = cuenta(&mut repo, "Ahorros mensual", "USD");
    let noviembre = RelojPrueba("2026-11-10T12:00:00Z");
    let euros = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Euros mensual",
        "banco",
        "EUR",
        "15.00",
        "prueba",
        &noviembre,
        &GeneradorUuid,
    )
    .unwrap()
    .id()
    .to_string();

    // Registramos los movimientos en un orden diferente al de sus fechas
    let gasto = movimiento(
        &mut repo,
        &banco,
        "gasto",
        "30.00",
        "2026-11-30",
        "Alimentación",
        "Gasto noviembre",
    );
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "25.00",
        "2026-10-15",
        "Salario",
        "Pago anterior",
    );
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "10.00",
        "2026-10-31",
        "Salario",
        "Pago al cierre",
    );

    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &banco,
        &gasto,
        "20.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let antes = repo.obtener_eventos().unwrap();
    drop(repo);
    let repo = dir.abrir();
    let desde = dia_cierre("2026-10-20");
    let hasta = dia_cierre("2027-01-31");
    let datos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();
    let cierres = &datos.cierres;

    assert_eq!(cierres.len(), 4);
    assert_eq!(cierres[0].fecha, dia_cierre("2026-10-31"));
    assert_eq!(cierres[1].fecha, dia_cierre("2026-11-30"));
    assert_eq!(cierres[2].fecha, dia_cierre("2026-12-31"));
    assert_eq!(cierres[3].fecha, hasta);
    assert_eq!(saldo_cierre(&cierres[0], &banco), Some(Decimal::from(135)));
    assert_eq!(saldo_cierre(&cierres[1], &banco), Some(Decimal::from(105)));
    assert_eq!(saldo_cierre(&cierres[2], &banco), Some(Decimal::from(115)));
    assert_eq!(saldo_cierre(&cierres[3], &banco), Some(Decimal::from(115)));
    assert_eq!(saldo_cierre(&cierres[0], &euros), None);

    for cierre in &cierres[1..] {
        assert_eq!(saldo_cierre(cierre, &euros), Some(Decimal::from(15)));
    }

    // Comparamos cada cierre con la consulta de patrimonio anterior
    for cierre in cierres {
        let fecha = cierre.fecha.to_string();
        let anterior = ejecutar_consultar_patrimonio(&repo, Some(&fecha), hasta).unwrap();
        assert_eq!(anterior.filas.len(), cierre.cuentas.len());
        assert_eq!(saldo_cierre(cierre, &vacia), Some(Decimal::from(100)));

        for cta in &cierre.cuentas {
            let fila = anterior
                .filas
                .iter()
                .find(|f| f.cuenta_id == cta.cuenta_id)
                .unwrap();
            assert_eq!(fila.moneda, cta.moneda);
            assert_eq!(Decimal::from_str_exact(&fila.saldo).unwrap(), cta.saldo);
        }
    }

    assert_eq!(repo.obtener_eventos().unwrap(), antes);
    let memoria = RepoMemoria {
        eventos: Ok(antes),
        lecturas: Cell::new(0),
    };
    let otros = consultar_saldos_mensuales(&memoria, desde, hasta, hasta).unwrap();
    assert_eq!(memoria.lecturas.get(), 1);
    assert_eq!(otros, datos);
}

#[test]
fn saldos_mensuales_cero_y_negativos() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Cuenta de prueba", "USD");
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "100.00",
        "2026-10-31",
        "Alimentación",
        "Saldo cero",
    );
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "20.25",
        "2026-11-01",
        "Alimentación",
        "Saldo negativo",
    );
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "20.25",
        "2026-12-01",
        "Salario",
        "Recuperar saldo",
    );

    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-12-31");
    let datos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();
    // Revisamos que el saldo pueda quedar en 0 o ser negativo
    assert_eq!(datos.cierres.len(), 3);
    assert_eq!(saldo_cierre(&datos.cierres[0], &banco), Some(Decimal::ZERO));
    assert_eq!(
        saldo_cierre(&datos.cierres[1], &banco),
        Some(Decimal::new(-2025, 2))
    );
    assert_eq!(saldo_cierre(&datos.cierres[2], &banco), Some(Decimal::ZERO));
}

#[test]
fn saldos_mensuales_con_gasto_grupal() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Cuenta del grupo", "USD");
    repo.guardar_moneda_grupo("grupo-mensual", "USD").unwrap();
    repo.elegir_cuenta_grupo_verificada("grupo-mensual", &banco)
        .unwrap();

    let parte = EventoCambioRecibido {
        id: "parte-mensual".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "grupo-mensual".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: "gasto-mensual".into(),
        concepto: "Comida".into(),
        fecha: "2026-11-20".into(),
        moneda: "USD".into(),
        monto_parte: "7.25".into(),
        incluye_centimos_redondeo: false,
    };
    // Revisamos que el gasto no se aplique 2 veces
    assert_eq!(
        repo.aplicar_lote_cambios(1, vec![parte.clone()]).unwrap(),
        1
    );
    assert_eq!(repo.aplicar_lote_cambios(1, vec![parte]).unwrap(), 0);

    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-12-31");
    let datos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();

    assert_eq!(
        saldo_cierre(&datos.cierres[0], &banco),
        Some(Decimal::from(100))
    );
    assert_eq!(
        saldo_cierre(&datos.cierres[1], &banco),
        Some(Decimal::new(9275, 2))
    );
    assert_eq!(
        saldo_cierre(&datos.cierres[2], &banco),
        Some(Decimal::new(9275, 2))
    );
}

#[test]
fn saldos_mensuales_conservan_monedas_y_tasas() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let euros = cuenta(&mut repo, "Euros", "EUR");
    let tasa = ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.15",
        "2026-10-30",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();
    let nueva = ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.20",
        "2026-11-30",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-11-30");
    let datos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();

    assert_eq!(datos.moneda_base, "USD");
    assert!(datos.monedas.iter().any(|m| m.codigo == "EUR"));
    assert!(datos.tasas.contains(&tasa));
    assert!(datos.tasas.contains(&nueva));

    for cierre in &datos.cierres {
        let cta = cierre
            .cuentas
            .iter()
            .find(|c| c.cuenta_id == euros)
            .unwrap();
        assert_eq!(cta.moneda, "EUR");
        assert_eq!(cta.saldo, Decimal::from(100));
    }
}

#[test]
fn saldos_mensuales_fechas_y_libro_vacio() {
    let repo = RepoMemoria {
        eventos: Ok(Vec::new()),
        lecturas: Cell::new(0),
    };
    let desde = dia_cierre("2023-12-20");
    let hasta = dia_cierre("2024-03-15");
    let datos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();
    let fechas: Vec<_> = datos.cierres.iter().map(|c| c.fecha).collect();

    assert_eq!(
        fechas,
        vec![
            dia_cierre("2023-12-31"),
            dia_cierre("2024-01-31"),
            dia_cierre("2024-02-29"),
        ]
    );
    assert!(datos.cierres.iter().all(|c| c.cuentas.is_empty()));
    // No tomamos en cuenta el mes que aun no ha terminado
    let parcial =
        consultar_saldos_mensuales(&repo, dia_cierre("2024-03-01"), hasta, hasta).unwrap();
    assert!(parcial.cierres.is_empty());

    let cierre = consultar_saldos_mensuales(
        &repo,
        dia_cierre("2024-02-29"),
        dia_cierre("2024-02-29"),
        hasta,
    )
    .unwrap();
    assert_eq!(cierre.cierres.len(), 1);
    assert_eq!(cierre.cierres[0].fecha, dia_cierre("2024-02-29"));

    let error = consultar_saldos_mensuales(&repo, hasta, desde, hasta).unwrap_err();
    assert_eq!(error.campo, "desde");
    let error =
        consultar_saldos_mensuales(&repo, desde, hasta, dia_cierre("2024-03-14")).unwrap_err();
    assert_eq!(error.campo, "hasta");
}

#[test]
fn saldos_mensuales_error_de_lectura() {
    let repo = RepoMemoria {
        eventos: Err("No se pudo abrir el libro".into()),
        lecturas: Cell::new(0),
    };
    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-11-30");
    let error = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap_err();

    assert_eq!(error.campo, "almacenamiento");
    assert_eq!(repo.lecturas.get(), 1);
}

#[test]
fn evolucion_mensual_con_ajustes_y_grupo() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Banco evolucion", "USD");
    cuenta(&mut repo, "Sin movimientos", "USD");
    let ingreso = movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "70.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );
    let gasto = movimiento(
        &mut repo,
        &banco,
        "gasto",
        "40.00",
        "2026-10-20",
        "Alimentación",
        "Comida",
    );
    // Corregimos los montos del ingreso y del gasto
    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &banco,
        &ingreso,
        "90.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();
    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &banco,
        &gasto,
        "30.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();
    repo.guardar_moneda_grupo("grupo-evolucion", "USD").unwrap();
    repo.elegir_cuenta_grupo_verificada("grupo-evolucion", &banco)
        .unwrap();
    let parte = EventoCambioRecibido {
        id: "parte-evolucion".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "grupo-evolucion".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: "gasto-evolucion".into(),
        concepto: "Cena".into(),
        fecha: "2026-11-20".into(),
        moneda: "USD".into(),
        monto_parte: "7.25".into(),
        incluye_centimos_redondeo: false,
    };
    assert_eq!(
        repo.aplicar_lote_cambios(1, vec![parte.clone()]).unwrap(),
        1
    );
    assert_eq!(repo.aplicar_lote_cambios(1, vec![parte]).unwrap(), 0);
    let antes = repo.obtener_eventos().unwrap();
    drop(repo);

    let repo = dir.abrir();
    let desde = dia_cierre("2026-10-10");
    let hasta = dia_cierre("2026-12-15");
    let datos = consultar_evolucion_mensual(&repo, desde, hasta, hasta).unwrap();
    let meses = &datos.meses;
    assert_eq!(meses.len(), 3);
    assert_eq!(meses[0].desde, desde);
    assert_eq!(meses[2].hasta, hasta);
    assert_eq!(meses[0].cantidad_movimientos, 2);
    assert_eq!(meses[0].por_moneda["USD"].ingresos, Decimal::from(90));
    assert_eq!(meses[0].por_moneda["USD"].gastos, Decimal::from(30));
    assert_eq!(meses[0].por_moneda["USD"].neto, Decimal::from(60));
    assert_eq!(meses[1].cantidad_movimientos, 1);
    assert_eq!(
        meses[1].totales_en_base.as_ref().unwrap().neto,
        Decimal::new(-725, 2)
    );
    assert_eq!(meses[2].cantidad_movimientos, 0);
    assert_eq!(
        meses[2].totales_en_base.as_ref().unwrap().neto,
        Decimal::ZERO
    );
    let total = datos.totales_en_base.as_ref().unwrap();
    assert_eq!(total.ingresos, Decimal::from(90));
    assert_eq!(total.gastos, Decimal::new(3725, 2));
    assert_eq!(total.neto, Decimal::new(5275, 2));
    // Vemos si la consulta no cambia los datos guardados
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    let memoria = RepoMemoria {
        eventos: Ok(antes),
        lecturas: Cell::new(0),
    };
    let otros = consultar_evolucion_mensual(&memoria, desde, hasta, hasta).unwrap();
    assert_eq!(memoria.lecturas.get(), 1);
    assert_eq!(otros, datos);
}

#[test]
fn evolucion_mensual_con_tasas_historicas() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let euros = cuenta(&mut repo, "Euros evolucion", "EUR");
    let bolivares = cuenta(&mut repo, "Bolivares evolucion", "VES");
    let tasa = ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.20",
        "2026-10-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();
    ejecutar_registrar_tasa(
        &mut repo,
        "USD",
        "VES",
        "2.00",
        "2026-10-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();
    movimiento(
        &mut repo,
        &euros,
        "ingreso",
        "100.00",
        "2026-10-15",
        "Salario",
        "Pago euros",
    );
    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "20.00",
        "2026-10-15",
        "Alimentación",
        "Gasto euros",
    );
    movimiento(
        &mut repo,
        &bolivares,
        "ingreso",
        "10.00",
        "2026-10-16",
        "Salario",
        "Pago Bs",
    );

    // Cambiar las tasas no puede cambiar los valores anteriores
    ejecutar_eliminar_tasa(&mut repo, &tasa.id, "prueba", &RELOJ, &GeneradorUuid).unwrap();
    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.50",
        "2026-10-10",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();
    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-10-31");
    let datos = consultar_evolucion_mensual(&repo, desde, hasta, hasta).unwrap();
    let total = datos.meses[0].totales_en_base.as_ref().unwrap();
    assert_eq!(total.ingresos, Decimal::from(125));
    assert_eq!(total.gastos, Decimal::from(24));
    assert_eq!(total.neto, Decimal::from(101));
    assert!(datos.meses[0].tasas_faltantes.is_empty());
}

#[test]
fn evolucion_mensual_sin_tasas_y_fechas() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let euros = cuenta(&mut repo, "EUR sin tasa", "EUR");
    let usdt = cuenta(&mut repo, "USDT sin tasa", "USDT");
    let banco = cuenta(&mut repo, "USD evolucion", "USD");
    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "5.00",
        "2026-10-20",
        "Alimentación",
        "Gasto 1",
    );
    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "6.00",
        "2026-10-20",
        "Alimentación",
        "Gasto 2",
    );
    movimiento(
        &mut repo,
        &usdt,
        "ingreso",
        "9.00",
        "2026-10-20",
        "Salario",
        "Pago USDT",
    );
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "12.00",
        "2026-11-15",
        "Salario",
        "Pago USD",
    );
    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-11-30");
    let datos = consultar_evolucion_mensual(&repo, desde, hasta, hasta).unwrap();
    let octubre = &datos.meses[0];
    assert!(octubre.totales_en_base.is_none());
    // Si falta alguna tasa no mostramos el total
    assert_eq!(octubre.tasas_faltantes.len(), 2);
    assert_eq!(octubre.por_moneda["EUR"].gastos, Decimal::from(11));
    assert_eq!(octubre.por_moneda["USDT"].ingresos, Decimal::from(9));
    assert_eq!(
        datos.meses[1].totales_en_base.as_ref().unwrap().neto,
        Decimal::from(12)
    );
    assert!(datos.totales_en_base.is_none());
    assert_eq!(
        consultar_evolucion_mensual(&repo, hasta, desde, hasta)
            .unwrap_err()
            .campo,
        "desde"
    );
    assert_eq!(
        consultar_evolucion_mensual(&repo, desde, hasta, desde)
            .unwrap_err()
            .campo,
        "hasta"
    );
}

#[test]
fn gastos_por_categoria_limites_de_cada_mes() {
    use cuentas_claras_aplicacion::presupuestos::{
        cambiar_presupuesto, definir_presupuesto, quitar_presupuesto,
    };

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Banco categorias", "USD");

    let padre = crear_categoria_jerarquica(
        &mut repo,
        "Viajes",
        "gasto",
        None,
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    let hija = crear_categoria_jerarquica(
        &mut repo,
        "Hotel",
        "gasto",
        Some(&padre),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    definir_presupuesto(
        &mut repo,
        &padre,
        "100.00",
        "USD",
        Some(80),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto(
        &mut repo,
        &hija,
        "40.00",
        "USD",
        Some(80),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();

    let noviembre = RelojPrueba("2026-11-05T12:00:00Z");

    cambiar_presupuesto(
        &mut repo,
        &padre,
        "150.00",
        "USD",
        Some(85),
        "prueba",
        &noviembre,
        &GeneradorUuid,
    )
    .unwrap();
    quitar_presupuesto(&mut repo, &hija, "prueba", &RELOJ, &GeneradorUuid).unwrap();

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "10.00",
        "2026-10-15",
        &padre,
        "Viaje anterior",
    );
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "20.00",
        "2026-11-10",
        &padre,
        "Pasaje",
    );

    let gasto = movimiento(
        &mut repo,
        &banco,
        "gasto",
        "35.00",
        "2026-11-12",
        &hija,
        "Hotel",
    );

    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &banco,
        &gasto,
        "30.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let antes = repo.obtener_eventos().unwrap();
    drop(repo);

    let repo = dir.abrir();

    let rango = RangoFechasInforme {
        desde: dia_cierre("2026-10-01"),
        hasta: dia_cierre("2026-12-31"),
    };

    let datos = consultar_gastos_por_categoria(&repo, rango, None).unwrap();
    let fila = datos
        .informe
        .categorias
        .iter()
        .find(|c| c.categoria_id == padre)
        .unwrap();

    assert_eq!(
        fila.total_en_base.as_ref().unwrap().cantidad(),
        Decimal::from(60)
    );
    assert_eq!(
        fila.subcategorias[0]
            .total_en_base
            .as_ref()
            .unwrap()
            .cantidad(),
        Decimal::from(30)
    );
    assert!(!datos.informe.presupuestos_aplicables);

    // Revisamos como fueron cambiando los limites
    let meses = &datos.limites_por_mes;

    assert_eq!(meses.len(), 3);

    for (i, monto) in [100, 150, 150].iter().enumerate() {
        let p = meses[i]
            .presupuestos
            .iter()
            .find(|p| p.categoria_id == padre)
            .unwrap();

        assert_eq!(p.monto.cantidad(), Decimal::from(*monto));
    }

    assert_eq!(meses[0].presupuestos.len(), 2);
    assert_eq!(meses[1].presupuestos.len(), 2);
    assert_eq!(meses[2].presupuestos.len(), 1);

    // Un mes completo debe mostrar tambien el avance de los presupuestos
    let rango = RangoFechasInforme::mes_en_curso(dia_cierre("2026-11-15"));
    let datos = consultar_gastos_por_categoria(&repo, rango, None).unwrap();
    let fila = &datos.informe.categorias[0];

    assert_eq!(
        fila.presupuesto.as_ref().unwrap().limite.cantidad(),
        Decimal::from(150)
    );
    assert_eq!(
        fila.subcategorias[0]
            .presupuesto
            .as_ref()
            .unwrap()
            .limite
            .cantidad(),
        Decimal::from(40)
    );

    // La consulta no debe cambiar los eventos
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    let memoria = RepoMemoria {
        eventos: Ok(antes),
        lecturas: Cell::new(0),
    };

    assert_eq!(
        consultar_gastos_por_categoria(&memoria, rango, None).unwrap(),
        datos
    );
    assert_eq!(memoria.lecturas.get(), 1);
}

#[test]
fn gastos_por_categoria_con_moneda_de_presupuesto_anterior() {
    use cuentas_claras_aplicacion::presupuestos::definir_presupuesto;
    use cuentas_claras_aplicacion::tasas_monedas::ejecutar_cambiar_moneda_base;

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let euros = cuenta(&mut repo, "Euros categorias", "EUR");
    let bolivares = cuenta(&mut repo, "Bolivares categorias", "VES");

    let cat = crear_categoria_jerarquica(
        &mut repo,
        "Comida propia",
        "gasto",
        None,
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    definir_presupuesto(
        &mut repo,
        &cat,
        "100.00",
        "USD",
        Some(80),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();

    let tasa = ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.20",
        "2026-10-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "20.00",
        "2026-10-15",
        &cat,
        "Comida",
    );

    ejecutar_eliminar_tasa(&mut repo, &tasa.id, "prueba", &RELOJ, &GeneradorUuid).unwrap();

    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.50",
        "2026-10-10",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_cambiar_moneda_base(&mut repo, "EUR", "prueba", &RELOJ, &GeneradorUuid).unwrap();

    let rango = RangoFechasInforme::mes_en_curso(dia_cierre("2026-10-15"));
    let datos = consultar_gastos_por_categoria(&repo, rango, None).unwrap();

    assert_eq!(datos.informe.moneda_base, "EUR");

    let fila = &datos.informe.categorias[0];

    assert_eq!(
        fila.total_en_base.as_ref().unwrap().cantidad(),
        Decimal::from(20)
    );

    let p = fila.presupuesto.as_ref().unwrap();

    // El presupuesto sigue estando en dolares
    assert_eq!(p.limite.moneda(), "USD");

    match &p.resultado {
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base, ..
        } => {
            assert_eq!(gastado_en_base.moneda(), "USD");
            assert_eq!(gastado_en_base.cantidad(), Decimal::from(24));
        }
        otro => panic!("No se calculo el presupuesto: {:?}", otro),
    }

    // Si falta una tasa no devolvemos un total incompleto
    movimiento(
        &mut repo,
        &bolivares,
        "gasto",
        "10.00",
        "2026-10-20",
        &cat,
        "Compra Bs",
    );

    let datos = consultar_gastos_por_categoria(&repo, rango, None).unwrap();

    assert!(datos.informe.total_general_en_base.is_none());
    assert_eq!(datos.informe.tasas_faltantes[0].origen, "VES");
    assert_eq!(datos.informe.tasas_faltantes[0].destino, "EUR");
}

#[test]
fn filtros_informes_por_cuenta_y_fechas() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Banco filtros", "USD");
    let euros = cuenta(&mut repo, "Euros filtros", "EUR");

    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "25.00",
        "2026-10-05",
        "Salario",
        "Antes del rango",
    );
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "20.00",
        "2026-10-15",
        "Alimentación",
        "Inicio del rango",
    );
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "10.00",
        "2026-10-31",
        "Salario",
        "Pago",
    );
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "5.00",
        "2026-11-15",
        "Alimentación",
        "Fin del rango",
    );
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "9.00",
        "2026-11-16",
        "Alimentación",
        "Fuera del rango",
    );
    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "50.00",
        "2026-10-20",
        "Alimentación",
        "Otra cuenta",
    );

    let antes = repo.obtener_eventos().unwrap();

    let desde = Some("2026-10-15");
    let hasta = Some("2026-11-15");
    let hoy = dia_cierre("2026-12-01");
    let id = format!(" {} ", banco);

    // Para el saldo si contamos lo que ocurrio antes del rango
    let saldos = consultar_saldos_mensuales_filtrados(&repo, desde, hasta, Some(&id), hoy).unwrap();

    assert_eq!(saldos.cierres.len(), 1);
    assert_eq!(saldos.cierres[0].cuentas.len(), 1);
    assert_eq!(
        saldo_cierre(&saldos.cierres[0], &banco),
        Some(Decimal::from(115))
    );
    assert_eq!(saldos.saldo_al_final.fecha, dia_cierre("2026-11-15"));
    assert_eq!(
        saldo_cierre(&saldos.saldo_al_final, &banco),
        Some(Decimal::from(110))
    );
    assert_eq!(saldo_cierre(&saldos.saldo_al_final, &euros), None);

    // En ingresos y gastos solo contamos las fechas del rango
    let evolucion =
        consultar_evolucion_mensual_filtrada(&repo, desde, hasta, Some(&id), hoy).unwrap();

    assert_eq!(evolucion.meses.len(), 2);

    let total = evolucion.totales_en_base.unwrap();

    assert_eq!(total.ingresos, Decimal::from(10));
    assert_eq!(total.gastos, Decimal::from(25));
    assert_eq!(total.neto, Decimal::from(-15));
    assert!(evolucion.meses.iter().all(|m| m.tasas_faltantes.is_empty()));

    let gastos =
        consultar_gastos_por_categoria_filtrados(&repo, desde, hasta, Some(&id), hoy).unwrap();

    assert_eq!(gastos.informe.cuenta_id.as_deref(), Some(banco.as_str()));
    assert_eq!(gastos.informe.cantidad_gastos, 2);
    assert_eq!(
        gastos.informe.total_general_en_base.unwrap().cantidad(),
        Decimal::from(25)
    );
    assert!(!gastos.informe.presupuestos_aplicables);

    // Al quitar el filtro aparece la tasa faltante de la otra cuenta
    let todos = consultar_evolucion_mensual_filtrada(&repo, desde, hasta, Some(" "), hoy).unwrap();

    assert!(todos.totales_en_base.is_none());
    assert_eq!(todos.meses[0].tasas_faltantes[0].origen, "EUR");
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn filtros_informes_datos_invalidos_y_rango_vacio() {
    let repo = RepoMemoria {
        eventos: Ok(Vec::new()),
        lecturas: Cell::new(0),
    };

    let hoy = dia_cierre("2026-11-15");
    let desde = Some("2026-11-01");
    let hasta = Some("2026-11-15");

    // Una fecha incorrecta no debe hacer que se lea el libro
    let error = consultar_saldos_mensuales_filtrados(&repo, Some("2026-02-30"), hasta, None, hoy)
        .unwrap_err();
    assert_eq!(error.campo, "desde");

    let error = consultar_evolucion_mensual_filtrada(&repo, desde, None, None, hoy).unwrap_err();
    assert_eq!(error.campo, "desde");

    let error =
        consultar_gastos_por_categoria_filtrados(&repo, desde, Some("2026-11-16"), None, hoy)
            .unwrap_err();
    assert_eq!(error.campo, "hasta");

    assert_eq!(repo.lecturas.get(), 0);

    let error = consultar_saldos_mensuales_filtrados(&repo, desde, hasta, Some("no-existe"), hoy)
        .unwrap_err();
    assert_eq!(error.campo, "cuenta");

    let error = consultar_evolucion_mensual_filtrada(&repo, desde, hasta, Some("no-existe"), hoy)
        .unwrap_err();
    assert_eq!(error.campo, "cuenta");

    let error =
        consultar_gastos_por_categoria_filtrados(&repo, desde, hasta, Some("no-existe"), hoy)
            .unwrap_err();
    assert_eq!(error.campo, "cuenta");

    assert_eq!(repo.lecturas.get(), 3);

    // Aunque no haya movimientos tenemos los 12 meses
    let datos = consultar_evolucion_mensual_filtrada(&repo, None, None, None, hoy).unwrap();

    assert_eq!(datos.meses.len(), 12);
    assert_eq!(datos.meses[0].desde, dia_cierre("2025-12-01"));
    assert_eq!(datos.meses[11].hasta, hoy);
    assert!(datos.meses.iter().all(|m| m.cantidad_movimientos == 0));

    let datos = consultar_saldos_mensuales_filtrados(&repo, None, None, None, hoy).unwrap();

    assert_eq!(datos.cierres.len(), 11);
    assert!(datos.cierres.iter().all(|m| m.cuentas.is_empty()));
    assert!(datos.saldo_al_final.cuentas.is_empty());

    let datos = consultar_gastos_por_categoria_filtrados(&repo, None, None, None, hoy).unwrap();

    assert_eq!(datos.informe.cantidad_gastos, 0);
    assert_eq!(repo.lecturas.get(), 6);
}

#[test]
fn valoraciones_ingreso_y_gasto_se_conservan() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let euros = cuenta(&mut repo, "Euros valoraciones", "EUR");

    let tasa = ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.20",
        "2026-10-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let ingreso = movimiento(
        &mut repo,
        &euros,
        "ingreso",
        "100.00",
        "2026-10-15",
        "Salario",
        "Pago original",
    );
    let gasto = movimiento(
        &mut repo,
        &euros,
        "gasto",
        "20.00",
        "2026-10-15",
        "Alimentación",
        "Gasto original",
    );

    let eventos = repo.obtener_eventos().unwrap();

    // Chequeamos que los 2 movimientos tengan su propia valoracion
    for (id, tipo) in [
        (&ingreso, "ValoracionIngresoFijada"),
        (&gasto, "ValoracionGastoFijada"),
    ] {
        let mut cant = 0;

        for ev in &eventos {
            if ev.tipo == tipo {
                let datos: Value = serde_json::from_str(&ev.datos_json).unwrap();

                if datos["movimiento_id"].as_str() == Some(id.as_str())
                    && datos["moneda_base"] == "USD"
                {
                    assert_eq!(datos["tasa_id"].as_str(), Some(tasa.id.as_str()));
                    cant += 1;
                }
            }
        }

        assert_eq!(cant, 1);
    }

    // Agregamos una tasa para Octubre pero luego de registrar los movimientos
    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.30",
        "2026-10-10",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.50",
        "2026-11-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_eliminar_tasa(&mut repo, &tasa.id, "prueba", &RELOJ, &GeneradorUuid).unwrap();

    let antes = repo.obtener_eventos().unwrap();
    drop(repo);

    let repo = dir.abrir();
    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-11-30");
    let datos = consultar_evolucion_mensual(&repo, desde, hasta, hasta).unwrap();

    let total = datos.meses[0].totales_en_base.as_ref().unwrap();

    assert_eq!(total.ingresos, Decimal::from(120));
    assert_eq!(total.gastos, Decimal::from(24));
    assert_eq!(total.neto, Decimal::from(96));

    // El patrimonio si cambia con las tasas de cada cierre
    let datos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();

    assert_eq!(
        datos.cierres[0].valoracion.total_en_base,
        Some(Decimal::from(234))
    );
    assert_eq!(
        datos.cierres[1].valoracion.total_en_base,
        Some(Decimal::from(270))
    );
    assert_eq!(
        datos.cierres[1].valoracion.por_cuenta[&euros],
        Some(Decimal::from(270))
    );
    assert_eq!(
        datos.cierres[0].valoracion.por_moneda["EUR"].saldo,
        Decimal::from(180)
    );
    assert_eq!(
        datos.cierres[0].valoracion.por_moneda["EUR"]
            .tasa
            .as_ref()
            .unwrap()
            .valor,
        Decimal::new(130, 2)
    );

    assert_eq!(repo.obtener_eventos().unwrap(), antes);
    assert!(fijaciones_faltantes(&antes).unwrap().is_empty());

    // Simulamos un libro anterior que aun no guardaba las valoraciones de ingresos
    let mut viejo = antes.clone();
    viejo.retain(|ev| ev.tipo != "ValoracionIngresoFijada");

    let nuevas = fijaciones_faltantes(&viejo).unwrap();

    assert_eq!(nuevas.len(), 1);
    assert!(antes.contains(&nuevas[0]));

    viejo.extend(nuevas);

    assert!(validar_proyeccion_eventos(&viejo).is_ok());
}

#[test]
fn patrimonio_mensual_tasa_inversa_y_faltante() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco cierres", "USD");
    let euros = cuenta(&mut repo, "Euros cierres", "EUR");

    let tasa = ejecutar_registrar_tasa(
        &mut repo,
        "USD",
        "EUR",
        "0.80",
        "2026-11-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-11-30");
    let datos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();

    // La tasa de Noviembre no sirve para el cierre de Octubre
    let octubre = &datos.cierres[0].valoracion;

    assert!(octubre.total_en_base.is_none());
    assert_eq!(octubre.por_cuenta[&banco], Some(Decimal::from(100)));
    assert_eq!(octubre.por_cuenta[&euros], None);
    assert_eq!(octubre.tasas_faltantes[0].origen, "EUR");
    assert_eq!(octubre.tasas_faltantes[0].destino, "USD");
    assert_eq!(octubre.tasas_faltantes[0].fecha, dia_cierre("2026-10-31"));

    let noviembre = &datos.cierres[1].valoracion;

    assert_eq!(noviembre.total_en_base, Some(Decimal::from(225)));
    assert_eq!(noviembre.por_cuenta[&euros], Some(Decimal::from(125)));
    assert!(noviembre.por_moneda["EUR"].inversa);
    assert_eq!(noviembre.por_moneda["EUR"].tasa.as_ref(), Some(&tasa));
    assert_eq!(&datos.saldo_al_final.valoracion, noviembre);

    let filtrado = consultar_saldos_mensuales_filtrados(
        &repo,
        Some("2026-10-01"),
        Some("2026-10-31"),
        Some(&banco),
        hasta,
    )
    .unwrap();

    assert_eq!(
        filtrado.cierres[0].valoracion.total_en_base,
        Some(Decimal::from(100))
    );
    assert!(filtrado.cierres[0].valoracion.tasas_faltantes.is_empty());
}
#[test]
#[ignore = "medición de rendimiento en release con 50.000 movimientos"]
fn rendimiento_informe_anual_con_50000_movimientos() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let cuenta_id = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Cuenta rendimiento",
        "banco",
        "USD",
        "100.00",
        "prueba",
        &RelojPrueba("2025-12-01T12:00:00Z"),
        &GeneradorUuid,
    )
    .unwrap()
    .id()
    .to_string();
    let mut db = rusqlite::Connection::open(dir.0.join("libro.sqlite")).unwrap();
    let tx = db.transaction().unwrap();
    {
        let mut insercion = tx.prepare("INSERT INTO eventos_libro (id, tipo, momento_registro, dispositivo_origen, datos_json) VALUES (?1, 'MovimientoRegistrado', ?2, 'perf', ?3)").unwrap();
        let base = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z").unwrap();
        for i in 0..50_000 {
            let datos = json!({"movimiento_id": format!("perf-m-{i}"), "cuenta_id": cuenta_id, "tipo": "gasto", "monto": {"cantidad": "1.00", "moneda": "USD"}, "fecha": format!("2026-{:02}-01", i % 12 + 1), "categoria": "Alimentación", "nota": "Prueba"});
            let instante = (base + chrono::Duration::milliseconds(i)).to_rfc3339();
            insercion
                .execute(rusqlite::params![
                    format!("perf-e-{i}"),
                    instante,
                    datos.to_string()
                ])
                .unwrap();
        }
    }
    tx.commit().unwrap();
    drop(db);
    let inicio = std::time::Instant::now();
    let resultado = consultar_evolucion_mensual_filtrada(
        &repo,
        Some("2026-01-01"),
        Some("2026-12-31"),
        None,
        NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(),
    )
    .unwrap();
    let duracion = inicio.elapsed();
    assert_eq!(
        resultado
            .meses
            .iter()
            .map(|m| m.cantidad_movimientos)
            .sum::<usize>(),
        50_000
    );
    println!("Informe de evolución con SQLite y 50.000 movimientos: {duracion:?}");
    assert!(
        duracion < std::time::Duration::from_secs(1),
        "El informe tardó {duracion:?}; límite: 1 s"
    );
}

#[test]
fn tasas_faltantes_de_los_informes_por_mes() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Banco tasas", "USD");
    let euros = cuenta(&mut repo, "Euros tasas", "EUR");

    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "5.00",
        "2026-10-15",
        "Alimentación",
        "Comida 1",
    );
    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "6.00",
        "2026-10-15",
        "Alimentación",
        "Comida 2",
    );
    movimiento(
        &mut repo,
        &euros,
        "ingreso",
        "10.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );
    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "4.00",
        "2026-10-20",
        "Alimentación",
        "Comida 3",
    );

    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.20",
        "2026-11-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "20.00",
        "2026-11-15",
        "Alimentación",
        "Comida 4",
    );

    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-11-30");
    let rango = RangoFechasInforme { desde, hasta };
    let antes = repo.obtener_eventos().unwrap();

    // Octubre queda pendiente pero Noviembre se puede calcular
    let saldos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();
    let avisos = saldos.tasas_faltantes_por_mes();

    assert_eq!(avisos.len(), 1);
    assert_eq!(avisos[0].mes, "2026-10");
    assert_eq!(avisos[0].tasas_faltantes.len(), 1);
    assert_eq!(avisos[0].tasas_faltantes[0].fecha, dia_cierre("2026-10-31"));
    assert!(saldos.cierres[0].valoracion.total_en_base.is_none());
    assert!(saldos.cierres[1].valoracion.total_en_base.is_some());

    let evolucion = consultar_evolucion_mensual(&repo, desde, hasta, hasta).unwrap();
    let avisos = evolucion.tasas_faltantes_por_mes();

    assert_eq!(avisos.len(), 1);
    assert_eq!(avisos[0].mes, "2026-10");
    assert_eq!(avisos[0].tasas_faltantes.len(), 2);
    assert!(evolucion.meses[0].totales_en_base.is_none());
    assert_eq!(
        evolucion.meses[1].totales_en_base.as_ref().unwrap().gastos,
        Decimal::from(24)
    );

    // No repetimos la tasa del 15 pero si mostramos la del 20
    let gastos = consultar_gastos_por_categoria(&repo, rango, None).unwrap();

    assert_eq!(gastos.tasas_faltantes_por_mes, avisos);
    assert_eq!(avisos[0].tasas_faltantes[0].origen, "EUR");
    assert_eq!(avisos[0].tasas_faltantes[0].destino, "USD");
    assert_eq!(avisos[0].tasas_faltantes[0].fecha, dia_cierre("2026-10-15"));
    assert_eq!(avisos[0].tasas_faltantes[1].fecha, dia_cierre("2026-10-20"));
    assert!(gastos.informe.total_general_en_base.is_none());

    assert!(
        consultar_gastos_por_categoria(&repo, rango, Some(&banco))
            .unwrap()
            .tasas_faltantes_por_mes
            .is_empty()
    );

    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    // Pusimos la tasa que nos faltaba
    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.10",
        "2026-10-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let saldos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();
    let evolucion = consultar_evolucion_mensual(&repo, desde, hasta, hasta).unwrap();
    let gastos = consultar_gastos_por_categoria(&repo, rango, None).unwrap();

    assert!(saldos.tasas_faltantes_por_mes().is_empty());
    assert!(evolucion.tasas_faltantes_por_mes().is_empty());
    assert!(gastos.tasas_faltantes_por_mes.is_empty());
    assert_eq!(
        gastos.informe.total_general_en_base.unwrap().cantidad(),
        Decimal::new(4050, 2)
    );
}

#[test]
fn tasas_faltantes_del_presupuesto_van_aparte() {
    use cuentas_claras_aplicacion::presupuestos::definir_presupuesto;
    use cuentas_claras_aplicacion::tasas_monedas::ejecutar_cambiar_moneda_base;

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let euros = cuenta(&mut repo, "Euros limites", "EUR");

    let cat = crear_categoria_jerarquica(
        &mut repo,
        "Viaje tasas",
        "gasto",
        None,
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    let sub = crear_categoria_jerarquica(
        &mut repo,
        "Hotel tasas",
        "gasto",
        Some(&cat),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    definir_presupuesto(
        &mut repo,
        &cat,
        "100.00",
        "USD",
        Some(80),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto(
        &mut repo,
        &sub,
        "40.00",
        "USD",
        Some(80),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_cambiar_moneda_base(&mut repo, "EUR", "prueba", &RELOJ, &GeneradorUuid).unwrap();

    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "20.00",
        "2026-10-15",
        &sub,
        "Hotel",
    );

    let rango = RangoFechasInforme::mes_en_curso(dia_cierre("2026-10-15"));
    let datos = consultar_gastos_por_categoria(&repo, rango, None).unwrap();

    // Tenemos el gasto en euros aunque no podamos compararlo con los limites en dolares
    assert_eq!(
        datos
            .informe
            .total_general_en_base
            .as_ref()
            .unwrap()
            .cantidad(),
        Decimal::from(20)
    );
    assert!(datos.tasas_faltantes_por_mes.is_empty());
    assert_eq!(datos.tasas_faltantes_presupuestos.len(), 2);

    for id in [&cat, &sub] {
        let p = datos
            .tasas_faltantes_presupuestos
            .iter()
            .find(|p| &p.categoria_id == id)
            .unwrap();

        assert_eq!(p.meses.len(), 1);
        assert_eq!(p.meses[0].mes, "2026-10");
        assert_eq!(p.meses[0].tasas_faltantes.len(), 1);

        let tasa = &p.meses[0].tasas_faltantes[0];

        assert_eq!(tasa.origen, "EUR");
        assert_eq!(tasa.destino, "USD");
        assert_eq!(tasa.fecha, dia_cierre("2026-10-15"));
    }

    // Aunque tengamos una tasa vieja sigue faltando la del dia del gasto
    cuentas_claras_aplicacion::tasas_monedas::ejecutar_registrar_tasa_con_vigencia(
        &mut repo,
        "EUR",
        "USD",
        "1.20",
        "2026-10-01",
        "manual",
        Some("2026-10-10"),
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let resp = consultar_gastos_por_categoria(&repo, rango, None).unwrap();

    assert_eq!(resp, datos);
}

#[test]
fn informes_transferencias_ajustes_y_grupos() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco transferencias", "USD");
    let ahorro = cuenta(&mut repo, "Ahorro transferencias", "USD");

    let cat = id_categoria_historica("Alimentación", &TipoMovimiento::Gasto);

    cuentas_claras_aplicacion::presupuestos::definir_presupuesto(
        &mut repo,
        &cat,
        "100.00",
        "USD",
        Some(80),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();

    let ingreso = movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "70.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );
    let gasto = movimiento(
        &mut repo,
        &banco,
        "gasto",
        "40.00",
        "2026-10-20",
        "Alimentación",
        "Comida",
    );

    let d = DatosTransferenciaRegistrada {
        cuenta_origen: banco.clone(),
        cuenta_destino: ahorro.clone(),
        monto_origen: Monto::desde_str("25.00", "USD").unwrap(),
        monto_destino: Monto::desde_str("25.00", "USD").unwrap(),
        tasa: TasaTransferencia {
            numerador: Decimal::ONE,
            denominador: Decimal::ONE,
        },
        fecha: "2026-10-25".into(),
        nota: None,
    };

    registrar_transferencia_local(&mut repo, d, "prueba", &RELOJ, &GeneradorUuid).unwrap();

    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &banco,
        &ingreso,
        "90.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &banco,
        &gasto,
        "30.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    // Bajamos nada mas nuestra parte del gasto de grupo
    repo.guardar_moneda_grupo("grupo-transfer", "USD").unwrap();
    repo.elegir_cuenta_grupo_verificada("grupo-transfer", &banco)
        .unwrap();

    let parte = EventoCambioRecibido {
        id: "parte-transfer".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "grupo-transfer".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: "gasto-transfer".into(),
        concepto: "Cena".into(),
        fecha: "2026-11-20".into(),
        moneda: "USD".into(),
        monto_parte: "7.25".into(),
        incluye_centimos_redondeo: false,
    };

    assert_eq!(
        repo.aplicar_lote_cambios(1, vec![parte.clone()]).unwrap(),
        1
    );
    assert_eq!(repo.aplicar_lote_cambios(1, vec![parte]).unwrap(), 0);

    let antes = repo.obtener_eventos().unwrap();
    drop(repo);

    let repo = dir.abrir();

    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-12-31");

    let datos = consultar_evolucion_mensual(&repo, desde, hasta, hasta).unwrap();
    let total = datos.totales_en_base.unwrap();

    // No contamos la transferencia ni repetimos los ajustes
    assert_eq!(datos.meses[0].cantidad_movimientos, 2);
    assert_eq!(datos.meses[1].cantidad_movimientos, 1);
    assert_eq!(datos.meses[2].cantidad_movimientos, 0);

    assert_eq!(total.ingresos, Decimal::from(90));
    assert_eq!(total.gastos, Decimal::new(3725, 2));
    assert_eq!(total.neto, Decimal::new(5275, 2));

    let gastos =
        consultar_gastos_por_categoria(&repo, RangoFechasInforme { desde, hasta }, None).unwrap();

    assert_eq!(gastos.informe.cantidad_gastos, 2);
    assert_eq!(
        gastos.informe.total_general_en_base.unwrap().cantidad(),
        Decimal::new(3725, 2)
    );

    let octubre = RangoFechasInforme::mes_en_curso(desde);
    let gastos = consultar_gastos_por_categoria(&repo, octubre, None).unwrap();
    let fila = gastos
        .informe
        .categorias
        .iter()
        .find(|c| c.categoria_id == cat)
        .unwrap();

    match &fila.presupuesto.as_ref().unwrap().resultado {
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base, ..
        } => {
            assert_eq!(gastado_en_base.cantidad(), Decimal::from(30));
        }
        otro => panic!("No se pudo calcular el presupuesto: {:?}", otro),
    }

    // Para los saldos si importa lo que se movio entre cuentas
    let saldos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();

    assert_eq!(
        saldo_cierre(&saldos.cierres[0], &banco),
        Some(Decimal::from(105))
    );
    assert_eq!(
        saldo_cierre(&saldos.cierres[0], &ahorro),
        Some(Decimal::from(125))
    );
    assert_eq!(
        saldos.cierres[0].valoracion.total_en_base,
        Some(Decimal::from(230))
    );

    assert_eq!(
        saldo_cierre(&saldos.cierres[2], &banco),
        Some(Decimal::new(12775, 2))
    );
    assert_eq!(
        saldos.cierres[2].valoracion.total_en_base,
        Some(Decimal::new(25275, 2))
    );

    let detalle = ejecutar_obtener_detalle_cuenta(&repo, &banco).unwrap();

    assert_eq!(detalle.composicion.transferencias, "-25.00");
    assert_eq!(detalle.saldo_actual, "127.75");

    // La cuenta de ahorro solo recibio una transferencia
    let filtrado = consultar_evolucion_mensual_filtrada(
        &repo,
        Some("2026-10-01"),
        Some("2026-12-31"),
        Some(&ahorro),
        hasta,
    )
    .unwrap();

    assert!(filtrado.meses.iter().all(|m| m.cantidad_movimientos == 0));
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn transferencia_monedas_distintas_y_eventos_invalidos() {
    use cuentas_claras_aplicacion::respaldo::{parsear_eventos_ndjson, serializar_eventos_ndjson};

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco cambio", "USD");
    let euros = cuenta(&mut repo, "Euros cambio", "EUR");

    let d = DatosTransferenciaRegistrada {
        cuenta_origen: banco.clone(),
        cuenta_destino: euros.clone(),
        monto_origen: Monto::desde_str("3.00", "USD").unwrap(),
        monto_destino: Monto::desde_str("1.00", "EUR").unwrap(),
        tasa: TasaTransferencia {
            numerador: Decimal::ONE,
            denominador: Decimal::from(3),
        },
        fecha: "2026-10-15".into(),
        nota: None,
    };

    let id = registrar_transferencia_local(&mut repo, d.clone(), "prueba", &RELOJ, &GeneradorUuid)
        .unwrap();

    let antes = repo.obtener_eventos().unwrap();
    let ev = antes.iter().find(|e| e.id == id).unwrap();

    // Si vuelve a llegar el mismo evento no se vuelve a aplicar
    repo.guardar_evento(ev).unwrap();

    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    let mut mal = d.clone();
    mal.cuenta_destino = banco.clone();

    assert!(
        registrar_transferencia_local(&mut repo, mal, "prueba", &RELOJ, &GeneradorUuid,).is_err()
    );

    let mut mal = d.clone();
    mal.tasa.denominador = Decimal::ZERO;

    assert!(
        registrar_transferencia_local(&mut repo, mal, "prueba", &RELOJ, &GeneradorUuid,).is_err()
    );
    // No podemos registrar una transferencia que tenga una fecha futura
    let mut mal = d.clone();
    mal.fecha = "2027-01-01".into();

    assert!(
        registrar_transferencia_local(&mut repo, mal, "prueba", &RELOJ, &GeneradorUuid,).is_err()
    );

    let mut mal = d;
    mal.monto_destino = Monto::desde_str("2.00", "EUR").unwrap();

    let ev = evento(
        "TransferenciaRegistrada",
        serde_json::to_value(&mal).unwrap(),
    );

    assert!(repo.guardar_evento_local(&ev).is_err());
    assert!(repo.guardar_evento(&ev).is_err());
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    let desde = dia_cierre("2026-10-01");
    let hasta = dia_cierre("2026-10-31");

    let saldos = consultar_saldos_mensuales(&repo, desde, hasta, hasta).unwrap();

    assert_eq!(
        saldo_cierre(&saldos.cierres[0], &banco),
        Some(Decimal::from(97))
    );
    assert_eq!(
        saldo_cierre(&saldos.cierres[0], &euros),
        Some(Decimal::from(101))
    );

    assert!(saldos.cierres[0].valoracion.total_en_base.is_none());

    // La tasa de la transferencia no es una tasa de patrimonio
    let datos = consultar_evolucion_mensual(&repo, desde, hasta, hasta).unwrap();

    assert!(datos.meses[0].tasas_faltantes.is_empty());
    assert_eq!(datos.meses[0].cantidad_movimientos, 0);
    assert_eq!(datos.totales_en_base.unwrap().neto, Decimal::ZERO);

    let gastos =
        consultar_gastos_por_categoria(&repo, RangoFechasInforme { desde, hasta }, None).unwrap();

    assert_eq!(gastos.informe.cantidad_gastos, 0);

    // Vemos si se pueden leer los datos al exportar el libro
    let texto = serializar_eventos_ndjson(&antes, RELOJ.ahora()).unwrap();
    let (_, leidos) = parsear_eventos_ndjson(&texto).unwrap();

    let memoria = RepoMemoria {
        eventos: Ok(leidos),
        lecturas: Cell::new(0),
    };

    assert_eq!(
        consultar_saldos_mensuales(&memoria, desde, hasta, hasta).unwrap(),
        saldos
    );
}

#[test]
fn informes_con_doce_meses_de_movimientos() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let inicio = RelojPrueba("2025-09-01T12:00:00Z");

    let banco = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Banco anual",
        "banco",
        "USD",
        "100.00",
        "prueba",
        &inicio,
        &GeneradorUuid,
    )
    .unwrap()
    .id()
    .to_string();

    let otra = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Otra cuenta",
        "banco",
        "USD",
        "100.00",
        "prueba",
        &inicio,
        &GeneradorUuid,
    )
    .unwrap()
    .id()
    .to_string();

    // Este ingreso solo afecta el saldo al iniciar el rango
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "10.00",
        "2025-10-31",
        "Salario",
        "Antes",
    );

    let mut anio = 2025;
    let mut mes = 11;

    // Metemos un ingreso y un gasto en c/u de los 12 meses
    for _ in 0..12 {
        let fecha = format!("{anio:04}-{mes:02}-15");
        let nota = format!("Pago {fecha}");
        movimiento(
            &mut repo, &banco, "ingreso", "20.00", &fecha, "Salario", &nota,
        );
        let nota = format!("Comida {fecha}");
        movimiento(
            &mut repo,
            &banco,
            "gasto",
            "5.00",
            &fecha,
            "Alimentación",
            &nota,
        );

        mes += 1;
        if mes == 13 {
            mes = 1;
            anio += 1;
        }
    }

    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "100.00",
        "2026-11-01",
        "Salario",
        "Despues",
    );
    movimiento(
        &mut repo,
        &otra,
        "gasto",
        "7.00",
        "2026-03-15",
        "Alimentación",
        "Otra comida",
    );

    let antes = repo.obtener_eventos().unwrap();
    drop(repo);
    let repo = dir.abrir();
    let hoy = dia_cierre("2026-10-31");

    // Sin pasar fechas nos deben salir los 12 meses
    let datos = consultar_evolucion_mensual_filtrada(&repo, None, None, Some(&banco), hoy).unwrap();
    assert_eq!(datos.meses.len(), 12);
    assert_eq!(datos.meses[0].mes, "2025-11");
    assert_eq!(datos.meses[11].mes, "2026-10");

    for mes in &datos.meses {
        assert_eq!(mes.cantidad_movimientos, 2);
        let total = mes.totales_en_base.as_ref().unwrap();
        assert_eq!(total.ingresos, Decimal::from(20));
        assert_eq!(total.gastos, Decimal::from(5));
        assert_eq!(total.neto, Decimal::from(15));
    }

    let total = datos.totales_en_base.unwrap();
    assert_eq!(total.ingresos, Decimal::from(240));
    assert_eq!(total.gastos, Decimal::from(60));
    assert_eq!(total.neto, Decimal::from(180));

    // Para el patrimonio si contamos el ingreso anterior al rango
    let saldos =
        consultar_saldos_mensuales_filtrados(&repo, None, None, Some(&banco), hoy).unwrap();
    assert_eq!(saldos.cierres.len(), 12);

    for (i, cierre) in saldos.cierres.iter().enumerate() {
        let esperado = Decimal::from(125 + 15 * i as i32);
        assert_eq!(saldo_cierre(cierre, &banco), Some(esperado));
        assert_eq!(cierre.valoracion.total_en_base, Some(esperado));
    }

    assert_eq!(saldos.saldo_al_final.fecha, hoy);
    assert_eq!(
        saldos.saldo_al_final.valoracion.total_en_base,
        Some(Decimal::from(290))
    );

    // En gastos podemos elegir ese mismo rango aunque no sea el que sale por defecto
    let gastos = consultar_gastos_por_categoria_filtrados(
        &repo,
        Some("2025-11-01"),
        Some("2026-10-31"),
        Some(&banco),
        hoy,
    )
    .unwrap();

    assert_eq!(gastos.informe.cantidad_gastos, 12);
    assert_eq!(
        gastos.informe.total_general_en_base.unwrap().cantidad(),
        Decimal::from(60)
    );
    assert_eq!(gastos.limites_por_mes.len(), 12);

    // Los meses sin movimientos no se saltan al filtrar por otra cuenta
    let datos = consultar_evolucion_mensual_filtrada(&repo, None, None, Some(&otra), hoy).unwrap();
    assert_eq!(datos.meses.len(), 12);
    assert_eq!(datos.meses[4].mes, "2026-03");
    assert_eq!(datos.meses[4].cantidad_movimientos, 1);
    assert_eq!(datos.meses[0].cantidad_movimientos, 0);
    assert_eq!(datos.totales_en_base.unwrap().gastos, Decimal::from(7));

    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn informes_rangos_de_mas_de_un_anio_y_febrero() {
    let repo = RepoMemoria {
        eventos: Ok(Vec::new()),
        lecturas: Cell::new(0),
    };
    let hoy = dia_cierre("2024-02-29");

    // Febrero puede terminar el dia 29
    let datos = consultar_evolucion_mensual_filtrada(&repo, None, None, None, hoy).unwrap();
    assert_eq!(datos.meses.len(), 12);
    assert_eq!(datos.meses[0].desde, dia_cierre("2023-03-01"));
    assert_eq!(datos.meses[11].hasta, hoy);

    let saldos = consultar_saldos_mensuales_filtrados(&repo, None, None, None, hoy).unwrap();
    assert_eq!(saldos.cierres.len(), 12);
    assert_eq!(saldos.cierres[11].fecha, hoy);

    // Si el mes no ha terminado dejamos su saldo aparte
    let dia = dia_cierre("2024-02-15");
    let saldos = consultar_saldos_mensuales_filtrados(&repo, None, None, None, dia).unwrap();
    assert_eq!(saldos.cierres.len(), 11);
    assert_eq!(saldos.cierres[10].fecha, dia_cierre("2024-01-31"));
    assert_eq!(saldos.saldo_al_final.fecha, dia);

    // Si elegimos mas de 12 meses no recortamos el rango
    let desde = Some("2023-01-01");
    let hasta = Some("2024-02-29");
    let datos = consultar_evolucion_mensual_filtrada(&repo, desde, hasta, None, hoy).unwrap();
    assert_eq!(datos.meses.len(), 14);
    assert_eq!(datos.meses[0].mes, "2023-01");
    assert_eq!(datos.meses[13].mes, "2024-02");

    let saldos = consultar_saldos_mensuales_filtrados(&repo, desde, hasta, None, hoy).unwrap();
    assert_eq!(saldos.cierres.len(), 14);

    // El informe de gastos sigue saliendo por defecto para el mes actual
    let gastos = consultar_gastos_por_categoria_filtrados(&repo, None, None, None, hoy).unwrap();
    assert_eq!(gastos.informe.desde, "2024-02-01");
    assert_eq!(gastos.informe.hasta, "2024-02-29");
    assert_eq!(gastos.limites_por_mes.len(), 1);
}

#[test]
fn graficas_con_tasas_faltantes() {
    use cuentas_claras_aplicacion::datos_graficas::{
        consultar_grafica_evolucion, consultar_grafica_gastos, consultar_grafica_patrimonio,
    };

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let euros = cuenta(&mut repo, "Euros graficas", "EUR");

    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "10.00",
        "2026-10-15",
        "Alimentación",
        "Comida",
    );
    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "5.00",
        "2026-10-20",
        "Alimentación",
        "Otra comida",
    );

    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.20",
        "2026-11-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "10.00",
        "2026-11-15",
        "Alimentación",
        "Noviembre",
    );

    let antes = repo.obtener_eventos().unwrap();
    let desde = Some("2026-10-01");
    let hasta = Some("2026-11-30");
    let hoy = dia_cierre("2026-11-30");
    let id = Some(euros.as_str());

    // Octubre tiene datos aunque no podamos sacarle el total
    let datos = consultar_grafica_patrimonio(&repo, desde, hasta, id, hoy).unwrap();

    assert_eq!(datos["sinDatos"], false);
    assert_eq!(datos["evolucion"][0]["mes"], "2026-10");
    assert!(datos["evolucion"][0]["valor"].is_null());
    assert_eq!(datos["evolucion"][0]["tasaFaltante"]["fecha"], "2026-10-31");

    // En Noviembre ya tenemos una tasa para poder valorar los 75 euros
    let valor = datos["saldoAlFinal"]["valor"].as_str().unwrap();

    assert_eq!(Decimal::from_str_exact(valor).unwrap(), Decimal::from(90));
    assert_eq!(datos["porCuenta"][0]["id"].as_str(), Some(euros.as_str()));
    assert_eq!(datos["porMoneda"][0]["tasa"]["fecha"], "2026-11-01");

    let datos = consultar_grafica_evolucion(&repo, desde, hasta, id, hoy).unwrap();

    assert_eq!(datos["sinDatos"], false);
    assert!(datos["totalGastos"].is_null());
    assert!(datos["meses"][0]["gastos"].is_null());
    assert_eq!(datos["meses"][0]["faltantes"].as_array().unwrap().len(), 2);

    let valor = datos["meses"][1]["gastos"].as_str().unwrap();

    assert_eq!(Decimal::from_str_exact(valor).unwrap(), Decimal::from(12));

    // Tambien deben salir las 2 tasas en el informe de gastos
    let datos = consultar_grafica_gastos(&repo, desde, hasta, id, hoy).unwrap();

    assert_eq!(datos["sinDatos"], false);
    assert!(datos["total"].is_null());
    assert_eq!(datos["faltantes"].as_array().unwrap().len(), 2);
    assert_eq!(datos["faltantesPorMes"][0]["mes"], "2026-10");

    // Revisar las graficas no cambia lo que ya tenemos guardado
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn graficas_sin_datos_y_con_montos_en_cero() {
    use cuentas_claras_aplicacion::datos_graficas::{
        consultar_grafica_evolucion, consultar_grafica_gastos, consultar_grafica_patrimonio,
    };

    let repo = RepoMemoria {
        eventos: Ok(Vec::new()),
        lecturas: Cell::new(0),
    };
    let desde = Some("2026-10-01");
    let hasta = Some("2026-10-31");
    let hoy = dia_cierre("2026-10-31");

    // Las 3 consultas leen el libro una vez c/u
    let patrimonio = consultar_grafica_patrimonio(&repo, desde, hasta, None, hoy).unwrap();
    let gastos = consultar_grafica_gastos(&repo, desde, hasta, None, hoy).unwrap();
    let evolucion = consultar_grafica_evolucion(&repo, desde, hasta, None, hoy).unwrap();

    assert_eq!(repo.lecturas.get(), 3);
    assert_eq!(patrimonio["sinDatos"], true);
    assert_eq!(gastos["sinDatos"], true);
    assert_eq!(evolucion["sinDatos"], true);

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Banco en cero", "USD");

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "100.00",
        "2026-10-15",
        "Alimentación",
        "Compra",
    );

    // Tenemos una cuenta con saldo 0, no una cuenta sin datos
    let patrimonio = consultar_grafica_patrimonio(&repo, desde, hasta, Some(&banco), hoy).unwrap();

    assert_eq!(patrimonio["sinDatos"], false);

    let valor = patrimonio["evolucion"][0]["valor"].as_str().unwrap();

    assert_eq!(Decimal::from_str_exact(valor).unwrap(), Decimal::ZERO);
    assert!(patrimonio["evolucion"][0]["tasaFaltante"].is_null());
}

#[test]
fn graficas_presupuestos_y_sus_monedas() {
    use cuentas_claras_aplicacion::datos_graficas::consultar_grafica_gastos;
    use cuentas_claras_aplicacion::presupuestos::definir_presupuesto;
    use cuentas_claras_aplicacion::tasas_monedas::ejecutar_cambiar_moneda_base;

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let euros = cuenta(&mut repo, "Euros grafica presupuesto", "EUR");

    let cat = crear_categoria_jerarquica(
        &mut repo,
        "Viaje grafica",
        "gasto",
        None,
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    let sub = crear_categoria_jerarquica(
        &mut repo,
        "Hotel grafica",
        "gasto",
        Some(&cat),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    definir_presupuesto(
        &mut repo,
        &cat,
        "100.00",
        "USD",
        Some(80),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.00",
        "2026-10-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    movimiento(
        &mut repo,
        &euros,
        "gasto",
        "85.00",
        "2026-10-15",
        &sub,
        "Hotel",
    );

    let desde = Some("2026-10-01");
    let hasta = Some("2026-10-31");
    let hoy = dia_cierre("2026-10-31");

    let datos = consultar_grafica_gastos(&repo, desde, hasta, None, hoy).unwrap();
    let fila = datos["categorias"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"].as_str() == Some(cat.as_str()))
        .unwrap();

    // El estado del presupuesto ya viene del dominio
    assert_eq!(fila["estadoPresupuesto"], "riesgo");

    let limite = fila["presupuesto"].as_str().unwrap();

    assert_eq!(Decimal::from_str_exact(limite).unwrap(), Decimal::from(100));
    assert_eq!(fila["subcategorias"][0]["id"].as_str(), Some(sub.as_str()));

    ejecutar_cambiar_moneda_base(&mut repo, "EUR", "prueba", &RELOJ, &GeneradorUuid).unwrap();

    let datos = consultar_grafica_gastos(&repo, desde, hasta, None, hoy).unwrap();
    let fila = datos["categorias"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"].as_str() == Some(cat.as_str()))
        .unwrap();

    // Ahora el limite queda en dolares y no lo dibujamos como euros
    assert!(fila["presupuesto"].is_null());
    assert_eq!(fila["detallePresupuesto"]["moneda"], "USD");
    assert_eq!(fila["estadoPresupuesto"], "riesgo");
    assert_eq!(datos["monedaBase"], "EUR");
}

#[test]
fn consultas_optimizadas_conservan_los_gastos_y_ajustes() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco prueba consultas", "USD");
    let euros = cuenta(&mut repo, "Euros prueba consultas", "EUR");

    let gasto = movimiento(
        &mut repo,
        &banco,
        "gasto",
        "20.00",
        "2026-10-15",
        "Alimentación",
        "Comida",
    );
    let ingreso = movimiento(
        &mut repo,
        &euros,
        "ingreso",
        "30.00",
        "2026-10-16",
        "Salario",
        "Pago",
    );

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "5.00",
        "2026-10-20",
        "Alimentación",
        "Otra comida",
    );

    // Corregimos el mismo gasto 2 veces y tambien un ingreso
    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &banco,
        &gasto,
        "15.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &banco,
        &gasto,
        "10.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &euros,
        &ingreso,
        "40.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let antes = repo.obtener_eventos().unwrap();
    let normal = reconstruir_datos_gastos(&antes).unwrap();
    let datos = consultar_datos_informes_locales(&repo).unwrap();

    // Comparamos los datos con la consulta que ya teniamos
    assert_eq!(
        serde_json::to_value(&normal).unwrap(),
        serde_json::to_value(&datos.datos_gastos).unwrap()
    );

    assert_eq!(datos.datos_gastos.gastos.len(), 2);
    assert_eq!(datos.datos_gastos.ajustes.len(), 2);

    // Probamos que el orden en que nos llega el libro no cambie el resultado
    let mut eventos = antes.clone();
    eventos.reverse();

    let otros = reconstruir_datos_informes(&eventos).unwrap();

    assert_eq!(datos.cuentas, otros.cuentas);
    assert_eq!(
        serde_json::to_value(&datos.datos_gastos).unwrap(),
        serde_json::to_value(&otros.datos_gastos).unwrap()
    );

    // Consultar los informes no modifica el libro
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
#[ignore]
fn rendimiento_informes_50000_movimientos() {
    use cuentas_claras_aplicacion::datos_graficas::{
        consultar_grafica_evolucion, consultar_grafica_gastos, consultar_grafica_patrimonio,
    };
    use rusqlite::{Connection, params};
    use std::time::{Duration, Instant};

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let inicio = RelojPrueba("2025-10-01T12:00:00Z");
    let registro = RelojPrueba("2027-01-02T12:00:00Z");

    let banco = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Banco rendimiento",
        "banco",
        "USD",
        "100.00",
        "prueba",
        &inicio,
        &GeneradorUuid,
    )
    .unwrap()
    .id()
    .to_string();

    let euros = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Euros rendimiento",
        "banco",
        "EUR",
        "100.00",
        "prueba",
        &inicio,
        &GeneradorUuid,
    )
    .unwrap()
    .id()
    .to_string();

    for mes in 1..=12 {
        let fecha = format!("2026-{mes:02}-01");

        ejecutar_registrar_tasa(
            &mut repo,
            "EUR",
            "USD",
            "1.20",
            &fecha,
            "manual",
            "prueba",
            &registro,
            &GeneradorUuid,
        )
        .unwrap();
    }

    // Llenamos una bd de prueba sin medir el tiempo de armar los datos
    let mut conn = Connection::open(dir.0.join("libro.sqlite")).unwrap();
    let tx = conn.transaction().unwrap();

    {
        let mut stmt = tx.prepare(
            "INSERT INTO eventos_libro (id, tipo, momento_registro, dispositivo_origen, datos_json)
             VALUES (?1, ?2, ?3, 'prueba', ?4)",
        ).unwrap();

        // Repartimos los movimientos entre las 2 cuentas y los 12 meses
        for i in 0..50_000 {
            let mes = (i / 4) % 12 + 1;

            let (cta, moneda) = if i % 4 < 2 {
                (&banco, "USD")
            } else {
                (&euros, "EUR")
            };

            let (tipo, monto, cat) = if i % 2 == 0 {
                (TipoMovimiento::Ingreso, 10, "Salario")
            } else {
                (TipoMovimiento::Gasto, 2, "Alimentación")
            };

            let d = DatosMovimientoRegistrado {
                movimiento_id: format!("mov-{i}"),
                cuenta_id: cta.clone(),
                categoria_id: Some(id_categoria_historica(cat, &tipo)),
                tipo,
                monto: Monto::nuevo(Decimal::from(monto), moneda).unwrap(),
                fecha: format!("2026-{mes:02}-15"),
                categoria: cat.into(),
                nota: None,
            };

            let momento = registro.ahora() + chrono::Duration::seconds(i as i64 + 1);

            stmt.execute(params![
                format!("ev-{i}"),
                "MovimientoRegistrado",
                momento.to_rfc3339(),
                serde_json::to_string(&d).unwrap()
            ])
            .unwrap();
        }

        // Corregimos 500 gastos de 2 dolares a 1 dolar
        for i in 0..500 {
            let d = DatosMovimientoCorregido {
                ajuste_id: format!("ajuste-{i}"),
                movimiento_original_id: format!("mov-{}", i * 4 + 1),
                cuenta_id: banco.clone(),
                monto_correcto: Monto::nuevo(Decimal::ONE, "USD").unwrap(),
                diferencia: Decimal::ONE,
                fecha: "2026-12-31".into(),
                nota: "Correccion de prueba".into(),
            };

            let momento = registro.ahora() + chrono::Duration::seconds(50_001 + i as i64);

            stmt.execute(params![
                format!("ev-ajuste-{i}"),
                "MovimientoCorregido",
                momento.to_rfc3339(),
                serde_json::to_string(&d).unwrap()
            ])
            .unwrap();
        }
    }

    tx.commit().unwrap();
    drop(conn);
    drop(repo);

    let repo = dir.abrir();

    let desde = Some("2026-01-01");
    let hasta = Some("2026-12-31");
    let hoy = dia_cierre("2026-12-31");

    // Medimos desde que se lee SQLite hasta que salen los datos de la grafica
    let inicio = Instant::now();
    let patrimonio = consultar_grafica_patrimonio(&repo, desde, hasta, None, hoy).unwrap();
    let tiempo_p = inicio.elapsed();

    let inicio = Instant::now();
    let gastos = consultar_grafica_gastos(&repo, desde, hasta, None, hoy).unwrap();
    let tiempo_g = inicio.elapsed();

    let inicio = Instant::now();
    let evolucion = consultar_grafica_evolucion(&repo, desde, hasta, None, hoy).unwrap();
    let tiempo_e = inicio.elapsed();

    // Chequeamos los montos para no ganar tiempo a costa de sacar mal los datos
    assert_eq!(patrimonio["evolucion"].as_array().unwrap().len(), 12);
    assert_eq!(evolucion["meses"].as_array().unwrap().len(), 12);

    assert_eq!(
        Decimal::from_str_exact(patrimonio["saldoAlFinal"]["valor"].as_str().unwrap()).unwrap(),
        Decimal::from(220720)
    );

    assert_eq!(
        Decimal::from_str_exact(gastos["total"].as_str().unwrap()).unwrap(),
        Decimal::from(54500)
    );

    assert_eq!(
        Decimal::from_str_exact(evolucion["totalIngresos"].as_str().unwrap()).unwrap(),
        Decimal::from(275000)
    );

    assert_eq!(
        Decimal::from_str_exact(evolucion["totalGastos"].as_str().unwrap()).unwrap(),
        Decimal::from(54500)
    );

    assert_eq!(
        Decimal::from_str_exact(evolucion["totalNeto"].as_str().unwrap()).unwrap(),
        Decimal::from(220500)
    );

    for (nombre, tiempo) in [
        ("Patrimonio", tiempo_p),
        ("Gastos", tiempo_g),
        ("Evolucion", tiempo_e),
    ] {
        println!("{nombre}: {tiempo:?}");

        assert!(tiempo < Duration::from_secs(1), "{nombre} tardo {tiempo:?}");
    }
}

#[test]
fn informes_sin_servidor_con_datos_guardados() {
    use cuentas_claras_aplicacion::datos_graficas::{
        consultar_grafica_evolucion, consultar_grafica_gastos, consultar_grafica_patrimonio,
    };

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Banco sin conexion", "USD");
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "30.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "10.00",
        "2026-10-20",
        "Alimentación",
        "Comida",
    );

    // Simulamos una parte de grupo que ya nos habia llegado
    let usuario = uuid::Uuid::new_v4().to_string();
    let mut grupos = repo.para_usuario(&usuario).unwrap();
    grupos.guardar_moneda_grupo("viaje", "USD").unwrap();
    grupos
        .elegir_cuenta_grupo_verificada("viaje", &banco)
        .unwrap();

    let parte = EventoCambioRecibido {
        id: "parte-recibida".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "viaje".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: "gasto-recibido".into(),
        concepto: "Cena".into(),
        fecha: "2026-10-25".into(),
        moneda: "USD".into(),
        monto_parte: "7.25".into(),
        incluye_centimos_redondeo: false,
    };
    assert_eq!(
        grupos.aplicar_lote_cambios(1, vec![parte.clone()]).unwrap(),
        1
    );

    // Esta otra parte aun no tiene cuenta y queda pendiente
    let mut pendiente = parte;
    pendiente.id = "parte-pendiente".into();
    pendiente.cursor = 2;
    pendiente.grupo_id = "otro-grupo".into();
    pendiente.gasto_id = "otro-gasto".into();
    pendiente.monto_parte = "20.00".into();
    assert_eq!(grupos.aplicar_lote_cambios(2, vec![pendiente]).unwrap(), 0);

    // Tambien dejamos un gasto que aun no se ha enviado
    grupos
        .encolar_gasto("gasto-en-cola", "viaje", "Taxi", "40.00", "{}")
        .unwrap();
    let cola = serde_json::to_value(grupos.listar_cola_gastos().unwrap()).unwrap();
    let pendientes = serde_json::to_value(grupos.listar_pendientes_aplicar().unwrap()).unwrap();
    let cursor = grupos.obtener_cursor_sincronizacion().unwrap();
    assert_eq!(cola.as_array().unwrap().len(), 1);
    assert_eq!(pendientes.as_array().unwrap().len(), 1);
    assert_eq!(cursor, 2);

    let desde = Some("2026-10-01");
    let hasta = Some("2026-10-31");
    let hoy = dia_cierre("2026-10-31");
    let id = Some(banco.as_str());
    let eventos = repo.obtener_eventos().unwrap();

    let patrimonio = consultar_grafica_patrimonio(&grupos, desde, hasta, id, hoy).unwrap();
    let gastos = consultar_grafica_gastos(&grupos, desde, hasta, id, hoy).unwrap();
    let evolucion = consultar_grafica_evolucion(&grupos, desde, hasta, id, hoy).unwrap();

    // Volvemos a abrir el libro sin los datos de la sesion
    drop(grupos);
    drop(repo);
    let mut repo = dir.abrir();
    assert_eq!(
        consultar_grafica_patrimonio(&repo, desde, hasta, id, hoy).unwrap(),
        patrimonio
    );
    assert_eq!(
        consultar_grafica_gastos(&repo, desde, hasta, id, hoy).unwrap(),
        gastos
    );
    assert_eq!(
        consultar_grafica_evolucion(&repo, desde, hasta, id, hoy).unwrap(),
        evolucion
    );
    assert_eq!(repo.obtener_eventos().unwrap(), eventos);

    // Solo contamos lo que ya esta aplicado al libro
    let saldo = patrimonio["saldoAlFinal"]["valor"].as_str().unwrap();
    let total = gastos["total"].as_str().unwrap();
    let neto = evolucion["totalNeto"].as_str().unwrap();
    assert_eq!(
        Decimal::from_str_exact(saldo).unwrap(),
        Decimal::new(11275, 2)
    );
    assert_eq!(
        Decimal::from_str_exact(total).unwrap(),
        Decimal::new(1725, 2)
    );
    assert_eq!(
        Decimal::from_str_exact(neto).unwrap(),
        Decimal::new(1275, 2)
    );

    // Podemos guardar otro gasto y ver el cambio sin sincronizar
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "2.75",
        "2026-10-30",
        "Alimentación",
        "Compra local",
    );
    let patrimonio = consultar_grafica_patrimonio(&repo, desde, hasta, id, hoy).unwrap();
    let gastos = consultar_grafica_gastos(&repo, desde, hasta, id, hoy).unwrap();
    let evolucion = consultar_grafica_evolucion(&repo, desde, hasta, id, hoy).unwrap();

    let saldo = patrimonio["saldoAlFinal"]["valor"].as_str().unwrap();
    let total = gastos["total"].as_str().unwrap();
    let neto = evolucion["totalNeto"].as_str().unwrap();
    assert_eq!(Decimal::from_str_exact(saldo).unwrap(), Decimal::from(110));
    assert_eq!(Decimal::from_str_exact(total).unwrap(), Decimal::from(20));
    assert_eq!(Decimal::from_str_exact(neto).unwrap(), Decimal::from(10));

    // Los informes no deben mandar ni quitar nada de la cola
    let grupos = repo.para_usuario(&usuario).unwrap();
    assert_eq!(
        serde_json::to_value(grupos.listar_cola_gastos().unwrap()).unwrap(),
        cola
    );
    assert_eq!(
        serde_json::to_value(grupos.listar_pendientes_aplicar().unwrap()).unwrap(),
        pendientes
    );
    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), cursor);
}

#[test]
fn informes_sin_servidor_error_de_lectura_local() {
    use cuentas_claras_aplicacion::datos_graficas::{
        consultar_grafica_evolucion, consultar_grafica_gastos, consultar_grafica_patrimonio,
    };
    use rusqlite::Connection;

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    cuenta(&mut repo, "Banco prueba lectura", "USD");

    // Provocamos un error de lectura solo en esta bd temporal
    let conn = Connection::open(dir.0.join("libro.sqlite")).unwrap();
    conn.execute("DROP TABLE eventos_libro", []).unwrap();
    drop(conn);

    let hoy = dia_cierre("2026-10-31");
    let patrimonio = consultar_grafica_patrimonio(&repo, None, None, None, hoy);
    let gastos = consultar_grafica_gastos(&repo, None, None, None, hoy);
    let evolucion = consultar_grafica_evolucion(&repo, None, None, None, hoy);

    // No mostramos el libro como vacio si no pudimos leerlo
    for resp in [patrimonio, gastos, evolucion] {
        assert_eq!(resp.unwrap_err().campo, "almacenamiento");
    }
}

fn graficas_respaldo(
    repo: &impl RepositorioEventos,
    desde: &str,
    hasta: &str,
    cuenta_id: Option<&str>,
) -> [Value; 3] {
    use cuentas_claras_aplicacion::datos_graficas::{
        consultar_grafica_evolucion, consultar_grafica_gastos, consultar_grafica_patrimonio,
    };

    let hoy = dia_cierre(hasta);
    let patrimonio =
        consultar_grafica_patrimonio(repo, Some(desde), Some(hasta), cuenta_id, hoy).unwrap();
    let gastos = consultar_grafica_gastos(repo, Some(desde), Some(hasta), cuenta_id, hoy).unwrap();
    let evolucion =
        consultar_grafica_evolucion(repo, Some(desde), Some(hasta), cuenta_id, hoy).unwrap();

    [patrimonio, gastos, evolucion]
}

#[test]
#[ignore = "Necesita Node para generar los respaldos"]
fn importar_respaldo_anual_y_consultar_informes() {
    use crate::respaldo::{importar_desde_archivo, parsear_eventos_ndjson};
    use std::process::Command;

    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let script = base
        .ancestors()
        .map(|p| p.join("tools/generar_respaldo_informes.mjs"))
        .find(|p| p.is_file())
        .unwrap();

    let desde = "2025-12-01";
    let hasta = "2026-11-30";

    for sin_tasa in [false, true] {
        let dir = LibroPrueba::nuevo();
        let ruta = dir.0.join("respaldo.ndjson");

        // Armamos los archivos del punto anterior en una carpeta de prueba
        let mut cmd = Command::new("node");
        cmd.arg(&script).arg(&ruta);

        if sin_tasa {
            cmd.arg("sin-tasa");
        }

        let salida = cmd.output().expect("No se pudo ejecutar Node");
        assert!(
            salida.status.success(),
            "{}",
            String::from_utf8_lossy(&salida.stderr)
        );

        let texto = std::fs::read_to_string(&ruta).unwrap();
        let (enc, eventos) = parsear_eventos_ndjson(&texto).unwrap();
        let cantidad = if sin_tasa { 81 } else { 82 };

        assert_eq!(enc.cantidad_eventos, cantidad);
        assert_eq!(eventos.len(), cantidad);

        // Vemos los datos del archivo antes de meterlos en SQLite
        let memoria = RepoMemoria {
            eventos: Ok(eventos.clone()),
            lecturas: Cell::new(0),
        };
        let antes = graficas_respaldo(&memoria, desde, hasta, None);
        let fijaciones = fijaciones_faltantes(&eventos).unwrap();

        let mut repo = dir.abrir();
        let resp = importar_desde_archivo(&mut repo, &ruta, None).unwrap();

        assert_eq!(resp.nuevos, cantidad);
        assert_eq!(resp.ya_existian, 0);
        assert!(resp.rechazados.is_empty());

        let guardados = repo.obtener_eventos().unwrap();
        assert_eq!(guardados.len(), cantidad + fijaciones.len());

        for ev in eventos.iter().chain(fijaciones.iter()) {
            assert!(guardados.iter().any(|e| eventos_equivalentes(e, ev)));
        }

        assert!(fijaciones_faltantes(&guardados).unwrap().is_empty());

        // Comparamos los 3 informes con los datos que teniamos de antes
        drop(repo);
        let mut repo = dir.abrir();
        let despues = graficas_respaldo(&repo, desde, hasta, None);

        assert_eq!(despues, antes);

        let patrimonio = &despues[0];
        let gastos = &despues[1];
        let evolucion = &despues[2];

        assert_eq!(patrimonio["evolucion"].as_array().unwrap().len(), 12);
        assert_eq!(evolucion["meses"].as_array().unwrap().len(), 12);
        assert_eq!(gastos["limitesPorMes"].as_array().unwrap().len(), 12);
        assert_eq!(patrimonio["porCuenta"].as_array().unwrap().len(), 3);
        assert_eq!(
            Decimal::from_str_exact(patrimonio["saldoAlFinal"]["valor"].as_str().unwrap()).unwrap(),
            Decimal::new(350225, 2)
        );

        // Con el segundo archivo debe seguir faltando la tasa de Diciembre
        if sin_tasa {
            assert!(patrimonio["evolucion"][0]["valor"].is_null());
            assert_eq!(patrimonio["evolucion"][0]["tasaFaltante"]["origen"], "EUR");
            assert_eq!(patrimonio["evolucion"][0]["tasaFaltante"]["destino"], "USD");
            assert_eq!(
                patrimonio["evolucion"][0]["tasaFaltante"]["fecha"],
                "2025-12-31"
            );
            assert!(evolucion["meses"][0]["neto"].is_null());
            assert!(evolucion["totalNeto"].is_null());
            assert!(gastos["total"].is_null());
            assert_eq!(gastos["faltantesPorMes"][0]["mes"], "2025-12");
            assert_eq!(gastos["faltantes"][0]["origen"], "EUR");
            assert!(!patrimonio["evolucion"][1]["valor"].is_null());
        } else {
            assert!(gastos["faltantes"].as_array().unwrap().is_empty());
            assert_eq!(
                Decimal::from_str_exact(gastos["total"].as_str().unwrap()).unwrap(),
                Decimal::new(161225, 2)
            );
            assert_eq!(
                Decimal::from_str_exact(evolucion["totalIngresos"].as_str().unwrap()).unwrap(),
                Decimal::from(4725)
            );
            assert_eq!(
                Decimal::from_str_exact(evolucion["totalGastos"].as_str().unwrap()).unwrap(),
                Decimal::new(161225, 2)
            );
            assert_eq!(
                Decimal::from_str_exact(evolucion["totalNeto"].as_str().unwrap()).unwrap(),
                Decimal::new(311275, 2)
            );
        }

        // Revisamos tambien los filtros y presupuestos de un mes
        for cta in patrimonio["porCuenta"].as_array().unwrap() {
            let id = cta["id"].as_str().unwrap();

            assert_eq!(
                graficas_respaldo(&repo, desde, hasta, Some(id)),
                graficas_respaldo(&memoria, desde, hasta, Some(id))
            );
        }

        assert_eq!(
            graficas_respaldo(&repo, "2026-02-01", "2026-02-28", None),
            graficas_respaldo(&memoria, "2026-02-01", "2026-02-28", None)
        );

        // Importar otra vez el mismo archivo no debe cambiar nada
        let resp = importar_desde_archivo(&mut repo, &ruta, None).unwrap();

        assert_eq!(resp.nuevos, 0);
        assert_eq!(resp.ya_existian, cantidad);
        assert!(resp.rechazados.is_empty());
        assert_eq!(repo.obtener_eventos().unwrap(), guardados);
        assert_eq!(graficas_respaldo(&repo, desde, hasta, None), despues);
    }
}

#[test]
fn importar_respaldo_cifrado_con_valoraciones_y_datos_locales() {
    use crate::respaldo::{
        CifradorArgon2AesGcm, ParametrosKdf, exportar_bytes_con_cifrador_y_reloj,
        importar_bytes_con_cifrador,
    };

    let dir = LibroPrueba::nuevo();
    let mut origen = dir.abrir();
    let euros = cuenta(&mut origen, "Euros respaldo", "EUR");

    let tasa = ejecutar_registrar_tasa(
        &mut origen,
        "EUR",
        "USD",
        "1.20",
        "2026-10-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    movimiento(
        &mut origen,
        &euros,
        "ingreso",
        "100.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );
    let gasto = movimiento(
        &mut origen,
        &euros,
        "gasto",
        "20.00",
        "2026-10-20",
        "Alimentación",
        "Comida",
    );

    ejecutar_corregir_movimiento_con_puertos(
        &mut origen,
        &euros,
        &gasto,
        "15.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    // Cambiamos la tasa despues de guardar los movimientos
    ejecutar_registrar_tasa(
        &mut origen,
        "EUR",
        "USD",
        "1.30",
        "2026-10-10",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_eliminar_tasa(&mut origen, &tasa.id, "prueba", &RELOJ, &GeneradorUuid).unwrap();

    let desde = "2026-10-01";
    let hasta = "2026-10-31";
    let antes = graficas_respaldo(&origen, desde, hasta, Some(&euros));
    let eventos = origen.obtener_eventos().unwrap();

    // Exportamos con el cifrador que ya usa la app
    let frase = "respaldo de prueba 14";
    let cifrador = CifradorArgon2AesGcm::con_parametros(ParametrosKdf::para_pruebas());

    let (bytes, cantidad, _) = exportar_bytes_con_cifrador_y_reloj(
        &origen,
        true,
        Some(frase),
        Some(frase),
        &cifrador,
        &RELOJ,
    )
    .unwrap();

    assert_eq!(cantidad, eventos.len());
    assert_eq!(origen.obtener_eventos().unwrap(), eventos);

    let dir_destino = LibroPrueba::nuevo();
    let mut destino = dir_destino.abrir();
    let local = cuenta(&mut destino, "Cuenta local respaldo", "USD");

    movimiento(
        &mut destino,
        &local,
        "ingreso",
        "10.00",
        "2026-10-15",
        "Salario",
        "Pago local",
    );

    let locales = destino.obtener_eventos().unwrap();
    let local_antes = graficas_respaldo(&destino, desde, hasta, Some(&local));

    // Si la clave esta mal o el archivo esta dañado no cambia el libro
    assert!(
        importar_bytes_con_cifrador(
            &mut destino,
            &bytes,
            Some("clave incorrecta 123"),
            &cifrador
        )
        .is_err()
    );
    assert!(
        importar_bytes_con_cifrador(
            &mut destino,
            &bytes[..bytes.len() - 1],
            Some(frase),
            &cifrador
        )
        .is_err()
    );
    assert_eq!(destino.obtener_eventos().unwrap(), locales);
    assert_eq!(
        graficas_respaldo(&destino, desde, hasta, Some(&local)),
        local_antes
    );

    let resp = importar_bytes_con_cifrador(&mut destino, &bytes, Some(frase), &cifrador).unwrap();

    assert_eq!(resp.nuevos, cantidad);
    assert!(resp.rechazados.is_empty());

    // Al unir los libros pueden salir valoraciones para los movimientos locales
    let mut juntos = locales.clone();
    juntos.extend(eventos.iter().cloned());
    let nuevas = fijaciones_faltantes(&juntos).unwrap();
    juntos.extend(nuevas);

    let guardados = destino.obtener_eventos().unwrap();

    assert_eq!(guardados.len(), juntos.len());

    for ev in &juntos {
        assert!(guardados.iter().any(|e| eventos_equivalentes(e, ev)));
    }

    drop(destino);
    let mut destino = dir_destino.abrir();

    // Deben quedar iguales tanto los datos importados como los locales
    assert_eq!(
        graficas_respaldo(&destino, desde, hasta, Some(&euros)),
        antes
    );
    assert_eq!(
        graficas_respaldo(&destino, desde, hasta, Some(&local)),
        local_antes
    );

    let todo = graficas_respaldo(&destino, desde, hasta, None);

    // Los movimientos usan la tasa vieja y el patrimonio usa la del cierre
    assert_eq!(
        Decimal::from_str_exact(todo[2]["totalIngresos"].as_str().unwrap()).unwrap(),
        Decimal::from(130)
    );
    assert_eq!(
        Decimal::from_str_exact(todo[1]["total"].as_str().unwrap()).unwrap(),
        Decimal::from(18)
    );
    assert_eq!(
        Decimal::from_str_exact(todo[2]["totalNeto"].as_str().unwrap()).unwrap(),
        Decimal::from(112)
    );
    assert_eq!(
        Decimal::from_str_exact(todo[0]["saldoAlFinal"]["valor"].as_str().unwrap()).unwrap(),
        Decimal::from(344)
    );

    let resp = importar_bytes_con_cifrador(&mut destino, &bytes, Some(frase), &cifrador).unwrap();

    assert_eq!(resp.nuevos, 0);
    assert_eq!(resp.ya_existian, cantidad);
    assert!(resp.rechazados.is_empty());
    assert_eq!(destino.obtener_eventos().unwrap(), guardados);
    assert_eq!(graficas_respaldo(&destino, desde, hasta, None), todo);
}

#[test]
fn actualizar_libro_anterior_con_valoraciones() {
    use rusqlite::{Connection, params};

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let euros = cuenta(&mut repo, "Euros version anterior", "EUR");

    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.20",
        "2026-10-01",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    movimiento(
        &mut repo,
        &euros,
        "ingreso",
        "100.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );
    let gasto = movimiento(
        &mut repo,
        &euros,
        "gasto",
        "20.00",
        "2026-10-20",
        "Alimentación",
        "Comida",
    );

    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &euros,
        &gasto,
        "15.00",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    ejecutar_registrar_tasa(
        &mut repo,
        "EUR",
        "USD",
        "1.30",
        "2026-10-10",
        "manual",
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let desde = "2026-10-01";
    let hasta = "2026-10-31";
    let antes = graficas_respaldo(&repo, desde, hasta, None);
    let completos = repo.obtener_eventos().unwrap();
    let dispositivo = repo.dispositivo_id().unwrap();

    // Dejamos los eventos que podia guardar la version anterior
    let mut viejos = Vec::new();

    for ev in &completos {
        if ev.tipo != "ValoracionIngresoFijada" {
            viejos.push(ev.clone());
        }
    }

    let nuevas = fijaciones_faltantes(&viejos).unwrap();

    assert_eq!(nuevas.len(), 1);
    assert_eq!(nuevas[0].tipo, "ValoracionIngresoFijada");
    assert!(completos.contains(&nuevas[0]));

    // Armamos una bd anterior sin las tablas que no necesitamos para esta prueba
    let dir_viejo = LibroPrueba::nuevo();
    let ruta = dir_viejo.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    conn.execute_batch(
        "CREATE TABLE eventos_libro (
            id TEXT PRIMARY KEY, tipo TEXT NOT NULL, momento_registro TEXT NOT NULL,
            dispositivo_origen TEXT NOT NULL, datos_json TEXT NOT NULL
         );
         CREATE TABLE config_local (clave TEXT PRIMARY KEY, valor TEXT NOT NULL);",
    )
    .unwrap();

    conn.execute(
        "INSERT INTO config_local VALUES ('dispositivo_id', ?1)",
        [&dispositivo],
    )
    .unwrap();

    for ev in &viejos {
        conn.execute(
            "INSERT INTO eventos_libro VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                ev.id,
                ev.tipo,
                ev.momento_registro.to_rfc3339(),
                ev.dispositivo_origen,
                ev.datos_json
            ],
        )
        .unwrap();
    }

    drop(conn);

    let repo = dir_viejo.abrir();
    let guardados = repo.obtener_eventos().unwrap();

    assert_eq!(guardados.len(), viejos.len() + nuevas.len());
    assert_eq!(&guardados[..viejos.len()], viejos.as_slice());
    assert_eq!(&guardados[viejos.len()..], nuevas.as_slice());
    assert_eq!(repo.dispositivo_id().unwrap(), dispositivo);
    assert_eq!(graficas_respaldo(&repo, desde, hasta, None), antes);

    assert_eq!(
        Decimal::from_str_exact(antes[0]["saldoAlFinal"]["valor"].as_str().unwrap()).unwrap(),
        Decimal::from(234)
    );
    assert_eq!(
        Decimal::from_str_exact(antes[1]["total"].as_str().unwrap()).unwrap(),
        Decimal::from(18)
    );
    assert_eq!(
        Decimal::from_str_exact(antes[2]["totalIngresos"].as_str().unwrap()).unwrap(),
        Decimal::from(120)
    );
    assert_eq!(
        Decimal::from_str_exact(antes[2]["totalNeto"].as_str().unwrap()).unwrap(),
        Decimal::from(102)
    );

    // Si abrimos de nuevo no deben salir mas valoraciones
    drop(repo);
    let repo = dir_viejo.abrir();

    assert_eq!(repo.obtener_eventos().unwrap(), guardados);
    assert_eq!(graficas_respaldo(&repo, desde, hasta, None), antes);
    assert!(fijaciones_faltantes(&guardados).unwrap().is_empty());
}

#[test]
fn actualizar_sin_perder_datos_de_sincronizacion() {
    use crate::sqlite_repo::migrar_libro_anterior;
    use rusqlite::Connection;

    let dir = LibroPrueba::nuevo();
    let anterior = dir.0.join("com.tauri.dev/cuentas_claras.sqlite");
    let nueva = dir
        .0
        .join("com.compupapis.cuentasclaras/cuentas_claras.sqlite");
    let mut repo = RepositorioSqlite::inicializar(anterior.clone()).unwrap();
    let wal = Connection::open(&anterior).unwrap();

    wal.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
        .unwrap();

    let banco = cuenta(&mut repo, "Banco actualizacion", "USD");
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "20.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );

    let dispositivo = repo.dispositivo_id().unwrap();
    let usuario = uuid::Uuid::new_v4().to_string();
    let mut grupos = repo.para_usuario(&usuario).unwrap();

    // Guardamos datos de grupo que aun no se han sincronizado
    grupos.guardar_moneda_grupo("viaje", "USD").unwrap();
    grupos
        .elegir_cuenta_grupo_verificada("viaje", &banco)
        .unwrap();
    grupos
        .encolar_gasto("gasto-actualizacion", "viaje", "Taxi", "15.00", "{}")
        .unwrap();

    let parte = EventoCambioRecibido {
        id: "parte-actualizacion".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "otro-grupo".into(),
        grupo_nombre: "Otro grupo".into(),
        gasto_id: "otro-gasto".into(),
        concepto: "Cena".into(),
        fecha: "2026-10-25".into(),
        moneda: "USD".into(),
        monto_parte: "7.25".into(),
        incluye_centimos_redondeo: false,
    };

    assert_eq!(grupos.aplicar_lote_cambios(1, vec![parte]).unwrap(), 0);

    let cola = serde_json::to_value(grupos.listar_cola_gastos().unwrap()).unwrap();
    let pendientes = serde_json::to_value(grupos.listar_pendientes_aplicar().unwrap()).unwrap();
    let cursor = grupos.obtener_cursor_sincronizacion().unwrap();

    assert_eq!(cursor, 1);

    // Dejamos tambien las marcas de la sincronizacion personal
    let eventos = repo.obtener_eventos().unwrap();
    let ids = vec![eventos[0].id.clone()];
    let lotes = vec!["lote-prueba".to_string()];

    repo.confirmar_publicacion_sync("destino-prueba", &lotes, &ids, "2026-12-01T12:00:00Z")
        .unwrap();

    let enviados = repo.eventos_enviados_destino("destino-prueba").unwrap();
    let leidos = repo.lotes_leidos_destino("destino-prueba").unwrap();

    let desde = "2026-10-01";
    let hasta = "2026-10-31";
    let antes = graficas_respaldo(&repo, desde, hasta, None);

    // Pasamos el libro a la nueva carpeta y vemos que siga todo ahi
    migrar_libro_anterior(&anterior, &nueva).unwrap();

    let mut destino = RepositorioSqlite::inicializar(nueva.clone()).unwrap();

    assert_eq!(destino.obtener_eventos().unwrap(), eventos);
    assert_eq!(destino.dispositivo_id().unwrap(), dispositivo);
    assert_eq!(graficas_respaldo(&destino, desde, hasta, None), antes);
    assert_eq!(
        destino.eventos_enviados_destino("destino-prueba").unwrap(),
        enviados
    );
    assert_eq!(
        destino.lotes_leidos_destino("destino-prueba").unwrap(),
        leidos
    );

    let grupos_nuevos = destino.para_usuario(&usuario).unwrap();

    assert_eq!(
        grupos_nuevos
            .obtener_cuenta_grupo("viaje")
            .unwrap()
            .as_deref(),
        Some(banco.as_str())
    );
    assert_eq!(
        grupos_nuevos
            .obtener_moneda_grupo("viaje")
            .unwrap()
            .as_deref(),
        Some("USD")
    );
    assert_eq!(
        serde_json::to_value(grupos_nuevos.listar_cola_gastos().unwrap()).unwrap(),
        cola
    );
    assert_eq!(
        serde_json::to_value(grupos_nuevos.listar_pendientes_aplicar().unwrap()).unwrap(),
        pendientes
    );
    assert_eq!(
        grupos_nuevos.obtener_cursor_sincronizacion().unwrap(),
        cursor
    );

    // Una segunda migracion no debe tapar lo que guardamos en la nueva bd
    movimiento(
        &mut destino,
        &banco,
        "gasto",
        "5.00",
        "2026-10-28",
        "Alimentación",
        "Compra nueva",
    );

    let guardados = destino.obtener_eventos().unwrap();

    migrar_libro_anterior(&anterior, &nueva).unwrap();

    assert_eq!(destino.obtener_eventos().unwrap(), guardados);
    assert_eq!(repo.obtener_eventos().unwrap(), eventos);

    let despues = graficas_respaldo(&destino, desde, hasta, None);

    assert_eq!(
        Decimal::from_str_exact(despues[0]["saldoAlFinal"]["valor"].as_str().unwrap()).unwrap(),
        Decimal::from(115)
    );
}

#[test]
fn actualizar_bd_no_deja_cambios_a_medias() {
    use rusqlite::Connection;

    let dir = LibroPrueba::nuevo();
    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Simulamos una bd vieja que tiene una fecha que no podemos leer
    conn.execute_batch(
        "CREATE TABLE eventos_libro (
            id TEXT PRIMARY KEY, tipo TEXT NOT NULL, momento_registro TEXT NOT NULL,
            dispositivo_origen TEXT NOT NULL, datos_json TEXT NOT NULL
         );
         INSERT INTO eventos_libro VALUES ('evento-prueba', 'CuentaCreada', 'fecha mala', 'prueba', '{}');",
    ).unwrap();

    drop(conn);

    assert!(RepositorioSqlite::inicializar(ruta.clone()).is_err());

    let conn = Connection::open(&ruta).unwrap();

    // Si falla la lectura no deben quedar tablas nuevas ni cambiar el evento
    let cant: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
            [],
            |fila| fila.get(0),
        )
        .unwrap();

    assert_eq!(cant, 1);

    let fecha: String = conn
        .query_row(
            "SELECT momento_registro FROM eventos_libro WHERE id = 'evento-prueba'",
            [],
            |fila| fila.get(0),
        )
        .unwrap();

    assert_eq!(fecha, "fecha mala");
}

#[test]
fn presupuesto_del_mes_hasta_hoy() {
    use cuentas_claras_aplicacion::datos_graficas::consultar_grafica_gastos;
    use cuentas_claras_aplicacion::presupuestos::definir_presupuesto;

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let banco = cuenta(&mut repo, "Banco presupuesto actual", "USD");

    let cat = crear_categoria_jerarquica(
        &mut repo,
        "Compras prueba",
        "gasto",
        None,
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    definir_presupuesto(
        &mut repo,
        &cat,
        "100.00",
        "USD",
        Some(80),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();

    // Dejamos un gasto antes y despues de la fecha que vamos a revisar
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "85.00",
        "2026-10-10",
        &cat,
        "Compra 1",
    );
    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "30.00",
        "2026-10-20",
        &cat,
        "Compra 2",
    );

    let hoy = dia_cierre("2026-10-15");
    let datos = consultar_grafica_gastos(&repo, None, None, None, hoy).unwrap();

    let fila = datos["categorias"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"].as_str() == Some(cat.as_str()))
        .unwrap();

    // A mitad de mes ya podemos ver el limite y el avance
    assert_eq!(datos["hasta"], "2026-10-15");
    assert_eq!(datos["presupuestosAplicables"], true);
    assert_eq!(
        Decimal::from_str_exact(fila["total"].as_str().unwrap()).unwrap(),
        Decimal::from(85)
    );
    assert_eq!(
        Decimal::from_str_exact(fila["presupuesto"].as_str().unwrap()).unwrap(),
        Decimal::from(100)
    );
    assert_eq!(fila["estadoPresupuesto"], "riesgo");

    // El mismo rango con una sola cuenta no usa el presupuesto mensual
    let datos = consultar_grafica_gastos(&repo, None, None, Some(&banco), hoy).unwrap();

    assert_eq!(datos["presupuestosAplicables"], false);

    // Al revisar un pedazo de un mes anterior tampoco lo comparamos
    let datos = consultar_grafica_gastos(
        &repo,
        Some("2026-10-01"),
        Some("2026-10-15"),
        None,
        dia_cierre("2026-11-01"),
    )
    .unwrap();

    assert_eq!(datos["presupuestosAplicables"], false);

    // Ya al cerrar Octubre se cuentan las 2 compras
    let datos =
        consultar_grafica_gastos(&repo, None, None, None, dia_cierre("2026-10-31")).unwrap();

    let fila = datos["categorias"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"].as_str() == Some(cat.as_str()))
        .unwrap();

    assert_eq!(fila["estadoPresupuesto"], "excedido");
    assert_eq!(
        Decimal::from_str_exact(fila["total"].as_str().unwrap()).unwrap(),
        Decimal::from(115)
    );
}

#[test]
fn libro_anterior_y_tasas_con_vigencia() {
    use crate::respaldo::{exportar_a_archivo, importar_desde_archivo};
    use cuentas_claras_aplicacion::tasas_monedas::registrar_tasa_desde_entrada;

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let cta = cuenta(&mut repo, "Euros", "EUR");
    let id = uuid::Uuid::new_v4().to_string();

    // Armamos una tasa como las que se guardaban antes
    let vieja = EventoLibro {
        id: id.clone(),
        tipo: "TasaRegistrada".into(),
        momento_registro: INICIO.ahora(),
        dispositivo_origen: "prueba".into(),
        datos_json: json!({
            "id": id,
            "origen": "EUR",
            "destino": "USD",
            "valor": "1.20",
            "fecha": "2026-10-01",
            "fuente": "manual"
        })
        .to_string(),
    };

    repo.guardar_evento_local(&vieja).unwrap();

    let t = ejecutar_listar_tasas(&repo).unwrap().remove(0);

    assert_eq!(t.vigente_hasta, None);

    assert_eq!(
        serde_json::to_value(&t).unwrap(),
        serde_json::from_str::<Value>(&vieja.datos_json).unwrap()
    );

    let gasto = movimiento(
        &mut repo,
        &cta,
        "gasto",
        "20.00",
        "2026-10-20",
        "Alimentación",
        "Comida",
    );

    let anteriores = repo.obtener_eventos().unwrap();

    // Chequeamos que una fecha final invalida no cambie el libro
    for fin in ["2026-10-09", "2026-02-30"] {
        let entrada = serde_json::from_value(json!({
            "origen": "EUR",
            "destino": "USD",
            "valor": "1.40",
            "vigenteDesde": "2026-10-10",
            "vigenteHasta": fin,
            "fuente": "manual"
        }))
        .unwrap();

        let err =
            registrar_tasa_desde_entrada(&mut repo, entrada, "prueba", &RELOJ, &GeneradorUuid)
                .unwrap_err();

        assert_eq!(err.campo, "vigenteHasta");
        assert_eq!(repo.obtener_eventos().unwrap(), anteriores);
    }

    // Registramos una tasa que nada mas sirve para una parte de Octubre
    let entrada = serde_json::from_value(json!({
        "origen": "EUR",
        "destino": "USD",
        "valor": "1.40",
        "fecha": "2026-10-10",
        "vigenteDesde": "2026-10-10",
        "vigenteHasta": "2026-10-31",
        "fuente": "manual"
    }))
    .unwrap();

    let nueva =
        registrar_tasa_desde_entrada(&mut repo, entrada, "prueba", &RELOJ, &GeneradorUuid).unwrap();

    assert_eq!(nueva.vigente_hasta.as_deref(), Some("2026-10-31"));

    // Cerramos y volvemos a abrir la bd
    drop(repo);

    let repo = dir.abrir();
    let eventos = repo.obtener_eventos().unwrap();

    for ev in &anteriores {
        assert!(eventos.iter().any(|e| e == ev));
    }

    let tasas = ejecutar_listar_tasas(&repo).unwrap();

    let resp = buscar_tasa_aplicable("EUR", "USD", dia_cierre("2026-10-31"), &tasas).unwrap();

    assert_eq!(resp.tasa.unwrap().id, nueva.id);

    let resp = buscar_tasa_aplicable("EUR", "USD", dia_cierre("2026-11-01"), &tasas).unwrap();

    assert_eq!(resp.tasa.unwrap().id, vieja.id);

    // El gasto sigue valorado con la tasa que tenia antes
    let datos = consultar_datos_informes_locales(&repo).unwrap();
    let gastos = &datos.datos_gastos;

    let g = gastos
        .gastos
        .iter()
        .find(|g| g.movimiento_id == gasto)
        .unwrap();

    let resp = tasa_para_gasto(g, "USD", gastos).unwrap().tasa.unwrap();

    assert_eq!(resp.id, vieja.id);
    assert_eq!(resp.valor, Decimal::new(120, 2));

    // Guardamos el libro y vemos que al importarlo siga igual
    let ruta = dir.0.join("tasas.ndjson");

    exportar_a_archivo(&repo, &ruta, false, None, None).unwrap();

    let dir2 = LibroPrueba::nuevo();
    let mut otro = dir2.abrir();

    let resp = importar_desde_archivo(&mut otro, &ruta, None).unwrap();

    assert_eq!(resp.nuevos, eventos.len());
    assert!(resp.rechazados.is_empty());

    let importados = otro.obtener_eventos().unwrap();

    assert_eq!(importados.len(), eventos.len());

    for ev in &eventos {
        assert!(importados.iter().any(|e| eventos_equivalentes(e, ev)));
    }

    // Si importamos de nuevo no se tienen que repetir los eventos
    let resp = importar_desde_archivo(&mut otro, &ruta, None).unwrap();

    assert_eq!(resp.nuevos, 0);
    assert_eq!(otro.obtener_eventos().unwrap(), importados);

    assert_eq!(
        graficas_respaldo(&repo, "2026-10-01", "2026-11-30", Some(&cta),),
        graficas_respaldo(&otro, "2026-10-01", "2026-11-30", Some(&cta),)
    );
}

#[test]
fn informes_con_tasas_vencidas() {
    use cuentas_claras_aplicacion::comparacion_periodos::consultar_comparacion_periodos;
    use cuentas_claras_aplicacion::exportar_informes_csv::generar_csv;
    use cuentas_claras_aplicacion::gasto_mensual::{
        consultar_avance_presupuestos_mes, consultar_gasto_mensual_categoria,
    };
    use cuentas_claras_aplicacion::presupuestos::definir_presupuesto;
    use cuentas_claras_aplicacion::tasas_monedas::ejecutar_registrar_tasa_con_vigencia;

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let euros = cuenta(&mut repo, "Euros", "EUR");

    let cat = crear_categoria_jerarquica(
        &mut repo,
        "Compras",
        "gasto",
        None,
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap()
    .id;

    definir_presupuesto(
        &mut repo,
        &cat,
        "100.00",
        "USD",
        Some(80),
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();

    // La primera tasa solo sirve hasta el 20 de Octubre
    ejecutar_registrar_tasa_con_vigencia(
        &mut repo,
        "EUR",
        "USD",
        "1.20",
        "2026-10-01",
        "manual",
        Some("2026-10-20"),
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    // Para Noviembre tenemos una tasa en sentido inverso
    ejecutar_registrar_tasa_con_vigencia(
        &mut repo,
        "USD",
        "EUR",
        "0.80",
        "2026-11-01",
        "manual",
        Some("2026-11-30"),
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let gastos = [
        ("10.00", "2026-10-15"),
        ("5.00", "2026-10-25"),
        ("10.00", "2026-11-15"),
    ];

    // Guardamos un gasto para cada caso
    for (monto, fecha) in gastos {
        movimiento(&mut repo, &euros, "gasto", monto, fecha, &cat, fecha);
    }

    let desde = "2026-10-01";
    let hasta = "2026-11-30";
    let hoy = dia_cierre(hasta);
    let antes = repo.obtener_eventos().unwrap();

    let [pat, gastos, evo] = graficas_respaldo(&repo, desde, hasta, Some(&euros));

    // En Octubre no tenemos tasa para el cierre ni para el segundo gasto
    assert!(pat["evolucion"][0]["valor"].is_null());
    assert_eq!(pat["evolucion"][0]["tasaFaltante"]["fecha"], "2026-10-31");

    assert!(gastos["total"].is_null());
    assert_eq!(gastos["sinDatos"], false);
    assert_eq!(gastos["faltantes"].as_array().unwrap().len(), 1);
    assert_eq!(gastos["faltantes"][0]["fecha"], "2026-10-25");

    assert!(evo["meses"][0]["gastos"].is_null());
    assert_eq!(evo["meses"][0]["tasaFaltante"]["fecha"], "2026-10-25");

    let valor = evo["meses"][1]["gastos"].as_str().unwrap();

    assert_eq!(
        Decimal::from_str_exact(valor).unwrap(),
        Decimal::new(1250, 2)
    );

    // Tambien chequeamos el saldo de una fecha que no cierra el mes
    let datos = graficas_respaldo(&repo, desde, "2026-10-25", Some(&euros));

    assert!(datos[0]["saldoAlFinal"]["valor"].is_null());
    assert_eq!(
        datos[0]["saldoAlFinal"]["tasaFaltante"]["fecha"],
        "2026-10-25"
    );

    // El presupuesto queda pendiente mientras falte la tasa
    let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-10"), &RELOJ).unwrap();

    assert!(matches!(
        &avances[0].resultado,
        ResultadoAvancePresupuesto::PendientePorTasasFaltantes { .. }
    ));

    let tipos = ["patrimonio", "gastos", "evolucion"];

    for tipo in tipos {
        let csv = generar_csv(&repo, tipo, desde, hasta, Some(&euros), hoy).unwrap();

        assert!(csv.contains("\"tasa_faltante\""));
        assert!(csv.contains("EUR -> USD"));
    }

    let resp = consultar_comparacion_periodos(
        &repo,
        desde,
        "2026-10-31",
        "2026-11-01",
        hasta,
        Some(&euros),
        hoy,
    )
    .unwrap();

    assert!(resp.resumen[1].primero.is_none());
    assert!(!resp.periodo1.faltantes.is_empty());

    // Revisar los informes no debe cambiar el libro
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    // Ponemos la tasa que faltaba y volvemos a revisar
    ejecutar_registrar_tasa_con_vigencia(
        &mut repo,
        "EUR",
        "USD",
        "1.50",
        "2026-10-10",
        "manual",
        Some("2026-10-31"),
        "prueba",
        &RELOJ,
        &GeneradorUuid,
    )
    .unwrap();

    let antes = repo.obtener_eventos().unwrap();

    let [pat, gastos, evo] = graficas_respaldo(&repo, desde, hasta, Some(&euros));

    let valor = pat["evolucion"][0]["valor"].as_str().unwrap();

    assert_eq!(
        Decimal::from_str_exact(valor).unwrap(),
        Decimal::new(12750, 2)
    );

    let valor = pat["saldoAlFinal"]["valor"].as_str().unwrap();

    assert_eq!(
        Decimal::from_str_exact(valor).unwrap(),
        Decimal::new(9375, 2)
    );

    // El primer gasto conserva su tasa de 1.20
    let valor = evo["meses"][0]["gastos"].as_str().unwrap();

    assert_eq!(
        Decimal::from_str_exact(valor).unwrap(),
        Decimal::new(1950, 2)
    );

    let valor = gastos["total"].as_str().unwrap();

    assert_eq!(Decimal::from_str_exact(valor).unwrap(), Decimal::from(32));

    assert!(gastos["faltantes"].as_array().unwrap().is_empty());

    let resumen = consultar_gasto_mensual_categoria(&repo, &cat, Some("2026-10"), &RELOJ).unwrap();

    assert_eq!(
        resumen.total_en_base.unwrap().cantidad(),
        Decimal::new(1950, 2)
    );

    let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-10"), &RELOJ).unwrap();

    assert_eq!(
        avances[0].gasto.total_en_base.as_ref().unwrap().cantidad(),
        Decimal::new(1950, 2)
    );

    // Los archivos tampoco deben mostrar tasas faltantes luego de corregirlas
    for tipo in tipos {
        let csv = generar_csv(&repo, tipo, desde, hasta, Some(&euros), hoy).unwrap();

        assert!(!csv.contains("\"tasa_faltante\""));
    }

    let resp = consultar_comparacion_periodos(
        &repo,
        desde,
        "2026-10-31",
        "2026-11-01",
        hasta,
        Some(&euros),
        hoy,
    )
    .unwrap();

    let valor = resp.resumen[1].primero.as_deref().unwrap();

    assert_eq!(
        Decimal::from_str_exact(valor).unwrap(),
        Decimal::new(1950, 2)
    );

    assert!(resp.periodo1.faltantes.is_empty());
    assert!(resp.periodo2.faltantes.is_empty());
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn cada_usuario_tiene_sus_propios_datos() {
    let dir = LibroPrueba::nuevo();
    let usuario_a = uuid::Uuid::new_v4().to_string();
    let usuario_b = uuid::Uuid::new_v4().to_string();

    let mut a = RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_a, false).unwrap();

    // Creamos una cuenta y la asociamos a un grupo
    let cta = cuenta(&mut a, "Cuenta de A", "USD");

    a.guardar_moneda_grupo("grupo", "USD").unwrap();
    a.elegir_cuenta_grupo_verificada("grupo", &cta).unwrap();
    a.encolar_gasto("clave-a", "grupo", "Comida", "10.00", "{}")
        .unwrap();

    let parte = EventoCambioRecibido {
        id: "parte-a".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "grupo".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: "gasto-a".into(),
        concepto: "Comida".into(),
        fecha: "2026-11-15".into(),
        moneda: "USD".into(),
        monto_parte: "10.00".into(),
        incluye_centimos_redondeo: false,
    };

    assert_eq!(a.aplicar_lote_cambios(1, vec![parte.clone()]).unwrap(), 1);

    // Dejamos otra parte pendiente porque no tiene una cuenta asociada
    let mut pendiente = parte;
    pendiente.id = "parte-pendiente".into();
    pendiente.gasto_id = "gasto-pendiente".into();
    pendiente.grupo_id = "otro-grupo".into();
    pendiente.cursor = 2;

    a.aplicar_lote_cambios(2, vec![pendiente]).unwrap();

    a.guardar_config_local("destino_prueba", "destino-a")
        .unwrap();

    a.confirmar_publicacion_sync(
        "destino",
        &["lote-a".into()],
        &["evento-a".into()],
        "2026-11-15T12:00:00Z",
    )
    .unwrap();

    let eventos_a = a.obtener_eventos().unwrap();

    // Cambiamos de usuario y vemos que no tenga los datos de A
    let mut b = RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_b, false).unwrap();

    assert_ne!(a.dispositivo_id().unwrap(), b.dispositivo_id().unwrap());
    assert!(b.obtener_eventos().unwrap().is_empty());
    assert_eq!(b.obtener_cuenta_grupo("grupo").unwrap(), None);
    assert_eq!(b.obtener_moneda_grupo("grupo").unwrap(), None);
    assert!(b.listar_cola_gastos().unwrap().is_empty());
    assert!(b.listar_pendientes_aplicar().unwrap().is_empty());
    assert_eq!(b.obtener_cursor_sincronizacion().unwrap(), 0);
    assert_eq!(b.obtener_config_local("destino_prueba").unwrap(), None);
    assert!(b.lotes_leidos_destino("destino").unwrap().is_empty());
    assert!(b.eventos_enviados_destino("destino").unwrap().is_empty());

    assert!(a.para_usuario(&usuario_b).is_err());

    cuenta(&mut b, "Cuenta de B", "USD");

    let eventos_b = b.obtener_eventos().unwrap();

    drop(a);
    drop(b);

    // Simulamos que volvemos a abrir la app sin iniciar sesion
    let repo = RepositorioSqlite::abrir_libro_activo(&dir.0).unwrap();

    assert_eq!(repo.obtener_eventos().unwrap(), eventos_b);

    // Volvemos a entrar con el primer usuario
    let a = RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_a, false).unwrap();

    assert_eq!(a.obtener_eventos().unwrap(), eventos_a);
    assert_eq!(a.obtener_cuenta_grupo("grupo").unwrap(), Some(cta));
    assert_eq!(a.obtener_cursor_sincronizacion().unwrap(), 2);
    assert_eq!(a.listar_cola_gastos().unwrap().len(), 1);
    assert_eq!(a.listar_pendientes_aplicar().unwrap().len(), 1);

    assert_eq!(
        a.obtener_config_local("destino_prueba").unwrap().as_deref(),
        Some("destino-a")
    );

    assert!(
        a.lotes_leidos_destino("destino")
            .unwrap()
            .contains("lote-a")
    );

    // Al cerrar sesion no queremos que se muestre ninguno de los 2 libros
    let local = RepositorioSqlite::abrir_libro_sin_sesion(&dir.0).unwrap();

    assert!(local.obtener_eventos().unwrap().is_empty());
    assert!(local.usuario_libro().is_none());
}

#[test]
fn conservamos_el_libro_anterior_al_iniciar_sesion() {
    let dir = LibroPrueba::nuevo();
    let usuario_a = uuid::Uuid::new_v4().to_string();
    let usuario_b = uuid::Uuid::new_v4().to_string();

    let mut repo = RepositorioSqlite::abrir_libro_sin_sesion(&dir.0).unwrap();

    let cta = cuenta(&mut repo, "Cuenta anterior", "USD");
    let antes = repo.obtener_eventos().unwrap();
    let dispositivo = repo.dispositivo_id().unwrap();

    // El usuario confirma que este libro le pertenece
    let a = RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_a, true).unwrap();

    assert_eq!(a.obtener_eventos().unwrap(), antes);
    assert_eq!(a.dispositivo_id().unwrap(), dispositivo);

    assert_eq!(
        ejecutar_listar_cuentas(&a).unwrap().cuentas[0].id(),
        cta.as_str()
    );

    // No dejamos que alguien mas se quede con ese libro
    assert!(RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_b, true,).is_err());

    let local = RepositorioSqlite::abrir_libro_sin_sesion(&dir.0).unwrap();

    assert!(local.obtener_eventos().unwrap().is_empty());

    let a = RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_a, false).unwrap();

    assert_eq!(a.obtener_eventos().unwrap(), antes);
}

#[test]
fn no_asociamos_un_libro_con_datos_de_varios_usuarios() {
    let dir = LibroPrueba::nuevo();
    let usuario_a = uuid::Uuid::new_v4().to_string();
    let usuario_b = uuid::Uuid::new_v4().to_string();

    let mut base = RepositorioSqlite::abrir_libro_sin_sesion(&dir.0).unwrap();

    cuenta(&mut base, "Cuenta anterior", "USD");

    let antes = base.obtener_eventos().unwrap();

    // Simulamos como se guardaban antes los datos de distintos usuarios
    let a = base.para_usuario(&usuario_a).unwrap();
    let b = base.para_usuario(&usuario_b).unwrap();

    a.guardar_moneda_grupo("grupo-a", "USD").unwrap();
    b.guardar_moneda_grupo("grupo-b", "EUR").unwrap();

    // No sabemos a quien pertenecen los eventos del libro viejo
    assert!(RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_a, true,).is_err());

    assert_eq!(base.obtener_eventos().unwrap(), antes);
    assert_eq!(
        base.obtener_config_local("libro_propietario").unwrap(),
        None
    );

    // Podemos abrir otro libro sin modificar el que teniamos
    let nuevo = RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_a, false).unwrap();

    assert!(nuevo.obtener_eventos().unwrap().is_empty());
    assert_eq!(base.obtener_eventos().unwrap(), antes);
    // Si entramos sin sesion tampoco debemos ver los datos del libro viejo
    let local = RepositorioSqlite::abrir_libro_sin_sesion(&dir.0).unwrap();

    assert!(local.obtener_eventos().unwrap().is_empty());
    assert_eq!(base.obtener_eventos().unwrap(), antes);
}

#[test]
fn sincronizacion_personal_no_mezcla_libros() {
    use crate::respaldo::ParametrosKdf;
    use crate::sincronizacion_personal::{TransporteCarpeta, ejecutar_sincronizacion_personal};

    let dir = LibroPrueba::nuevo();
    let otro_dir = LibroPrueba::nuevo();

    let usuario_a = uuid::Uuid::new_v4().to_string();
    let usuario_b = uuid::Uuid::new_v4().to_string();

    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let mut a = RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_a, false).unwrap();

    let mut b = RepositorioSqlite::abrir_libro_usuario(&dir.0, &usuario_b, false).unwrap();

    cuenta(&mut a, "Cuenta de A", "USD");
    cuenta(&mut b, "Cuenta de B", "EUR");

    let eventos_a = a.obtener_eventos().unwrap();
    let eventos_b = b.obtener_eventos().unwrap();

    // Probamos con la misma carpeta para ver si se llegan a mezclar los datos
    let frase = "clave-prueba-libros";

    for n in 0..3 {
        let repo = if n == 1 { &mut b } else { &mut a };
        let mut transporte = TransporteCarpeta::nuevo(ruta.clone());

        ejecutar_sincronizacion_personal(
            repo,
            &mut transporte,
            "destino-prueba",
            frase,
            ParametrosKdf::para_pruebas(),
        )
        .unwrap();
    }

    assert_eq!(a.obtener_eventos().unwrap(), eventos_a);
    assert_eq!(b.obtener_eventos().unwrap(), eventos_b);

    // Abrimos el libro de A en otro dispositivo
    let mut otro = RepositorioSqlite::abrir_libro_usuario(&otro_dir.0, &usuario_a, false).unwrap();

    let mut transporte = TransporteCarpeta::nuevo(ruta.clone());

    ejecutar_sincronizacion_personal(
        &mut otro,
        &mut transporte,
        "destino-prueba",
        frase,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();

    let normalizar = |mut eventos: Vec<crate::domain::EventoLibro>| {
        for evento in &mut eventos {
            let datos: serde_json::Value = serde_json::from_str(&evento.datos_json).unwrap();
            evento.datos_json = datos.to_string();
        }
        eventos
    };
    assert_eq!(
        normalizar(otro.obtener_eventos().unwrap()),
        normalizar(eventos_a.clone())
    );

    // Si sincronizamos otra vez no se pueden repetir los eventos
    ejecutar_sincronizacion_personal(
        &mut otro,
        &mut transporte,
        "destino-prueba",
        frase,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();

    assert_eq!(
        normalizar(otro.obtener_eventos().unwrap()),
        normalizar(eventos_a.clone())
    );

    // Los lotes de usuarios tampoco deben entrar al libro sin sesion
    let mut local = RepositorioSqlite::abrir_libro_sin_sesion(&otro_dir.0).unwrap();

    ejecutar_sincronizacion_personal(
        &mut local,
        &mut transporte,
        "destino-prueba",
        frase,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap();

    assert!(local.obtener_eventos().unwrap().is_empty());
}

#[test]
fn tasas_de_otro_horario_conservan_su_fecha() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();
    let reloj = RelojPrueba("2026-12-12T00:30:00+01:00");
    let id = uuid::Uuid::new_v4().to_string();

    // Registramos una tasa con la hora de Madrid
    let tasa = EventoLibro {
        id: id.clone(),
        tipo: "TasaRegistrada".into(),
        momento_registro: reloj.ahora(),
        dispositivo_origen: "prueba".into(),
        datos_json: json!({
            "id": id,
            "origen": "EUR",
            "destino": "USD",
            "valor": "1.25",
            "fecha": "2026-12-12",
            "fuente": "manual"
        })
        .to_string(),
    };

    // En Madrid ya era 12 pero en UTC todavia era 11
    let hora = tasa.momento_registro.to_rfc3339();
    assert_eq!(hora, "2026-12-11T23:30:00+00:00");

    repo.guardar_evento_local(&tasa).unwrap();
    let antes = repo.obtener_eventos().unwrap();

    // Volvemos a abrir el libro para ver si cambio la fecha
    drop(repo);
    let mut repo = dir.abrir();

    let tasas = ejecutar_listar_tasas(&repo).unwrap();

    assert_eq!(tasas[0].fecha, "2026-12-12");
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    // Tratamos de guardar una tasa con una fecha del futuro
    let mut mala = tasa.clone();
    mala.id = uuid::Uuid::new_v4().to_string();

    let mut datos: Value = serde_json::from_str(&mala.datos_json).unwrap();
    datos["id"] = json!(mala.id.clone());
    datos["fecha"] = json!("2026-12-14");
    mala.datos_json = datos.to_string();

    let resp = repo.guardar_evento_local(&mala);

    assert!(resp.is_err());
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn fechas_de_sincronizacion_en_utc() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    // Guardamos la hora de Madrid
    repo.aplicar_lote_cambios_con_fecha(1, vec![], Some("2026-12-12T00:30:00+01:00"))
        .unwrap();

    let fecha = repo.obtener_ultima_sincronizacion().unwrap().unwrap();

    assert_eq!(fecha, "2026-12-11T23:30:00+00:00");

    // Ahora probamos con la hora de Venezuela
    repo.confirmar_publicacion_sync("destino", &[], &[], "2026-12-11T19:30:00-04:00")
        .unwrap();

    // Las 2 horas deberian ser iguales al pasarlas a UTC
    let personal = repo.obtener_config_local("sync_personal_ultima").unwrap();

    assert_eq!(personal.as_deref(), Some(fecha.as_str()));

    // Vemos que pasa si mandamos una fecha sin hora
    let resp = repo.aplicar_lote_cambios_con_fecha(2, vec![], Some("2026-12-12"));

    assert!(resp.is_err());

    // Como fallo el cursor debe seguir siendo 1
    let cursor = repo.obtener_cursor_sincronizacion().unwrap();

    assert_eq!(cursor, 1);
}

#[test]
fn montos_con_varios_decimales_en_sqlite() {
    use cuentas_claras_aplicacion::tasas_monedas::ejecutar_crear_moneda;

    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    // Creamos una moneda que nos deje usar los 8 decimales
    ejecutar_crear_moneda(
        &mut repo,
        "PRUEB",
        "Moneda de prueba",
        "P",
        8,
        "prueba",
        &INICIO,
        &GeneradorUuid,
    )
    .unwrap();

    let cta = cuenta(&mut repo, "Cuenta de prueba", "PRUEB");
    let usdt = cuenta(&mut repo, "Cuenta USDT", "USDT");

    // Hacemos varios movimientos para ver si se pierden decimales
    movimiento(
        &mut repo,
        &cta,
        "ingreso",
        "0.12345678",
        "2026-10-15",
        "Salario",
        "Ingreso",
    );

    movimiento(
        &mut repo,
        &cta,
        "gasto",
        "0.00000001",
        "2026-10-16",
        "Alimentación",
        "Compra",
    );

    movimiento(
        &mut repo,
        &usdt,
        "gasto",
        "0.01",
        "2026-10-16",
        "Alimentación",
        "Compra USDT",
    );

    repo.guardar_moneda_grupo("grupo-prueba", "PRUEB").unwrap();
    repo.elegir_cuenta_grupo_verificada("grupo-prueba", &cta)
        .unwrap();

    let parte = EventoCambioRecibido {
        id: "parte-decimales".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "grupo-prueba".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: "gasto-decimales".into(),
        concepto: "Compra".into(),
        fecha: "2026-10-17".into(),
        moneda: "PRUEB".into(),
        monto_parte: "0.00000001".into(),
        incluye_centimos_redondeo: false,
    };

    assert_eq!(
        repo.aplicar_lote_cambios(1, vec![parte.clone()]).unwrap(),
        1
    );

    let antes = repo.obtener_eventos().unwrap();

    // Mandamos otra vez el mismo gasto para ver que no se repita
    assert_eq!(
        repo.aplicar_lote_cambios(1, vec![parte.clone()]).unwrap(),
        0
    );
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    // Probamos montos con mas decimales de los que permite cada moneda
    for (id, monto) in [(&cta, "0.000000001"), (&usdt, "0.001"), (&cta, "-1.00")] {
        let resp = ejecutar_registrar_movimiento_con_puertos(
            &mut repo,
            RegistrarMovimiento {
                cuenta_id: id,
                tipo_str: "gasto",
                monto_str: monto,
                fecha_str: "2026-10-18",
                categoria_str: "Alimentación",
                nota_opt: None,
                dispositivo_id: "prueba",
            },
            &RELOJ,
            &GeneradorUuid,
        );

        assert!(resp.is_err());
    }

    // Tampoco queremos guardar una parte con 9 decimales
    let mut mala = parte;
    mala.id = "parte-invalida".into();
    mala.gasto_id = "gasto-invalido".into();
    mala.cursor = 2;
    mala.monto_parte = "0.000000001".into();

    assert!(repo.aplicar_lote_cambios(2, vec![mala]).is_err());
    assert_eq!(repo.obtener_cursor_sincronizacion().unwrap(), 1);
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    // Volvemos a abrir la bd y revisamos los saldos
    drop(repo);
    let repo = dir.abrir();

    let cuentas = ejecutar_listar_cuentas(&repo).unwrap();

    let a = cuentas
        .cuentas
        .iter()
        .find(|c| c.id() == cta.as_str())
        .unwrap();
    let b = cuentas
        .cuentas
        .iter()
        .find(|c| c.id() == usdt.as_str())
        .unwrap();

    assert_eq!(a.saldo().cantidad(), Decimal::new(10012345676, 8));
    assert_eq!(b.saldo().cantidad(), Decimal::new(9999, 2));

    assert_eq!(repo.obtener_eventos().unwrap(), antes);
    assert_eq!(repo.obtener_cursor_sincronizacion().unwrap(), 1);
}

#[test]
fn fechas_de_cuentas_y_transferencias_anteriores() {
    for anterior in [true, false] {
        let dir = LibroPrueba::nuevo();
        let mut repo = dir.abrir();
        let reloj = RelojPrueba("2026-12-01T00:30:00Z");

        // Probamos primero con un libro viejo y luego con uno nuevo
        let fecha = if anterior {
            None
        } else {
            Some(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap())
        };

        for nombre in ["Origen", "Destino"] {
            let datos = DatosCuentaCreada {
                cuenta_id: nombre.into(),
                nombre: nombre.into(),
                tipo: TipoCuenta::Banco,
                saldo_inicial: Monto::desde_str("100.00", "USD").unwrap(),
                fecha_creacion: fecha,
            };

            let ev = EventoLibro {
                id: uuid::Uuid::new_v4().to_string(),
                tipo: "CuentaCreada".into(),
                momento_registro: reloj.ahora(),
                dispositivo_origen: "prueba".into(),
                datos_json: serde_json::to_string(&datos).unwrap(),
            };

            repo.guardar_evento_local(&ev).unwrap();
        }

        let antes = repo.obtener_eventos().unwrap();

        // La transferencia tiene la fecha del dia anterior en UTC
        let mut datos = DatosTransferenciaRegistrada {
            cuenta_origen: "Origen".into(),
            cuenta_destino: "Destino".into(),
            monto_origen: Monto::desde_str("10.00", "USD").unwrap(),
            monto_destino: Monto::desde_str("10.00", "USD").unwrap(),
            tasa: TasaTransferencia {
                numerador: Decimal::ONE,
                denominador: Decimal::ONE,
            },
            fecha: "2026-11-30".into(),
            nota: None,
        };

        let resp = registrar_transferencia_local(
            &mut repo,
            datos.clone(),
            "prueba",
            &RELOJ,
            &GeneradorUuid,
        );

        if anterior {
            // En un libro viejo puede que esa fuera la fecha local
            assert!(resp.is_ok());
        } else {
            // En uno nuevo sabemos que la cuenta aun no existia ese dia
            assert!(resp.is_err());
            assert_eq!(repo.obtener_eventos().unwrap(), antes);

            datos.fecha = "2026-12-01".into();

            registrar_transferencia_local(&mut repo, datos, "prueba", &RELOJ, &GeneradorUuid)
                .unwrap();
        }

        let eventos = repo.obtener_eventos().unwrap();

        // Vemos que no cambien los saldos al abrir el libro de nuevo
        drop(repo);
        let repo = dir.abrir();

        let cuentas = ejecutar_listar_cuentas(&repo).unwrap();

        let origen = cuentas.cuentas.iter().find(|c| c.id() == "Origen").unwrap();
        let destino = cuentas
            .cuentas
            .iter()
            .find(|c| c.id() == "Destino")
            .unwrap();

        assert_eq!(origen.saldo().cantidad(), Decimal::from(90));
        assert_eq!(destino.saldo().cantidad(), Decimal::from(110));

        assert_eq!(repo.obtener_eventos().unwrap(), eventos);
    }
}

#[test]
fn lote_grande_conserva_saldos_y_eventos() {
    let dir1 = LibroPrueba::nuevo();
    let dir2 = LibroPrueba::nuevo();
    let mut directo = dir1.abrir();
    let mut pendiente = dir2.abrir();
    let a = cuenta(&mut directo, "Cuenta A", "USD");
    let b = cuenta(&mut directo, "Cuenta B", "USD");

    // Empezamos con las mismas cuentas en los 2 libros
    let iniciales = directo.obtener_eventos().unwrap();
    for ev in &iniciales {
        pendiente.guardar_evento(ev).unwrap();
    }

    directo.elegir_categoria_grupo("g1", "Transporte").unwrap();
    pendiente
        .elegir_categoria_grupo("g1", "Transporte")
        .unwrap();
    directo.elegir_cuenta_grupo("g1", &a).unwrap();
    directo.elegir_cuenta_grupo("g2", &b).unwrap();

    // Armamos un lote con gastos de los 2 grupos
    let mut partes = Vec::new();
    for i in 0..100_i64 {
        let grupo = if i % 2 == 0 { "g1" } else { "g2" };
        let fecha = if i % 4 < 2 {
            "2026-10-01"
        } else {
            "2026-10-15"
        };

        partes.push(EventoCambioRecibido {
            id: format!("parte-{i}"),
            cursor: i + 1,
            tipo: "gasto_grupo".into(),
            grupo_id: grupo.into(),
            grupo_nombre: "Viaje".into(),
            gasto_id: format!("gasto-{i}"),
            concepto: "Compra".into(),
            fecha: fecha.into(),
            moneda: "USD".into(),
            monto_parte: "1.00".into(),
            incluye_centimos_redondeo: false,
        });
    }

    // En uno se aplican los gastos y en el otro quedan pendientes
    assert_eq!(
        directo.aplicar_lote_cambios(100, partes.clone()).unwrap(),
        100
    );
    assert_eq!(
        pendiente.aplicar_lote_cambios(100, partes.clone()).unwrap(),
        0
    );
    assert_eq!(pendiente.listar_pendientes_aplicar().unwrap().len(), 100);

    assert_eq!(pendiente.elegir_cuenta_grupo("g1", &a).unwrap(), 50);
    assert_eq!(pendiente.elegir_cuenta_grupo("g2", &b).unwrap(), 50);
    assert!(pendiente.listar_pendientes_aplicar().unwrap().is_empty());

    // Comparamos los eventos sin tomar en cuenta el orden en SQLite
    let mut eventos1 = directo.obtener_eventos().unwrap();
    let mut eventos2 = pendiente.obtener_eventos().unwrap();

    eventos1.sort_by(|a, b| a.id.cmp(&b.id));
    eventos2.sort_by(|a, b| a.id.cmp(&b.id));

    assert_eq!(eventos1, eventos2);

    let mut cant = 0;
    for ev in &eventos1 {
        if ev.tipo != "GastoDeGrupoAplicado" {
            continue;
        }

        cant += 1;
        let datos: DatosGastoDeGrupoAplicado = serde_json::from_str(&ev.datos_json).unwrap();
        let categoria = if datos.grupo_id == "g1" {
            "Transporte"
        } else {
            "Otros gastos"
        };

        assert_eq!(datos.categoria.as_deref(), Some(categoria));

        // Si el gasto era del dia en que se creo la cuenta debe quedar despues de ella
        let creacion = iniciales
            .iter()
            .find(|e| {
                if e.tipo != "CuentaCreada" {
                    return false;
                }

                let c: DatosCuentaCreada = serde_json::from_str(&e.datos_json).unwrap();
                c.cuenta_id == datos.cuenta_id
            })
            .unwrap();

        let momento = if datos.fecha == "2026-10-01" {
            creacion.momento_registro + chrono::Duration::milliseconds(1)
        } else {
            RelojPrueba("2026-10-15T00:00:00Z").ahora()
        };

        assert_eq!(ev.momento_registro, momento);
    }

    assert_eq!(cant, 100);

    // Mandamos el lote de nuevo y vemos que no se repita nada
    assert_eq!(directo.aplicar_lote_cambios(100, partes).unwrap(), 0);

    let mut despues = directo.obtener_eventos().unwrap();
    despues.sort_by(|a, b| a.id.cmp(&b.id));

    assert_eq!(despues, eventos1);

    for repo in [&directo, &pendiente] {
        let cuentas = ejecutar_listar_cuentas(repo).unwrap();

        assert_eq!(cuentas.cuentas.len(), 2);

        for c in &cuentas.cuentas {
            assert_eq!(c.saldo().cantidad(), Decimal::from(50));
        }

        assert_eq!(repo.obtener_cursor_sincronizacion().unwrap(), 100);
    }
}
