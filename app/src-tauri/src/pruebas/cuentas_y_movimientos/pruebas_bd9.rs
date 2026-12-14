use crate::GeneradorUuid;
use crate::domain::*;
use crate::respaldo::*;
use crate::sincronizacion_personal::{
    CLAVE_ULTIMA_SYNC, InformeSyncPersonal, MAX_REINTENTOS_PUBLICACION, TransporteCarpeta,
    TransporteGit, TransporteMemoria, TransporteSincronizacion, ejecutar_sincronizacion_personal,
    ejecutar_sincronizacion_personal_con_cifrador,
};
use crate::sqlite_repo::{EventoCambioRecibido, RepositorioSqlite};

use cuentas_claras_aplicacion::categorias::*;
use cuentas_claras_aplicacion::consultas_categorias::consultar_categorias_locales;
use cuentas_claras_aplicacion::consultas_gastos::consultar_datos_gastos_locales;
use cuentas_claras_aplicacion::consultas_movimientos::consultar_movimientos_locales;
use cuentas_claras_aplicacion::consultas_presupuestos::{
    consultar_historial_presupuestos, listar_presupuestos_mes,
};
use cuentas_claras_aplicacion::tasas_monedas::{ejecutar_eliminar_tasa, ejecutar_registrar_tasa};
use cuentas_claras_aplicacion::valoraciones_gastos::consultar_valoracion_gasto;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, params};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use std::path::PathBuf;

const FRASE: &str = "clave-pruebas-entrega9";

struct LibroPrueba(PathBuf);

impl LibroPrueba {
    // Creamos una carpeta distinta para cada prueba
    fn nuevo() -> Self {
        let ruta = std::env::temp_dir().join(format!("bd9-{}", uuid::Uuid::new_v4()));

        std::fs::create_dir_all(&ruta).unwrap();

        Self(ruta)
    }

    fn ruta(&self, nombre: &str) -> PathBuf {
        self.0.join(format!("{nombre}.sqlite"))
    }

    fn abrir(&self, nombre: &str) -> RepositorioSqlite {
        RepositorioSqlite::inicializar(self.ruta(nombre)).unwrap()
    }
}

impl Drop for LibroPrueba {
    // Borramos los archivos al acabar la prueba
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

// Usamos una fecha fija para todas las pruebas
struct RelojPrueba;

impl Reloj for RelojPrueba {
    fn ahora(&self) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-01T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }
}

fn evento(tipo: &str, datos: Value) -> EventoLibro {
    EventoLibro {
        id: uuid::Uuid::new_v4().to_string(),
        tipo: tipo.to_string(),
        momento_registro: RelojPrueba.ahora(),
        dispositivo_origen: "prueba".to_string(),
        datos_json: datos.to_string(),
    }
}

fn cuenta(repo: &mut RepositorioSqlite, nombre: &str, moneda: &str) -> String {
    ejecutar_crear_cuenta_con_puertos(
        repo,
        nombre,
        "banco",
        moneda,
        "100.00",
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap()
    .id()
    .to_string()
}

fn categoria(repo: &mut RepositorioSqlite, nombre: &str, padre: Option<&str>) -> String {
    crear_categoria_jerarquica(
        repo,
        nombre,
        "gasto",
        padre,
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap()
    .id
}

fn movimiento(
    repo: &mut RepositorioSqlite,
    cuenta: &str,
    tipo: &str,
    monto: &str,
    fecha: &str,
    cat: &str,
    nota: &str,
) -> String {
    let detalle = ejecutar_registrar_movimiento_con_puertos(
        repo,
        RegistrarMovimiento {
            cuenta_id: cuenta,
            tipo_str: tipo,
            monto_str: monto,
            fecha_str: fecha,
            categoria_str: cat,
            nota_opt: Some(nota.to_string()),
            dispositivo_id: "prueba",
        },
        &RelojPrueba,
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

fn limite(tipo: &str, cat: &str, monto: &str, moneda: &str, mes: &str, umbral: u8) -> EventoLibro {
    evento(
        tipo,
        json!({
            "categoria_id": cat,
            "monto": {
                "cantidad": monto,
                "moneda": moneda
            },
            "mes_vigencia": mes,
            "umbral_aviso": umbral
        }),
    )
}

fn tasa(
    repo: &mut RepositorioSqlite,
    origen: &str,
    destino: &str,
    valor: &str,
    fecha: &str,
) -> TasaCambio {
    ejecutar_registrar_tasa(
        repo,
        origen,
        destino,
        valor,
        fecha,
        "manual",
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap()
}

fn comparar_libros(a: &[EventoLibro], b: &[EventoLibro]) {
    assert_eq!(a.len(), b.len());

    for ev in a {
        let otro = b.iter().find(|e| e.id == ev.id).unwrap();

        assert!(eventos_equivalentes(ev, otro));
    }
}

#[test]
fn reabrir_libro_anterior() {
    let dir = LibroPrueba::nuevo();

    let mut eventos = vec![
        evento(
            "CuentaCreada",
            json!({
                "cuenta_id": "cuenta-antigua",
                "nombre": "Banco",
                "tipo": "banco",
                "saldo_inicial": {
                    "cantidad": "100.00",
                    "moneda": "USD"
                }
            }),
        ),
        evento(
            "CategoriaCreada",
            json!({
                "nombre": "Despensa",
                "tipo": "gasto"
            }),
        ),
        evento(
            "MovimientoRegistrado",
            json!({
                "movimiento_id": "gasto-antiguo-1",
                "cuenta_id": "cuenta-antigua",
                "tipo_movimiento": "gasto",
                "monto": "10.00",
                "categoria": "Despensa",
                "nota": "Compra anterior"
            }),
        ),
        evento(
            "MovimientoRegistrado",
            json!({
                "movimiento_id": "gasto-antiguo-2",
                "cuenta_id": "cuenta-antigua",
                "tipo": "gasto",
                "monto": {
                    "cantidad": "7.50",
                    "moneda": "USD"
                },
                "fecha": "2026-11-15",
                "categoria": "Despensa",
                "nota": "Otra compra"
            }),
        ),
    ];

    // Simulamos una bd de las otras entregas
    {
        let conn = Connection::open(dir.ruta("viejo")).unwrap();

        conn.execute_batch(
            "CREATE TABLE eventos_libro (
                id TEXT PRIMARY KEY,
                tipo TEXT NOT NULL,
                momento_registro TEXT NOT NULL,
                dispositivo_origen TEXT NOT NULL,
                datos_json TEXT NOT NULL
            );",
        )
        .unwrap();

        let fecha = DateTime::parse_from_rfc3339("2026-11-15T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);

        for (i, ev) in eventos.iter_mut().enumerate() {
            ev.momento_registro = fecha + chrono::Duration::seconds(i as i64);

            conn.execute(
                "INSERT INTO eventos_libro
                VALUES (?1, ?2, ?3, ?4, ?5)",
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
    }

    let repo = dir.abrir("viejo");

    let cats = consultar_categorias_locales(&repo, None, Some("gasto"), None).unwrap();

    let cat = cats.iter().find(|c| c.nombre == "Despensa").unwrap();

    let id = cat.id.clone();

    let detalle = ejecutar_obtener_detalle_cuenta(&repo, "cuenta-antigua").unwrap();

    assert_eq!(detalle.saldo_actual, "82.50");
    assert_eq!(detalle.movimientos.len(), 2);

    for mov in &detalle.movimientos {
        assert_eq!(mov.categoria, "Despensa");
        assert_eq!(mov.categoria_id.as_deref(), Some(id.as_str()));
    }

    assert_eq!(repo.obtener_eventos().unwrap(), eventos);

    drop(repo);

    // Volvemos a abrir el libro
    let repo = dir.abrir("viejo");

    let detalle = ejecutar_obtener_detalle_cuenta(&repo, "cuenta-antigua").unwrap();

    assert_eq!(detalle.saldo_actual, "82.50");

    for mov in &detalle.movimientos {
        assert_eq!(mov.categoria_id.as_deref(), Some(id.as_str()));
    }

    assert_eq!(repo.obtener_eventos().unwrap(), eventos);
    let mut repo = repo;
    let mut filas = filas_libro(&dir, "viejo");

    let antes = detalle_sin_nombre(&repo, "cuenta-antigua");

    assert!(
        eliminar_categoria_jerarquica(&mut repo, &id, "prueba", &RelojPrueba, &GeneradorUuid,)
            .is_err()
    );

    assert_eq!(filas_libro(&dir, "viejo"), filas);

    // Cambiamos el nombre de la categoria vieja
    renombrar_categoria_jerarquica(
        &mut repo,
        &id,
        "Mercado semanal",
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap();

    filas = comprobar_evento_categoria(&dir, "viejo", &filas, "CategoriaRenombrada", &id);

    let detalle = ejecutar_obtener_detalle_cuenta(&repo, "cuenta-antigua").unwrap();

    for mov in &detalle.movimientos {
        assert_eq!(mov.categoria, "Mercado semanal");
        assert_eq!(mov.categoria_id.as_deref(), Some(id.as_str()));
    }

    assert_eq!(detalle_sin_nombre(&repo, "cuenta-antigua"), antes);

    archivar_categoria_jerarquica(&mut repo, &id, "prueba", &RelojPrueba, &GeneradorUuid).unwrap();

    filas = comprobar_evento_categoria(&dir, "viejo", &filas, "CategoriaArchivada", &id);

    drop(repo);

    let mut repo = dir.abrir("viejo");

    rechazar_gasto(&mut repo, "cuenta-antigua", &id);

    let resp = consultar_movimientos_locales(
        &repo,
        &FiltroMovimientos {
            categoria_id: Some(id.clone()),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(resp.cantidad, 2);

    for mov in &resp.movimientos {
        assert!(mov.categoria_archivada);
        assert_eq!(mov.movimiento.categoria, "Mercado semanal");

        assert_eq!(mov.movimiento.categoria_id.as_deref(), Some(id.as_str()));
    }

    assert_eq!(detalle_sin_nombre(&repo, "cuenta-antigua"), antes);

    assert_eq!(filas_libro(&dir, "viejo"), filas);

    // Los eventos anteriores quedan tal cual
    assert!(repo.obtener_eventos().unwrap().starts_with(&eventos));
}

#[test]
fn consultar_categorias_y_movimientos() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir("libro");

    let padre = categoria(&mut repo, "Comidas", None);
    let cafe = categoria(&mut repo, "Café", Some(&padre));
    let pan = categoria(&mut repo, "Pan", Some(&padre));

    let otro = categoria(&mut repo, "Compras", None);
    let otra_hija = categoria(&mut repo, "Cafe", Some(&otro));

    let antes = repo.obtener_eventos().unwrap();

    // No dejamos repetir nombres entre hermanas
    for (nombre, tipo, id) in [
        ("CAFE", "gasto", padre.as_str()),
        ("Tercer nivel", "gasto", cafe.as_str()),
        ("Ingreso", "ingreso", padre.as_str()),
        ("", "gasto", padre.as_str()),
    ] {
        let resp = crear_categoria_jerarquica(
            &mut repo,
            nombre,
            tipo,
            Some(id),
            "prueba",
            &RelojPrueba,
            &GeneradorUuid,
        );

        assert!(resp.is_err());
    }

    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    let c1 = cuenta(&mut repo, "Caja", "USD");
    let c2 = cuenta(&mut repo, "Banco", "USD");
    // Añadimos gastos en distintas fechas y cuentas
    movimiento(
        &mut repo,
        &c1,
        "gasto",
        "10.00",
        "2026-11-01",
        &cafe,
        "Cafe de la mañana",
    );

    movimiento(&mut repo, &c1, "gasto", "20.00", "2026-11-30", &pan, "Pan");

    movimiento(
        &mut repo,
        &c2,
        "gasto",
        "5.00",
        "2026-11-15",
        &cafe,
        "Otro cafe",
    );

    movimiento(
        &mut repo,
        &c1,
        "gasto",
        "7.00",
        "2026-12-01",
        &padre,
        "Compra de diciembre",
    );
    // Buscamos los gastos de Noviembre
    let mut filtro = FiltroMovimientos {
        categoria_id: Some(padre.clone()),
        desde: Some("2026-11-01".into()),
        hasta: Some("2026-11-30".into()),
        ..Default::default()
    };

    let resp = consultar_movimientos_locales(&repo, &filtro).unwrap();

    assert_eq!(resp.cantidad, 3);
    assert_eq!(resp.subtotales.len(), 1);
    assert_eq!(resp.subtotales[0].subtotal, "-35.00");

    filtro.cuenta_id = Some(c1.clone());

    let resp = consultar_movimientos_locales(&repo, &filtro).unwrap();

    assert_eq!(resp.cantidad, 2);
    assert_eq!(resp.subtotales[0].subtotal, "-30.00");

    filtro.subcategoria_id = Some(cafe.clone());

    let resp = consultar_movimientos_locales(&repo, &filtro).unwrap();

    assert_eq!(resp.cantidad, 1);
    assert_eq!(resp.subtotales[0].subtotal, "-10.00");

    filtro.subcategoria_id = Some(otra_hija);

    assert!(consultar_movimientos_locales(&repo, &filtro).is_err());

    filtro.subcategoria_id = None;

    let activas =
        consultar_categorias_locales(&repo, Some("activas"), Some("gasto"), Some(&padre)).unwrap();

    assert_eq!(activas.len(), 3);
    assert_eq!(activas[0].id, padre);

    renombrar_categoria_jerarquica(
        &mut repo,
        &cafe,
        "Desayuno",
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap();

    archivar_categoria_jerarquica(&mut repo, &padre, "prueba", &RelojPrueba, &GeneradorUuid)
        .unwrap();

    drop(repo);

    let repo = dir.abrir("libro");

    let activas = consultar_categorias_locales(&repo, Some("activas"), None, Some(&padre)).unwrap();

    assert!(activas.is_empty());

    let archivadas =
        consultar_categorias_locales(&repo, Some("archivadas"), None, Some(&padre)).unwrap();

    assert_eq!(archivadas.len(), 3);

    // Los gastos siguen saliendo aunque archivemos la categoria
    let resp = consultar_movimientos_locales(&repo, &filtro).unwrap();

    assert_eq!(resp.cantidad, 2);

    for mov in &resp.movimientos {
        assert!(mov.categoria_archivada);
    }

    let detalle = ejecutar_obtener_detalle_cuenta(&repo, &c1).unwrap();

    assert_eq!(detalle.saldo_actual, "63.00");

    assert!(
        detalle
            .movimientos
            .iter()
            .any(|m| m.categoria == "Desayuno")
    );
}

#[test]
fn presupuestos_por_mes_al_reabrir() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir("libro");

    let cat = categoria(&mut repo, "Estudios", None);

    repo.guardar_evento_local(&limite(
        "PresupuestoDefinido",
        &cat,
        "100.00",
        "USD",
        "2026-10",
        80,
    ))
    .unwrap();

    repo.guardar_evento_local(&limite(
        "PresupuestoCambiado",
        &cat,
        "150.00",
        "USD",
        "2026-11",
        85,
    ))
    .unwrap();

    repo.guardar_evento_local(&limite(
        "PresupuestoCambiado",
        &cat,
        "160.00",
        "USD",
        "2026-11",
        90,
    ))
    .unwrap();

    repo.guardar_evento_local(&evento(
        "PresupuestoQuitado",
        json!({
            "categoria_id": cat,
            "mes_vigencia": "2026-12"
        }),
    ))
    .unwrap();

    let antes = repo.obtener_eventos().unwrap();

    drop(repo);

    let repo = dir.abrir("libro");

    // Cada mes tiene que mantener el limite que tenia
    let casos = [
        ("2026-09", None),
        ("2026-10", Some((100, 80))),
        ("2026-11", Some((160, 90))),
        ("2026-12", None),
        ("2027-01", None),
    ];

    for (mes, esperado) in casos {
        let lista = listar_presupuestos_mes(&repo, Some(mes), &RelojPrueba).unwrap();

        match esperado {
            Some((monto, umbral)) => {
                assert_eq!(lista.len(), 1);
                assert_eq!(lista[0].categoria_id, cat);
                assert_eq!(lista[0].monto.cantidad(), Decimal::from(monto));
                assert_eq!(lista[0].umbral_aviso, umbral);
            }
            None => assert!(lista.is_empty()),
        }
    }

    let historial =
        consultar_historial_presupuestos(&repo, Some(&cat), Some("2026-11"), Some("2026-12"))
            .unwrap();

    assert_eq!(historial.len(), 3);
    assert_eq!(historial[0].tipo, "PresupuestoCambiado");
    assert_eq!(historial[1].tipo, "PresupuestoCambiado");
    assert_eq!(historial[2].tipo, "PresupuestoQuitado");
    assert!(historial[2].monto.is_none());

    assert!(listar_presupuestos_mes(&repo, Some("2026-13"), &RelojPrueba).is_err());

    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn presupuestos_invalidos_no_se_guardan() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir("libro");

    let cat = categoria(&mut repo, "Mascotas", None);

    let ingreso = consultar_categorias_locales(&repo, Some("activas"), Some("ingreso"), None)
        .unwrap()
        .into_iter()
        .find(|c| c.nombre == "Salario")
        .unwrap()
        .id;

    let casos = [
        limite("PresupuestoDefinido", &cat, "0.00", "USD", "2026-11", 80),
        limite("PresupuestoDefinido", &cat, "-5.00", "USD", "2026-11", 80),
        limite("PresupuestoDefinido", &cat, "50.00", "USD", "2026-11", 0),
        limite("PresupuestoDefinido", &cat, "50.00", "USD", "2026-11", 100),
        limite("PresupuestoDefinido", &cat, "50.00", "USD", "2026-13", 80),
        limite("PresupuestoDefinido", &cat, "50.00", "VES", "2026-11", 80),
        limite(
            "PresupuestoDefinido",
            &ingreso,
            "50.00",
            "USD",
            "2026-11",
            80,
        ),
        limite(
            "PresupuestoDefinido",
            "no-existe",
            "50.00",
            "USD",
            "2026-11",
            80,
        ),
    ];

    let antes = repo.obtener_eventos().unwrap();

    for ev in casos {
        assert!(repo.guardar_evento_local(&ev).is_err());
        assert_eq!(repo.obtener_eventos().unwrap(), antes);
    }

    repo.guardar_evento_local(&limite(
        "PresupuestoDefinido",
        &cat,
        "50.00",
        "USD",
        "2026-11",
        80,
    ))
    .unwrap();

    let antes = repo.obtener_eventos().unwrap();

    // No podemos eliminar una categoria con presupuesto
    assert!(
        eliminar_categoria_jerarquica(&mut repo, &cat, "prueba", &RelojPrueba, &GeneradorUuid,)
            .is_err()
    );

    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn consultar_gastos_con_ajustes_y_grupos() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir("libro");

    let padre = categoria(&mut repo, "Viajes", None);
    let hija = categoria(&mut repo, "Hotel", Some(&padre));
    let cta = cuenta(&mut repo, "Banco", "USD");

    let gasto = movimiento(
        &mut repo,
        &cta,
        "gasto",
        "20.50",
        "2026-11-15",
        &hija,
        "Hotel",
    );
    // Corregimos el monto del gasto
    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &cta,
        &gasto,
        "12.50",
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap();

    movimiento(
        &mut repo,
        &cta,
        "ingreso",
        "10.00",
        "2026-11-18",
        "Salario",
        "Pago",
    );

    movimiento(
        &mut repo,
        &cta,
        "gasto",
        "5.00",
        "2026-12-01",
        &hija,
        "Hotel diciembre",
    );

    repo.guardar_moneda_grupo("grupo-1", "USD").unwrap();

    repo.elegir_cuenta_grupo_verificada("grupo-1", &cta)
        .unwrap();
    // Agregamos un gasto del grupo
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

    drop(repo);

    let repo = dir.abrir("libro");
    // Revisamos los gastos de Noviembre
    let filtro = FiltroGastos {
        mes: Some("2026-11".into()),
        ..Default::default()
    };

    let datos = consultar_datos_gastos_locales(&repo, &filtro).unwrap();

    assert_eq!(datos.gastos.len(), 2);
    assert_eq!(datos.ajustes.len(), 1);

    let personal = datos
        .gastos
        .iter()
        .find(|g| g.movimiento_id == gasto)
        .unwrap();

    assert_eq!(personal.monto_vigente, Decimal::new(1250, 2));

    let ajuste = &datos.ajustes[0];

    assert_eq!(ajuste.movimiento_id, gasto);
    assert_eq!(ajuste.diferencia, Decimal::from(8));
    assert_eq!(ajuste.fecha_gasto.to_string(), "2026-11-15");

    let grupo = datos.gastos.iter().find(|g| g.es_gasto_de_grupo).unwrap();

    assert_eq!(grupo.monto_vigente, Decimal::new(725, 2));

    let otros = datos
        .categorias
        .iter()
        .find(|c| c.nombre == "Otros gastos")
        .unwrap();

    assert_eq!(grupo.categoria_id, otros.id);

    let filtro = FiltroGastos {
        categoria_id: Some(padre),
        mes: Some("2026-11".into()),
        ..Default::default()
    };

    let datos = consultar_datos_gastos_locales(&repo, &filtro).unwrap();

    // El ajuste queda en el mismo mes del gasto
    assert_eq!(datos.gastos.len(), 1);
    assert_eq!(datos.ajustes.len(), 1);
    assert_eq!(datos.gastos[0].monto_vigente, Decimal::new(1250, 2));

    let detalle = ejecutar_obtener_detalle_cuenta(&repo, &cta).unwrap();

    assert_eq!(detalle.saldo_actual, "85.25");
}

#[test]
fn conservar_valoracion_al_cambiar_tasas() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir("libro");

    let cta = cuenta(&mut repo, "Dolares", "USD");

    let original = tasa(&mut repo, "USD", "VES", "887.00", "2026-11-01");

    let gasto = movimiento(
        &mut repo,
        &cta,
        "gasto",
        "30.00",
        "2026-11-10",
        "Alimentación",
        "Pizza",
    );

    let valor = consultar_valoracion_gasto(&repo, &gasto, Some("VES"))
        .unwrap()
        .unwrap();

    assert_eq!(valor.tasa_id, original.id);
    assert_eq!(Decimal::from(30) * valor.valor, Decimal::from(26610));

    let nueva = tasa(&mut repo, "USD", "VES", "900.00", "2026-11-20");

    // Añadimos una tasa con una fecha mas vieja
    tasa(&mut repo, "USD", "VES", "950.00", "2026-11-09");

    ejecutar_eliminar_tasa(
        &mut repo,
        &original.id,
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap();

    let gasto_nuevo = movimiento(
        &mut repo,
        &cta,
        "gasto",
        "10.00",
        "2026-11-22",
        "Alimentación",
        "Mercado",
    );

    let antes = repo.obtener_eventos().unwrap();

    drop(repo);

    let repo = dir.abrir("libro");

    let viejo = consultar_valoracion_gasto(&repo, &gasto, Some("VES"))
        .unwrap()
        .unwrap();

    let reciente = consultar_valoracion_gasto(&repo, &gasto_nuevo, Some("VES"))
        .unwrap()
        .unwrap();

    assert_eq!(viejo.tasa_id, original.id);
    assert_eq!(viejo.valor, Decimal::from(887));

    assert_eq!(reciente.tasa_id, nueva.id);
    assert_eq!(reciente.valor, Decimal::from(900));

    // Revisamos que el libro siga igual
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn gasto_sin_tasa_y_conversion_inversa() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir("libro");

    let cta = cuenta(&mut repo, "Euros", "EUR");

    let gasto = movimiento(
        &mut repo,
        &cta,
        "gasto",
        "20.00",
        "2026-11-12",
        "Transporte",
        "Taxi",
    );

    let error = consultar_valoracion_gasto(&repo, &gasto, Some("USD")).unwrap_err();

    assert_eq!(error.campo, "tasa");

    // Si la moneda es la misma no usamos ninguna tasa
    assert!(
        consultar_valoracion_gasto(&repo, &gasto, Some("EUR"))
            .unwrap()
            .is_none()
    );

    let primera = tasa(&mut repo, "USD", "EUR", "0.80", "2026-11-01");

    let valor = consultar_valoracion_gasto(&repo, &gasto, Some("USD"))
        .unwrap()
        .unwrap();

    assert!(valor.inversa);
    assert_eq!(valor.tasa_id, primera.id);
    assert_eq!(Decimal::from(20) / valor.valor, Decimal::from(25));

    tasa(&mut repo, "USD", "EUR", "0.90", "2026-11-10");

    drop(repo);

    let repo = dir.abrir("libro");

    let valor = consultar_valoracion_gasto(&repo, &gasto, Some("USD"))
        .unwrap()
        .unwrap();

    assert_eq!(valor.tasa_id, primera.id);
    assert_eq!(valor.valor, Decimal::new(80, 2));
}

#[test]
fn fallo_al_guardar_valoracion_revierte_el_gasto() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir("libro");

    let cta = cuenta(&mut repo, "Banco", "USD");

    tasa(&mut repo, "USD", "VES", "887.00", "2026-11-01");

    let antes = repo.obtener_eventos().unwrap();
    let conn = Connection::open(dir.ruta("libro")).unwrap();

    // Hacemos que falle al guardar la valoracion
    conn.execute_batch(
        "CREATE TRIGGER fallo_valoracion
         BEFORE INSERT ON eventos_libro
         WHEN NEW.tipo = 'ValoracionGastoFijada'
         BEGIN
             SELECT RAISE(ABORT, 'Fallo de prueba');
         END;",
    )
    .unwrap();

    let resp = ejecutar_registrar_movimiento_con_puertos(
        &mut repo,
        RegistrarMovimiento {
            cuenta_id: &cta,
            tipo_str: "gasto",
            monto_str: "15.00",
            fecha_str: "2026-11-10",
            categoria_str: "Alimentación",
            nota_opt: Some("Compra".into()),
            dispositivo_id: "prueba",
        },
        &RelojPrueba,
        &GeneradorUuid,
    );

    assert!(resp.is_err());

    drop(repo);

    let mut repo = dir.abrir("libro");

    // Revisamos que todo siga igual
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    let datos = ejecutar_obtener_detalle_cuenta(&repo, &cta).unwrap();

    assert_eq!(datos.saldo_actual, "100.00");
    assert!(datos.movimientos.is_empty());

    // Quitamos el trigger y volvemos a guardar el gasto
    conn.execute_batch("DROP TRIGGER fallo_valoracion;")
        .unwrap();

    drop(conn);

    movimiento(
        &mut repo,
        &cta,
        "gasto",
        "15.00",
        "2026-11-10",
        "Alimentación",
        "Compra",
    );

    let despues = repo.obtener_eventos().unwrap();

    assert_eq!(despues.len(), antes.len() + 2);

    let datos = ejecutar_obtener_detalle_cuenta(&repo, &cta).unwrap();

    assert_eq!(datos.saldo_actual, "85.00");
}

fn libro_completo(repo: &mut RepositorioSqlite) -> String {
    let padre = categoria(repo, "Comidas", None);
    let hija = categoria(repo, "Restaurantes", Some(&padre));
    let vacia = categoria(repo, "Sin usar", None);

    let cta = cuenta(repo, "Banco", "USD");

    tasa(repo, "USD", "VES", "887.00", "2026-11-01");

    movimiento(repo, &cta, "gasto", "30.00", "2026-11-10", &hija, "Pizza");

    repo.guardar_evento_local(&limite(
        "PresupuestoDefinido",
        &padre,
        "100.00",
        "USD",
        "2026-11",
        80,
    ))
    .unwrap();

    repo.guardar_evento_local(&limite(
        "PresupuestoCambiado",
        &padre,
        "120.00",
        "USD",
        "2026-11",
        90,
    ))
    .unwrap();

    repo.guardar_evento_local(&evento(
        "PresupuestoQuitado",
        json!({
            "categoria_id": padre,
            "mes_vigencia": "2026-12"
        }),
    ))
    .unwrap();

    renombrar_categoria_jerarquica(
        repo,
        &hija,
        "Comida fuera",
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap();

    archivar_categoria_jerarquica(repo, &hija, "prueba", &RelojPrueba, &GeneradorUuid).unwrap();

    desarchivar_categoria_jerarquica(repo, &hija, "prueba", &RelojPrueba, &GeneradorUuid).unwrap();

    archivar_categoria_jerarquica(repo, &hija, "prueba", &RelojPrueba, &GeneradorUuid).unwrap();

    eliminar_categoria_jerarquica(repo, &vacia, "prueba", &RelojPrueba, &GeneradorUuid).unwrap();

    padre
}

#[test]
fn exportar_e_importar_todos_los_eventos_e9() {
    let dir = LibroPrueba::nuevo();
    let mut origen = dir.abrir("origen");

    libro_completo(&mut origen);

    let antes = origen.obtener_eventos().unwrap();
    let nuevos = origen.obtener_eventos_e9().unwrap();

    for tipo in TIPOS_EVENTOS_E9 {
        assert!(nuevos.iter().any(|e| e.tipo == tipo));
    }

    let cifrador = CifradorArgon2AesGcm::con_parametros(ParametrosKdf::para_pruebas());

    // Probamos con y sin cifrado
    for cifrado in [false, true] {
        let nombre = if cifrado { "cifrado" } else { "claro" };
        let frase = cifrado.then_some(FRASE);

        let (bytes, cantidad, _) = exportar_bytes_con_cifrador_y_reloj(
            &origen,
            cifrado,
            frase,
            frase,
            &cifrador,
            &RelojPrueba,
        )
        .unwrap();

        assert_eq!(cantidad, antes.len());
        assert_eq!(es_archivo_cifrado(&bytes), cifrado);

        let ruta = dir.0.join(nombre);

        std::fs::write(&ruta, &bytes).unwrap();

        let archivo = std::fs::read(&ruta).unwrap();

        let mut destino = dir.abrir(nombre);
        // Probamos con una clave incorrecta
        if cifrado {
            assert!(
                importar_bytes_con_cifrador(
                    &mut destino,
                    &archivo,
                    Some("clave-incorrecta-123"),
                    &cifrador,
                )
                .is_err()
            );

            assert!(destino.obtener_eventos().unwrap().is_empty());
        }

        let primera =
            importar_bytes_con_cifrador(&mut destino, &archivo, frase, &cifrador).unwrap();

        assert_eq!(primera.nuevos, antes.len());
        assert!(primera.rechazados.is_empty());

        comparar_libros(&antes, &destino.obtener_eventos().unwrap());

        drop(destino);

        let mut destino = dir.abrir(nombre);
        // Importamos de nuevo el mismo archivo
        let segunda =
            importar_bytes_con_cifrador(&mut destino, &archivo, frase, &cifrador).unwrap();

        assert_eq!(segunda.nuevos, 0);
        assert_eq!(segunda.ya_existian, antes.len());

        comparar_libros(&antes, &destino.obtener_eventos().unwrap());
    }

    assert_eq!(origen.obtener_eventos().unwrap(), antes);
}

#[test]
fn error_en_importacion_no_deja_eventos_a_medias() {
    let dir = LibroPrueba::nuevo();
    let mut origen = dir.abrir("origen");
    let mut destino = dir.abrir("destino");

    libro_completo(&mut origen);
    cuenta(&mut destino, "Cuenta local", "USD");

    let antes = destino.obtener_eventos().unwrap();

    let cifrador = CifradorArgon2AesGcm::con_parametros(ParametrosKdf::para_pruebas());

    let (bytes, cantidad, _) =
        exportar_bytes_con_cifrador_y_reloj(&origen, false, None, None, &cifrador, &RelojPrueba)
            .unwrap();

    {
        let conn = Connection::open(dir.ruta("destino")).unwrap();
        // Hacemos que falle al guardar el presupuesto
        conn.execute_batch(
            "CREATE TRIGGER fallo_importacion
             BEFORE INSERT ON eventos_libro
             WHEN NEW.tipo = 'PresupuestoDefinido'
             BEGIN
                 SELECT RAISE(ABORT, 'Error de prueba');
             END;",
        )
        .unwrap();
    }

    let resp = importar_bytes_con_cifrador(&mut destino, &bytes, None, &cifrador);

    assert!(resp.is_err());

    drop(destino);

    let mut destino = dir.abrir("destino");

    // Revisamos que no se haya guardado nada
    assert_eq!(destino.obtener_eventos().unwrap(), antes);

    {
        let conn = Connection::open(dir.ruta("destino")).unwrap();

        conn.execute_batch("DROP TRIGGER fallo_importacion;")
            .unwrap();
    }
    // Volvemos a importar el archivo
    let resp = importar_bytes_con_cifrador(&mut destino, &bytes, None, &cifrador).unwrap();

    assert_eq!(resp.nuevos, cantidad);

    let despues = destino.obtener_eventos().unwrap();

    assert_eq!(despues.len(), antes.len() + cantidad);

    assert!(despues.starts_with(&antes));
}

#[test]
fn eventos_repetidos_no_modifican_el_libro() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir("libro");

    libro_completo(&mut repo);

    let antes = repo.obtener_eventos().unwrap();
    let mut repetidos = antes.clone();

    // Invertimos el orden de los eventos
    repetidos.reverse();

    let resp = repo.fusionar_eventos(&repetidos).unwrap();

    assert_eq!(resp.nuevos, 0);
    assert_eq!(resp.ya_existian, antes.len());
    assert!(resp.rechazados.is_empty());

    let original = antes
        .iter()
        .find(|e| e.tipo == "CategoriaJerarquicaCreada")
        .unwrap();

    repo.guardar_evento(original).unwrap();

    let mut cambiado = original.clone();

    let mut datos: Value = serde_json::from_str(&cambiado.datos_json).unwrap();
    // Cambiamos el nombre pero dejamos el mismo ID
    datos["nombre"] = json!("Otro nombre");
    cambiado.datos_json = datos.to_string();

    assert!(repo.guardar_evento(&cambiado).is_err());

    let resp = repo.fusionar_eventos(&[cambiado]).unwrap();

    assert_eq!(resp.nuevos, 0);
    assert_eq!(resp.rechazados.len(), 1);
    assert_eq!(resp.rechazados[0].evento_id, original.id);

    drop(repo);

    let repo = dir.abrir("libro");
    // Revisamos que el libro siga igual
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

fn sincronizar(repo: &mut RepositorioSqlite, ruta: PathBuf) -> InformeSyncPersonal {
    let mut transporte = TransporteCarpeta::nuevo(ruta);

    ejecutar_sincronizacion_personal(
        repo,
        &mut transporte,
        "destino-prueba",
        FRASE,
        ParametrosKdf::para_pruebas(),
    )
    .unwrap()
}

#[test]
fn sincronizar_libros_y_reabrir_sin_duplicados() {
    let dir = LibroPrueba::nuevo();

    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let mut a = dir.abrir("a");
    let mut b = dir.abrir("b");

    let padre = libro_completo(&mut a);

    let originales = a.obtener_eventos().unwrap();
    // Pasamos los eventos del libro a al b
    let resp = sincronizar(&mut a, ruta.clone());

    assert_eq!(resp.enviados, originales.len());

    let resp = sincronizar(&mut b, ruta.clone());

    assert_eq!(resp.recibidos, originales.len());
    assert!(resp.rechazados.is_empty());

    comparar_libros(&originales, &b.obtener_eventos().unwrap());

    // Hacemos algunos cambios en el libro b
    renombrar_categoria_jerarquica(
        &mut b,
        &padre,
        "Alimentos",
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap();

    b.guardar_evento_local(&limite(
        "PresupuestoDefinido",
        &padre,
        "200.00",
        "USD",
        "2026-12",
        80,
    ))
    .unwrap();

    let cuenta = ejecutar_listar_cuentas(&b).unwrap().cuentas[0]
        .id()
        .to_string();

    movimiento(
        &mut b,
        &cuenta,
        "gasto",
        "10.00",
        "2026-11-25",
        &padre,
        "Desayuno",
    );

    let despues = b.obtener_eventos().unwrap();

    let resp = sincronizar(&mut b, ruta.clone());

    assert_eq!(resp.enviados, despues.len() - originales.len());

    let resp = sincronizar(&mut a, ruta.clone());

    assert_eq!(resp.recibidos, despues.len() - originales.len());

    comparar_libros(&a.obtener_eventos().unwrap(), &despues);

    drop(a);
    drop(b);

    let mut a = dir.abrir("a");
    let mut b = dir.abrir("b");

    // Vemos que no se repitan los eventos
    for repo in [&mut a, &mut b] {
        let resp = sincronizar(repo, ruta.clone());

        assert_eq!(resp.enviados, 0);
        assert_eq!(resp.recibidos, 0);
        assert!(resp.rechazados.is_empty());

        comparar_libros(&repo.obtener_eventos().unwrap(), &despues);
        // Revisamos el presupuesto de Diciembre
        let lista = listar_presupuestos_mes(repo, Some("2026-12"), &RelojPrueba).unwrap();

        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].categoria_nombre, "Alimentos");
        assert_eq!(lista[0].monto.cantidad(), Decimal::from(200));

        let detalle = ejecutar_obtener_detalle_cuenta(repo, &cuenta).unwrap();

        assert_eq!(detalle.saldo_actual, "60.00");
    }
}

type FilaLibro = (i64, [String; 5]);

fn filas_libro(dir: &LibroPrueba, nombre: &str) -> Vec<FilaLibro> {
    let conn = Connection::open(dir.ruta(nombre)).unwrap();

    let mut stmt = conn
        .prepare(
            "SELECT rowid, id, tipo, momento_registro,
         dispositivo_origen, datos_json
         FROM eventos_libro ORDER BY rowid ASC",
        )
        .unwrap();

    let filas = stmt
        .query_map([], |f| {
            Ok((
                f.get(0)?,
                [f.get(1)?, f.get(2)?, f.get(3)?, f.get(4)?, f.get(5)?],
            ))
        })
        .unwrap();

    filas.map(|f| f.unwrap()).collect()
}

fn comprobar_evento_categoria(
    dir: &LibroPrueba,
    nombre: &str,
    antes: &[FilaLibro],
    tipo: &str,
    id: &str,
) -> Vec<FilaLibro> {
    let despues = filas_libro(dir, nombre);

    // Revisamos que solo se haya agregado un evento
    assert_eq!(despues.len(), antes.len() + 1);
    assert_eq!(&despues[..antes.len()], antes);

    let nuevo = &despues[antes.len()].1;

    assert_eq!(nuevo[1], tipo);

    let datos: Value = serde_json::from_str(&nuevo[4]).unwrap();

    assert_eq!(datos["categoria_id"].as_str(), Some(id));

    despues
}

fn detalle_sin_nombre(repo: &RepositorioSqlite, cuenta: &str) -> Value {
    let detalle = ejecutar_obtener_detalle_cuenta(repo, cuenta).unwrap();

    let mut datos = serde_json::to_value(detalle).unwrap();

    // Comparamos todo menos el nombre de la categoria
    for mov in datos["movimientos"].as_array_mut().unwrap() {
        mov.as_object_mut().unwrap().remove("categoria");
    }

    datos
}

fn rechazar_gasto(repo: &mut RepositorioSqlite, cuenta: &str, cat: &str) {
    let resp = ejecutar_registrar_movimiento_con_puertos(
        repo,
        RegistrarMovimiento {
            cuenta_id: cuenta,
            tipo_str: "gasto",
            monto_str: "1.00",
            fecha_str: "2026-11-25",
            categoria_str: cat,
            nota_opt: None,
            dispositivo_id: "prueba",
        },
        &RelojPrueba,
        &GeneradorUuid,
    );

    assert_eq!(resp.unwrap_err().campo, "categoria");
}

#[test]
fn cambios_de_categorias_no_alteran_el_libro() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir("libro");

    let padre = categoria(&mut repo, "Paseos", None);
    let hija = categoria(&mut repo, "Hospedaje", Some(&padre));
    let otra_hija = categoria(&mut repo, "Pasajes", Some(&padre));
    let otra = categoria(&mut repo, "Ropa", None);

    let c1 = cuenta(&mut repo, "Banco", "USD");
    let c2 = cuenta(&mut repo, "Efectivo", "EUR");

    tasa(&mut repo, "USD", "EUR", "0.80", "2026-11-01");

    movimiento(
        &mut repo,
        &c1,
        "gasto",
        "8.00",
        "2026-11-05",
        &padre,
        "Paseo",
    );

    let gasto = movimiento(
        &mut repo,
        &c1,
        "gasto",
        "20.50",
        "2026-11-10",
        &hija,
        "Hotel",
    );

    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        &c1,
        &gasto,
        "12.50",
        "prueba",
        &RelojPrueba,
        &GeneradorUuid,
    )
    .unwrap();

    let gasto_euros = movimiento(
        &mut repo,
        &c2,
        "gasto",
        "15.00",
        "2026-11-12",
        &hija,
        "Habitacion",
    );

    movimiento(
        &mut repo,
        &c1,
        "gasto",
        "4.00",
        "2026-11-15",
        &otra,
        "Regalo",
    );

    movimiento(
        &mut repo,
        &c1,
        "ingreso",
        "10.00",
        "2026-11-18",
        "Salario",
        "Pago",
    );

    repo.guardar_evento_local(&limite(
        "PresupuestoDefinido",
        &padre,
        "100.00",
        "USD",
        "2026-11",
        80,
    ))
    .unwrap();

    // Guardamos como estaba el libro antes de los cambios
    let mut filas = filas_libro(&dir, "libro");

    let antes1 = detalle_sin_nombre(&repo, &c1);
    let antes2 = detalle_sin_nombre(&repo, &c2);

    assert_eq!(antes1["saldoActual"], "85.50");
    assert_eq!(antes2["saldoActual"], "85.00");

    let filtro = FiltroGastos {
        categoria_id: Some(padre.clone()),
        mes: Some("2026-11".into()),
        ..Default::default()
    };

    let datos = consultar_datos_gastos_locales(&repo, &filtro).unwrap();

    assert_eq!(datos.gastos.len(), 3);
    assert_eq!(datos.ajustes.len(), 1);

    let ajustes = serde_json::to_value(&datos.ajustes).unwrap();

    let valoracion = consultar_valoracion_gasto(&repo, &gasto_euros, Some("USD"))
        .unwrap()
        .unwrap();

    // No se pueden eliminar las categorias que ya usamos
    for id in [&padre, &hija] {
        assert!(
            eliminar_categoria_jerarquica(&mut repo, id, "prueba", &RelojPrueba, &GeneradorUuid,)
                .is_err()
        );
    }

    assert_eq!(filas_libro(&dir, "libro"), filas);

    drop(repo);

    let cambios = [
        (
            padre.as_str(),
            Some("Vacaciones"),
            "Vacaciones",
            "Hospedaje",
            false,
            false,
        ),
        (
            hija.as_str(),
            Some("Hotel"),
            "Vacaciones",
            "Hotel",
            false,
            false,
        ),
        (hija.as_str(), None, "Vacaciones", "Hotel", false, true),
        (padre.as_str(), None, "Vacaciones", "Hotel", true, true),
    ];

    for (id, nuevo, nom_padre, nom_hija, arch_padre, arch_hija) in cambios {
        let mut repo = dir.abrir("libro");

        let tipo = match nuevo {
            Some(nombre) => {
                renombrar_categoria_jerarquica(
                    &mut repo,
                    id,
                    nombre,
                    "prueba",
                    &RelojPrueba,
                    &GeneradorUuid,
                )
                .unwrap();

                "CategoriaRenombrada"
            }

            None => {
                archivar_categoria_jerarquica(
                    &mut repo,
                    id,
                    "prueba",
                    &RelojPrueba,
                    &GeneradorUuid,
                )
                .unwrap();

                "CategoriaArchivada"
            }
        };

        filas = comprobar_evento_categoria(&dir, "libro", &filas, tipo, id);

        drop(repo);

        let mut repo = dir.abrir("libro");

        // Los movimientos y los saldos deben seguir iguales
        assert_eq!(detalle_sin_nombre(&repo, &c1), antes1);
        assert_eq!(detalle_sin_nombre(&repo, &c2), antes2);

        let cats = consultar_categorias_locales(&repo, None, None, Some(&padre)).unwrap();

        assert_eq!(cats.len(), 3);

        let esperadas = [
            (&padre, nom_padre, arch_padre),
            (&hija, nom_hija, arch_hija),
            (&otra_hija, "Pasajes", arch_padre),
        ];

        for (id, nombre, archivada) in esperadas {
            let cat = cats.iter().find(|c| c.id == *id).unwrap();

            assert_eq!(cat.nombre, nombre);
            assert_eq!(cat.archivada, archivada);
        }

        let activas = consultar_categorias_locales(&repo, Some("activas"), None, None).unwrap();

        assert!(activas.iter().any(|c| c.id == otra));

        for (id, archivada) in [
            (&padre, arch_padre),
            (&hija, arch_hija),
            (&otra_hija, arch_padre),
        ] {
            assert_eq!(activas.iter().any(|c| c.id == *id), !archivada);

            if archivada {
                rechazar_gasto(&mut repo, &c1, id);
            }
        }

        let resp = consultar_movimientos_locales(
            &repo,
            &FiltroMovimientos {
                categoria_id: Some(padre.clone()),
                ..Default::default()
            },
        )
        .unwrap();

        // Añadimos el gasto original y su ajuste
        assert_eq!(resp.cantidad, 4);
        assert_eq!(resp.subtotales.len(), 2);

        for (moneda, total) in [("USD", "-20.50"), ("EUR", "-15.00")] {
            let subtotal = resp.subtotales.iter().find(|s| s.codigo == moneda).unwrap();

            assert_eq!(subtotal.subtotal, total);
        }

        for mov in &resp.movimientos {
            let m = &mov.movimiento;

            if m.categoria_id.as_deref() == Some(padre.as_str()) {
                assert_eq!(m.categoria, nom_padre);
                assert_eq!(mov.categoria_archivada, arch_padre);
            } else {
                assert_eq!(m.categoria_id.as_deref(), Some(hija.as_str()));

                assert_eq!(m.categoria, nom_hija);
                assert_eq!(mov.categoria_archivada, arch_hija);
            }
        }

        // Volvemos a revisar los gastos de Noviembre
        let actuales = consultar_datos_gastos_locales(&repo, &filtro).unwrap();

        assert_eq!(actuales.gastos, datos.gastos);

        assert_eq!(serde_json::to_value(&actuales.ajustes).unwrap(), ajustes);

        let lista = listar_presupuestos_mes(&repo, Some("2026-11"), &RelojPrueba).unwrap();

        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].categoria_id, padre);
        assert_eq!(lista[0].categoria_nombre, nom_padre);
        assert_eq!(lista[0].monto.cantidad(), Decimal::from(100));
        assert_eq!(lista[0].umbral_aviso, 80);

        let valor_actual = consultar_valoracion_gasto(&repo, &gasto_euros, Some("USD"))
            .unwrap()
            .unwrap();

        assert_eq!(valor_actual, valoracion);

        assert_eq!(filas_libro(&dir, "libro"), filas);
    }
}

// Armamos 2 libros con el mismo gasto de grupo pero en cuentas diferentes
fn libros_con_conflicto(
    dir: &LibroPrueba,
) -> (
    RepositorioSqlite,
    RepositorioSqlite,
    EventoLibro,
    String,
    String,
) {
    let mut a = dir.abrir("a");
    let mut b = dir.abrir("b");

    let c1 = cuenta(&mut a, "Banco", "USD");
    let c2 = cuenta(&mut a, "Efectivo", "USD");

    b.fusionar_eventos(&a.obtener_eventos().unwrap()).unwrap();

    let mut original = evento(
        "GastoDeGrupoAplicado",
        json!({
            "movimiento_id": uuid::Uuid::new_v4().to_string(),
            "cuenta_id": c1,
            "evento_servidor_id": uuid::Uuid::new_v4().to_string(),
            "grupo_id": "grupo-1",
            "gasto_id": "gasto-1",
            "concepto": "Cena",
            "fecha": "2026-12-01",
            "monto": {"cantidad": "20.00", "moneda": "USD"},
            "incluye_centimos_redondeo": false
        }),
    );

    original.momento_registro = a
        .obtener_eventos()
        .unwrap()
        .iter()
        .map(|e| e.momento_registro)
        .max()
        .unwrap()
        + chrono::Duration::seconds(1);

    let mut otro = original.clone();
    let mut datos: Value = serde_json::from_str(&otro.datos_json).unwrap();

    datos["cuenta_id"] = json!(c2);
    otro.datos_json = datos.to_string();

    a.fusionar_eventos(&[original.clone()]).unwrap();
    b.fusionar_eventos(&[otro]).unwrap();

    (a, b, original, c1, c2)
}

#[test]
fn conflicto_sync_sigue_pendiente_al_reabrir() {
    let dir = LibroPrueba::nuevo();
    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let (mut a, mut b, original, _, _) = libros_con_conflicto(&dir);
    let antes = a.obtener_eventos().unwrap();

    sincronizar(&mut b, ruta.clone());
    let inf = sincronizar(&mut a, ruta);

    assert_eq!(inf.rechazados.len(), 1);
    assert_eq!(inf.conflictos_pendientes.len(), 1);

    drop(a);

    let a = dir.abrir("a");
    let conflictos = a.listar_conflictos_sync().unwrap();

    assert_eq!(conflictos, inf.conflictos_pendientes);
    assert_eq!(conflictos[0].evento_id, original.id);
    assert_eq!(conflictos[0].tipo, original.tipo);
    assert!(!conflictos[0].motivo.is_empty());
    assert!(!conflictos[0].resuelto);
    assert_eq!(a.obtener_eventos().unwrap(), antes);
}

#[test]
fn conflicto_sync_no_se_duplica() {
    let dir = LibroPrueba::nuevo();
    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let (mut a, mut b, _, _, _) = libros_con_conflicto(&dir);

    sincronizar(&mut b, ruta.clone());
    let primera = sincronizar(&mut a, ruta.clone());

    assert_eq!(primera.conflictos_pendientes.len(), 1);

    for _ in 0..3 {
        let inf = sincronizar(&mut a, ruta.clone());

        assert!(inf.rechazados.is_empty());
        assert_eq!(inf.conflictos_pendientes, primera.conflictos_pendientes);
        assert_eq!(a.listar_conflictos_sync().unwrap().len(), 1);
    }

    // Leemos el lote de nuevo
    let conn = Connection::open(dir.ruta("a")).unwrap();
    conn.execute("DELETE FROM sync_personal_lotes_leidos", [])
        .unwrap();
    drop(conn);

    let inf = sincronizar(&mut a, ruta);

    assert_eq!(inf.rechazados.len(), 1);
    assert_eq!(inf.conflictos_pendientes.len(), 1);
    assert_eq!(a.listar_conflictos_sync().unwrap().len(), 1);
}

#[test]
fn conflicto_sync_resuelto_se_conserva_al_reabrir() {
    let dir = LibroPrueba::nuevo();
    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let (mut a, mut b, original, c1, c2) = libros_con_conflicto(&dir);

    sincronizar(&mut b, ruta.clone());
    sincronizar(&mut a, ruta.clone());

    let antes = a.obtener_eventos().unwrap();

    a.resolver_conflicto_gasto_grupo(&original.id, &c2).unwrap();

    drop(a);

    let mut a = dir.abrir("a");
    let conflictos = a.listar_conflictos_sync().unwrap();

    assert_eq!(conflictos.len(), 1);
    assert!(conflictos[0].resuelto);
    assert_eq!(a.obtener_eventos().unwrap().len(), antes.len() + 1);

    for ev in antes {
        assert!(a.obtener_eventos().unwrap().contains(&ev));
    }

    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "100.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "80.00"
    );

    let inf = sincronizar(&mut a, ruta);

    assert!(inf.conflictos_pendientes.is_empty());
    assert_eq!(a.listar_conflictos_sync().unwrap(), conflictos);
}

#[test]
fn conflicto_sync_no_impide_recibir_eventos_validos() {
    let dir = LibroPrueba::nuevo();
    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let (mut a, mut b, original, c1, c2) = libros_con_conflicto(&dir);
    let antes = a.obtener_eventos().unwrap();

    movimiento(
        &mut b,
        &c2,
        "ingreso",
        "5.00",
        "2026-11-30",
        "Salario",
        "Pago",
    );

    sincronizar(&mut b, ruta.clone());
    let inf = sincronizar(&mut a, ruta);

    assert_eq!(inf.recibidos, 1);
    assert_eq!(inf.rechazados.len(), 1);
    assert_eq!(inf.conflictos_pendientes[0].evento_id, original.id);

    let despues = a.obtener_eventos().unwrap();

    assert_eq!(despues.len(), antes.len() + 1);

    for ev in antes {
        assert!(despues.contains(&ev));
    }

    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "80.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "105.00"
    );
}

#[test]
fn conflicto_sync_generico_tambien_queda_guardado() {
    let dir = LibroPrueba::nuevo();
    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let mut a = dir.abrir("a");
    let mut b = dir.abrir("b");

    cuenta(&mut a, "Banco", "USD");

    let original = a.obtener_eventos().unwrap()[0].clone();
    let mut otro = original.clone();
    let mut datos: Value = serde_json::from_str(&otro.datos_json).unwrap();

    datos["nombre"] = json!("Otra cuenta");
    otro.datos_json = datos.to_string();

    b.fusionar_eventos(&[otro]).unwrap();

    sincronizar(&mut b, ruta.clone());
    sincronizar(&mut a, ruta);

    drop(a);

    let a = dir.abrir("a");
    let conflictos = a.listar_conflictos_sync().unwrap();

    assert_eq!(conflictos.len(), 1);
    assert_eq!(conflictos[0].evento_id, original.id);
    assert_eq!(conflictos[0].tipo, "CuentaCreada");
    assert!(!conflictos[0].resuelto);
    assert_eq!(a.obtener_eventos().unwrap(), vec![original]);
}

fn resolucion_prueba(gasto: &EventoLibro, cuenta_id: &str, segundos: i64) -> EventoLibro {
    let datos: Value = serde_json::from_str(&gasto.datos_json).unwrap();
    let mut res = evento(
        "GastoDeGrupoCuentaResuelta",
        json!({
            "evento_servidor_id": datos["evento_servidor_id"],
            "cuenta_id": cuenta_id
        }),
    );

    res.momento_registro = gasto.momento_registro + chrono::Duration::seconds(segundos);
    res
}

fn gasto_en_conflicto(repo: &RepositorioSqlite, id: &str) -> EventoLibro {
    repo.obtener_eventos()
        .unwrap()
        .into_iter()
        .find(|e| e.id == id)
        .unwrap()
}

#[test]
fn resolucion_sync_cuenta_inexistente() {
    let dir = LibroPrueba::nuevo();
    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let (mut a, mut b, original, c1, c2) = libros_con_conflicto(&dir);
    let antes = a.obtener_eventos().unwrap();
    let res = resolucion_prueba(&original, "cuenta-inexistente", 1);

    b.fusionar_eventos(std::slice::from_ref(&res)).unwrap();
    sincronizar(&mut b, ruta.clone());
    let inf = sincronizar(&mut a, ruta);

    assert_eq!(inf.rechazados.len(), 1);
    assert_eq!(inf.conflictos_pendientes.len(), 1);
    assert!(!inf.rechazados[0].resuelto);
    assert!(
        inf.rechazados[0]
            .motivo
            .contains("La cuenta destino no existe")
    );
    assert_eq!(inf.conflictos_pendientes[0], inf.rechazados[0]);

    drop(a);
    let mut a = dir.abrir("a");
    assert_eq!(
        a.listar_conflictos_sync().unwrap(),
        inf.conflictos_pendientes
    );

    let eventos = a.obtener_eventos().unwrap();
    assert_eq!(eventos.len(), antes.len() + 1);
    assert!(eventos.contains(&res));
    for ev in antes {
        assert!(eventos.contains(&ev));
    }

    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "80.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "100.00"
    );

    // Revisamos que el conflicto siga pendiente al importar
    let otro = gasto_en_conflicto(&b, &original.id);
    let informe = a.fusionar_eventos(&[otro]).unwrap();
    assert!(!informe.rechazados[0].resuelto);
    assert_eq!(informe.rechazados[0].motivo, inf.rechazados[0].motivo);
}

#[test]
fn resolucion_sync_moneda_distinta() {
    let dir = LibroPrueba::nuevo();
    let (mut a, b, original, c1, c2) = libros_con_conflicto(&dir);
    let euros = cuenta(&mut a, "Euros", "EUR");
    let antes = a.obtener_eventos().unwrap();
    let otro = gasto_en_conflicto(&b, &original.id);
    let res = resolucion_prueba(&original, &euros, 1);

    let inf = a.fusionar_eventos_sync(&[otro, res.clone()]).unwrap();
    assert_eq!(inf.rechazados.len(), 1);
    assert!(!inf.rechazados[0].resuelto);
    assert!(
        inf.rechazados[0]
            .motivo
            .contains("La moneda de la cuenta no coincide")
    );
    assert_eq!(a.listar_conflictos_sync().unwrap(), inf.rechazados);

    let eventos = a.obtener_eventos().unwrap();
    assert_eq!(eventos.len(), antes.len() + 1);
    assert!(eventos.contains(&res));
    for ev in antes {
        assert!(eventos.contains(&ev));
    }

    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "80.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "100.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &euros)
            .unwrap()
            .saldo_actual,
        "100.00"
    );
}

#[test]
fn resolucion_sync_valida_en_el_mismo_lote() {
    let dir = LibroPrueba::nuevo();
    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let (mut a, mut b, original, c1, c2) = libros_con_conflicto(&dir);
    let res = resolucion_prueba(&original, &c2, 1);
    b.fusionar_eventos(std::slice::from_ref(&res)).unwrap();

    sincronizar(&mut b, ruta.clone());
    let inf = sincronizar(&mut a, ruta);

    assert_eq!(inf.rechazados.len(), 1);
    assert!(inf.rechazados[0].resuelto);
    assert!(inf.conflictos_pendientes.is_empty());
    assert_eq!(a.listar_conflictos_sync().unwrap(), inf.rechazados);
    assert!(a.obtener_eventos().unwrap().contains(&original));
    assert!(a.obtener_eventos().unwrap().contains(&res));
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "100.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "80.00"
    );
}

#[test]
fn resolucion_sync_gana_la_ultima_decision() {
    let dir = LibroPrueba::nuevo();
    let (mut a, b, original, c1, c2) = libros_con_conflicto(&dir);
    let otro = gasto_en_conflicto(&b, &original.id);
    let primera = resolucion_prueba(&original, &c2, 1);
    let segunda = resolucion_prueba(&original, "cuenta-inexistente", 2);

    // Llegan en otro orden, pero la ultima decision sigue siendo la segunda
    let inf = a
        .fusionar_eventos_sync(&[otro.clone(), segunda.clone(), primera.clone()])
        .unwrap();
    assert!(!inf.rechazados[0].resuelto);
    assert!(
        inf.rechazados[0]
            .motivo
            .contains("La cuenta destino no existe")
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "80.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "100.00"
    );

    // Elegir la cuenta donde ya esta el gasto tambien es una decision valida.
    let ultima = resolucion_prueba(&original, &c1, 3);
    let inf = a.fusionar_eventos_sync(&[otro, ultima.clone()]).unwrap();
    assert!(inf.rechazados[0].resuelto);
    assert!(!inf.rechazados[0].motivo.contains("No se pudo aplicar"));

    drop(a);
    let a = dir.abrir("a");
    assert_eq!(a.listar_conflictos_sync().unwrap(), inf.rechazados);
    let eventos = a.obtener_eventos().unwrap();
    for ev in [original, primera, segunda, ultima] {
        assert!(eventos.contains(&ev));
    }
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "80.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "100.00"
    );
}

#[test]
fn resolucion_sync_local_invalida_no_se_guarda() {
    let dir = LibroPrueba::nuevo();
    let (mut a, b, original, _, _) = libros_con_conflicto(&dir);
    let euros = cuenta(&mut a, "Euros", "EUR");
    let otro = gasto_en_conflicto(&b, &original.id);
    a.fusionar_eventos_sync(&[otro]).unwrap();
    let antes = a.obtener_eventos().unwrap();

    let err = a
        .resolver_conflicto_gasto_grupo(&original.id, "cuenta-inexistente")
        .unwrap_err();
    assert!(err.contains("no existe"));
    let err = a
        .resolver_conflicto_gasto_grupo(&original.id, &euros)
        .unwrap_err();
    assert!(err.contains("moneda"));
    assert_eq!(a.obtener_eventos().unwrap(), antes);
    assert!(!a.listar_conflictos_sync().unwrap()[0].resuelto);
}

#[test]
fn resolucion_sync_no_oculta_otros_datos_distintos() {
    let dir = LibroPrueba::nuevo();
    let (mut a, b, original, _, c2) = libros_con_conflicto(&dir);
    let mut otro = gasto_en_conflicto(&b, &original.id);
    let mut datos: Value = serde_json::from_str(&otro.datos_json).unwrap();
    datos["concepto"] = json!("Otro concepto");
    otro.datos_json = datos.to_string();

    let res = resolucion_prueba(&original, &c2, 1);
    let inf = a.fusionar_eventos_sync(&[otro, res.clone()]).unwrap();
    assert!(!inf.rechazados[0].resuelto);
    assert!(
        inf.rechazados[0]
            .motivo
            .contains("no se resuelve solo eligiendo una cuenta")
    );
    assert_eq!(a.listar_conflictos_sync().unwrap(), inf.rechazados);
    let antes = a.obtener_eventos().unwrap();
    assert!(antes.contains(&original));
    assert!(antes.contains(&res));
    assert!(a.resolver_conflicto_gasto_grupo(&original.id, &c2).is_err());
    assert_eq!(a.obtener_eventos().unwrap(), antes);
}

#[test]
fn resolucion_sync_invalida_vuelve_a_dejar_pendiente_el_conflicto() {
    let dir = LibroPrueba::nuevo();
    let (mut a, b, original, c1, c2) = libros_con_conflicto(&dir);
    let otro = gasto_en_conflicto(&b, &original.id);
    let valida = resolucion_prueba(&original, &c2, 1);
    a.fusionar_eventos_sync(&[otro, valida.clone()]).unwrap();
    assert!(a.listar_conflictos_sync().unwrap()[0].resuelto);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "80.00"
    );

    let invalida = resolucion_prueba(&original, "cuenta-inexistente", 2);
    a.fusionar_eventos_sync(std::slice::from_ref(&invalida))
        .unwrap();
    drop(a);

    let a = dir.abrir("a");
    let conflictos = a.listar_conflictos_sync().unwrap();
    assert_eq!(conflictos.len(), 1);
    assert!(!conflictos[0].resuelto);
    assert!(conflictos[0].motivo.contains("La cuenta destino no existe"));
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "80.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "100.00"
    );
    let eventos = a.obtener_eventos().unwrap();
    for ev in [original, valida, invalida] {
        assert!(eventos.contains(&ev));
    }
}

fn sincronizar_reintento(
    repo: &mut RepositorioSqlite,
    transporte: &mut dyn TransporteSincronizacion,
) -> Result<InformeSyncPersonal, ErrorDominio> {
    ejecutar_sincronizacion_personal_con_cifrador(
        repo,
        transporte,
        &CifradorMemoria::nuevo(),
        "destino-prueba",
        FRASE,
    )
}

fn probar_fallo_recepcion(tabla: &str) {
    let dir = LibroPrueba::nuevo();
    let (mut a, mut b, original, c1, c2) = libros_con_conflicto(&dir);
    let mut transporte = TransporteMemoria::nuevo();
    let antes = a.obtener_eventos().unwrap();

    movimiento(
        &mut b,
        &c2,
        "ingreso",
        "5.00",
        "2026-11-30",
        "Salario",
        "Pago",
    );
    sincronizar_reintento(&mut b, &mut transporte).unwrap();

    // Hacemos que falle una de las escrituras en SQLite
    let conn = Connection::open(dir.ruta("a")).unwrap();
    conn.execute_batch(&format!(
        "CREATE TRIGGER fallo_recepcion BEFORE INSERT ON {tabla}
         BEGIN SELECT RAISE(ABORT, 'fallo de prueba'); END;"
    ))
    .unwrap();
    drop(conn);

    assert!(sincronizar_reintento(&mut a, &mut transporte).is_err());
    drop(a);

    let mut a = dir.abrir("a");
    assert_eq!(a.obtener_eventos().unwrap(), antes);
    assert!(a.listar_conflictos_sync().unwrap().is_empty());
    assert!(a.lotes_leidos_destino("destino-prueba").unwrap().is_empty());
    assert!(
        a.eventos_enviados_destino("destino-prueba")
            .unwrap()
            .is_empty()
    );
    assert!(a.obtener_config_local(CLAVE_ULTIMA_SYNC).unwrap().is_none());
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "80.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "100.00"
    );

    // Quitamos el fallo y volvemos a recibir el mismo lote
    let conn = Connection::open(dir.ruta("a")).unwrap();
    conn.execute_batch("DROP TRIGGER fallo_recepcion;").unwrap();
    drop(conn);

    let inf = sincronizar_reintento(&mut a, &mut transporte).unwrap();
    assert_eq!(inf.recibidos, 1);
    assert_eq!(inf.rechazados.len(), 1);
    assert_eq!(inf.conflictos_pendientes.len(), 1);
    assert_eq!(inf.conflictos_pendientes[0].evento_id, original.id);
    assert_eq!(a.lotes_leidos_destino("destino-prueba").unwrap().len(), 1);
    assert_eq!(
        a.eventos_enviados_destino("destino-prueba").unwrap().len(),
        b.obtener_eventos().unwrap().len()
    );

    let despues = a.obtener_eventos().unwrap();
    assert_eq!(despues.len(), antes.len() + 1);

    for ev in antes {
        assert!(despues.contains(&ev));
    }

    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "80.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "105.00"
    );
    drop(a);

    let mut a = dir.abrir("a");
    let inf = sincronizar_reintento(&mut a, &mut transporte).unwrap();

    assert_eq!(inf.recibidos, 0);
    assert_eq!(inf.enviados, 0);
    assert!(inf.rechazados.is_empty());
    assert_eq!(inf.conflictos_pendientes.len(), 1);
    assert_eq!(a.obtener_eventos().unwrap(), despues);
    assert_eq!(transporte.total_lotes(), 1);
}

#[test]
fn reintento_sync_falla_guardado_evento() {
    probar_fallo_recepcion("eventos_libro");
}

#[test]
fn reintento_sync_falla_guardado_conflicto() {
    probar_fallo_recepcion("sync_personal_conflictos");
}

#[test]
fn reintento_sync_falla_marca_lote_recibido() {
    probar_fallo_recepcion("sync_personal_lotes_leidos");
}

#[test]
fn reintento_sync_falla_marca_eventos_recibidos() {
    probar_fallo_recepcion("sync_personal_eventos_enviados");
}

#[test]
fn reintento_sync_publicacion_interrumpida() {
    let dir = LibroPrueba::nuevo();
    let (mut a, mut b, original, c1, c2) = libros_con_conflicto(&dir);
    let mut transporte = TransporteMemoria::nuevo();

    movimiento(
        &mut b,
        &c2,
        "ingreso",
        "5.00",
        "2026-11-30",
        "Salario",
        "Pago",
    );
    sincronizar_reintento(&mut b, &mut transporte).unwrap();

    let antes = a.obtener_eventos().unwrap();
    movimiento(
        &mut a,
        &c1,
        "ingreso",
        "10.00",
        "2026-11-30",
        "Salario",
        "Otro pago",
    );

    let nuevo = a
        .obtener_eventos()
        .unwrap()
        .into_iter()
        .find(|ev| !antes.contains(ev))
        .unwrap();

    // Recibimos los eventos de b pero falla la publicacion de los nuestros
    transporte.simular_conflicto_remoto(MAX_REINTENTOS_PUBLICACION);
    assert!(sincronizar_reintento(&mut a, &mut transporte).is_err());
    assert_eq!(transporte.total_lotes(), 2);

    let despues = a.obtener_eventos().unwrap();
    assert_eq!(despues.len(), antes.len() + 2);
    assert!(despues.contains(&original));
    drop(a);

    // Volvemos a abrir y hacemos que falle de nuevo
    let mut a = dir.abrir("a");
    transporte.simular_conflicto_remoto(MAX_REINTENTOS_PUBLICACION);

    assert!(sincronizar_reintento(&mut a, &mut transporte).is_err());
    assert_eq!(transporte.total_lotes(), 2);
    assert_eq!(a.obtener_eventos().unwrap(), despues);

    let conflictos = a.listar_conflictos_sync().unwrap();
    assert_eq!(conflictos.len(), 1);
    assert!(!conflictos[0].resuelto);
    assert_eq!(a.lotes_leidos_destino("destino-prueba").unwrap().len(), 1);
    assert!(
        !a.eventos_enviados_destino("destino-prueba")
            .unwrap()
            .contains(&nuevo.id)
    );
    assert!(a.obtener_config_local(CLAVE_ULTIMA_SYNC).unwrap().is_none());
    drop(a);

    let mut a = dir.abrir("a");
    let inf = sincronizar_reintento(&mut a, &mut transporte).unwrap();

    assert_eq!(inf.recibidos, 0);
    assert_eq!(inf.enviados, 0);
    assert_eq!(inf.conflictos_pendientes, conflictos);
    assert_eq!(a.obtener_eventos().unwrap(), despues);
    assert_eq!(a.lotes_leidos_destino("destino-prueba").unwrap().len(), 2);
    assert!(
        a.eventos_enviados_destino("destino-prueba")
            .unwrap()
            .contains(&nuevo.id)
    );
    assert!(a.obtener_config_local(CLAVE_ULTIMA_SYNC).unwrap().is_some());
    assert_eq!(transporte.total_lotes(), 2);
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c1)
            .unwrap()
            .saldo_actual,
        "90.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c2)
            .unwrap()
            .saldo_actual,
        "105.00"
    );

    sincronizar_reintento(&mut b, &mut transporte).unwrap();
    assert!(
        b.obtener_eventos()
            .unwrap()
            .iter()
            .any(|ev| eventos_equivalentes(ev, &nuevo))
    );

    let inf = sincronizar_reintento(&mut b, &mut transporte).unwrap();
    assert_eq!(inf.recibidos, 0);
    assert_eq!(inf.enviados, 0);
    assert_eq!(transporte.total_lotes(), 2);
}

fn probar_fallo_publicado(tabla: &str, condicion: &str) {
    let dir = LibroPrueba::nuevo();
    let mut a = dir.abrir("a");
    let c = cuenta(&mut a, "Banco", "USD");

    movimiento(
        &mut a,
        &c,
        "ingreso",
        "5.00",
        "2026-11-30",
        "Salario",
        "Pago",
    );

    let antes = a.obtener_eventos().unwrap();
    let ruta = dir.0.join("compartida");
    std::fs::create_dir_all(&ruta).unwrap();

    let mut transporte = TransporteCarpeta::nuevo(ruta);

    let conn = Connection::open(dir.ruta("a")).unwrap();
    conn.execute_batch(&format!(
        "CREATE TRIGGER fallo_publicado BEFORE INSERT ON {tabla} {condicion}
         BEGIN SELECT RAISE(ABORT, 'fallo de prueba'); END;"
    ))
    .unwrap();
    drop(conn);

    // Se escribe el lote pero falla el guardado de los marcadores
    assert!(sincronizar_reintento(&mut a, &mut transporte).is_err());

    let lotes = transporte.listar_lotes().unwrap();
    assert_eq!(lotes.len(), 1);
    drop(a);

    let mut a = dir.abrir("a");

    assert_eq!(a.obtener_eventos().unwrap(), antes);
    assert!(a.lotes_leidos_destino("destino-prueba").unwrap().is_empty());
    assert!(
        a.eventos_enviados_destino("destino-prueba")
            .unwrap()
            .is_empty()
    );
    assert!(a.obtener_config_local(CLAVE_ULTIMA_SYNC).unwrap().is_none());

    let conn = Connection::open(dir.ruta("a")).unwrap();
    conn.execute_batch("DROP TRIGGER fallo_publicado;").unwrap();
    drop(conn);

    let inf = sincronizar_reintento(&mut a, &mut transporte).unwrap();

    assert_eq!(inf.enviados, 0);
    assert_eq!(inf.recibidos, 0);
    assert_eq!(transporte.listar_lotes().unwrap(), lotes);
    assert_eq!(a.lotes_leidos_destino("destino-prueba").unwrap().len(), 1);
    assert_eq!(
        a.eventos_enviados_destino("destino-prueba").unwrap().len(),
        antes.len()
    );
    assert_eq!(
        a.obtener_config_local(CLAVE_ULTIMA_SYNC).unwrap(),
        Some(inf.ultima_sincronizacion)
    );
    assert_eq!(a.obtener_eventos().unwrap(), antes);

    let mut b = dir.abrir("b");
    let inf = sincronizar_reintento(&mut b, &mut transporte).unwrap();

    assert_eq!(inf.recibidos, antes.len());

    let recibidos = b.obtener_eventos().unwrap();
    assert_eq!(recibidos.len(), antes.len());

    for ev in &antes {
        assert!(recibidos.iter().any(|r| eventos_equivalentes(r, ev)));
    }

    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&b, &c)
            .unwrap()
            .saldo_actual,
        "105.00"
    );

    let inf = sincronizar_reintento(&mut b, &mut transporte).unwrap();
    assert_eq!(inf.recibidos, 0);
    assert_eq!(inf.enviados, 0);
}

#[test]
fn reintento_sync_falla_marca_eventos_publicados() {
    probar_fallo_publicado("sync_personal_eventos_enviados", "");
}

#[test]
fn reintento_sync_falla_guardado_ultima_sync() {
    probar_fallo_publicado("config_local", "WHEN NEW.clave = 'sync_personal_ultima'");
}

#[test]
fn reintento_sync_git_con_lote_pendiente() {
    probar_reintento_sync_git(|url, clon| TransporteGit::nuevo(url, "main".into(), clon, None));
}

#[test]
fn reintento_sync_git_nativo_con_lote_pendiente() {
    use crate::sincronizacion_personal::git_nativo::TransporteGitNativo;

    probar_reintento_sync_git(|url, clon| {
        TransporteGitNativo::nuevo(url, "main".into(), clon, None)
    });
}

fn probar_reintento_sync_git<T: TransporteSincronizacion>(
    crear_transporte: impl Fn(String, PathBuf) -> T,
) {
    let dir = LibroPrueba::nuevo();
    let remoto = dir.0.join("remoto.git");

    let salida = std::process::Command::new("git")
        .args(["init", "--bare", "-b", "main"])
        .arg(&remoto)
        .output()
        .unwrap();
    assert!(salida.status.success());

    let ruta_a = dir.0.join("git-a");
    let ruta_b = dir.0.join("git-b");
    let url = remoto.to_string_lossy().to_string();

    let mut ta = crear_transporte(url.clone(), ruta_a.clone());
    let mut tb = crear_transporte(url.clone(), ruta_b);

    let mut a = dir.abrir("a");
    let mut b = dir.abrir("b");

    let c = cuenta(&mut b, "Banco", "USD");
    sincronizar_reintento(&mut b, &mut tb).unwrap();
    sincronizar_reintento(&mut a, &mut ta).unwrap();

    let antes = a.obtener_eventos().unwrap();
    movimiento(
        &mut a,
        &c,
        "ingreso",
        "5.00",
        "2026-11-30",
        "Salario",
        "Pago a",
    );

    let faltantes: Vec<_> = a
        .obtener_eventos()
        .unwrap()
        .into_iter()
        .filter(|ev| !antes.contains(ev))
        .collect();

    let datos = serializar_eventos_ndjson(&faltantes, RelojPrueba.ahora()).unwrap();
    let bytes = CifradorMemoria::nuevo()
        .cifrar(datos.as_bytes(), FRASE)
        .unwrap();
    let disp = a.dispositivo_id().unwrap();

    ta.escribir_lote(&disp, "pendiente.ccsync", &bytes).unwrap();

    std::fs::write(
        ruta_a.join("dispositivos").join(&disp).join(".lote.tmp-1"),
        b"incompleto",
    )
    .unwrap();

    // Simulamos que cerramos la aplicacion despues de hacer git add
    let salida = std::process::Command::new("git")
        .current_dir(&ruta_a)
        .args(["add", "dispositivos"])
        .output()
        .unwrap();

    assert!(salida.status.success());

    drop(ta);
    drop(a);

    // Mientras tanto b manda otro ingreso
    movimiento(
        &mut b,
        &c,
        "ingreso",
        "7.00",
        "2026-11-30",
        "Salario",
        "Pago b",
    );
    sincronizar_reintento(&mut b, &mut tb).unwrap();

    let mut a = dir.abrir("a");
    let mut ta = crear_transporte(url, ruta_a);
    let inf = sincronizar_reintento(&mut a, &mut ta).unwrap();

    assert_eq!(inf.recibidos, 1);
    assert_eq!(inf.enviados, 0);
    assert_eq!(ta.listar_lotes().unwrap().len(), 3);

    let inf = sincronizar_reintento(&mut b, &mut tb).unwrap();
    assert_eq!(inf.recibidos, 1);

    let eventos_a = a.obtener_eventos().unwrap();
    let eventos_b = b.obtener_eventos().unwrap();

    assert_eq!(eventos_a.len(), eventos_b.len());

    for ev in &eventos_a {
        assert!(eventos_b.iter().any(|e| eventos_equivalentes(e, ev)));
    }

    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&a, &c)
            .unwrap()
            .saldo_actual,
        "112.00"
    );
    assert_eq!(
        ejecutar_obtener_detalle_cuenta(&b, &c)
            .unwrap()
            .saldo_actual,
        "112.00"
    );

    let inf = sincronizar_reintento(&mut a, &mut ta).unwrap();

    assert_eq!(inf.recibidos, 0);
    assert_eq!(inf.enviados, 0);
    assert_eq!(ta.listar_lotes().unwrap().len(), 3);

    let salida = std::process::Command::new("git")
        .arg("--git-dir")
        .arg(&remoto)
        .args(["ls-tree", "-r", "--name-only", "main"])
        .output()
        .unwrap();

    assert!(salida.status.success());

    let archivos = String::from_utf8(salida.stdout).unwrap();
    assert!(!archivos.contains(".tmp-"));
    assert_eq!(
        archivos.lines().filter(|l| l.ends_with(".ccsync")).count(),
        3
    );
}
