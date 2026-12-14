//! Pruebas de cierre para comandos Tauri y escenario completo de la Entrega 9.

use crate::AppState;
use crate::GeneradorUuid;
use crate::comandos::categorias::crear_categoria_jerarquica;
use crate::comandos::cuentas::{crear_cuenta, registrar_movimiento};
use crate::comandos::informes::consultar_informe_gastos_por_categoria;
use crate::comandos::presupuestos::{
    cambiar_presupuesto, consultar_avance_presupuestos, consultar_gasto_mensual_categoria,
    definir_presupuesto, listar_presupuestos, quitar_presupuesto,
};
use crate::domain::{
    ErrorDominio, EstadoPresupuesto, Monto, RegistrarMovimiento, Reloj, RepositorioEventos,
    ResultadoAvancePresupuesto, TipoAvisoPresupuesto, TipoMovimiento,
    ejecutar_corregir_movimiento_con_puertos, ejecutar_crear_cuenta_con_puertos,
    id_categoria_historica,
};
use crate::sqlite_repo::RepositorioSqlite;
use chrono::{DateTime, Local, Utc};
use cuentas_claras_aplicacion::avisos_presupuesto::{
    ResultadoRegistroMovimiento, registrar_movimiento_con_avisos,
};
use cuentas_claras_aplicacion::categorias::{
    archivar_categoria_jerarquica, crear_categoria_jerarquica as crear_categoria_jerarquica_app,
    eliminar_categoria_jerarquica,
};
use cuentas_claras_aplicacion::gasto_mensual::consultar_avance_presupuestos_mes;
use cuentas_claras_aplicacion::informe_gastos::consultar_informe_gastos_por_categoria as consultar_informe_gastos_app;
use cuentas_claras_aplicacion::presupuestos::{
    cambiar_presupuesto as cambiar_presupuesto_app, definir_presupuesto as definir_presupuesto_app,
};
use cuentas_claras_aplicacion::tasas_monedas::{
    ejecutar_cambiar_moneda_base, ejecutar_registrar_tasa,
};
use rust_decimal::Decimal;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

/// Reloj editable en memoria para controlar fechas en pruebas.
struct RelojEditablePrueba {
    actual: DateTime<Utc>,
}

impl RelojEditablePrueba {
    /// Crea un reloj editable a partir de una fecha RFC 3339.
    fn nuevo(rfc3339: &str) -> Self {
        let actual = DateTime::parse_from_rfc3339(rfc3339)
            .unwrap()
            .with_timezone(&Utc);
        Self { actual }
    }

    /// Cambia el instante actual del reloj para simular otro momento.
    fn fijar(&mut self, rfc3339: &str) {
        self.actual = DateTime::parse_from_rfc3339(rfc3339)
            .unwrap()
            .with_timezone(&Utc);
    }
}

impl Reloj for RelojEditablePrueba {
    /// Devuelve el instante actual fijado en el reloj de prueba.
    fn ahora(&self) -> DateTime<Utc> {
        self.actual
    }
}

/// Construye una aplicación Tauri simulada con almacenamiento SQLite temporal.
fn crear_app_con_sqlite() -> (tauri::App<tauri::test::MockRuntime>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("cc-entrega9-cierre-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();

    let ruta_db = dir.join("entrega9.sqlite");
    let repo = RepositorioSqlite::inicializar(ruta_db).unwrap();
    let dispositivo_id = repo.dispositivo_id().unwrap();

    let app = tauri::test::mock_app();
    app.manage(AppState {
        repo: Mutex::new(repo),
        server_url: "http://127.0.0.1:1".to_string(),
        ruta_token_fallback: dir.join(".sesion_token"),
        app_dir: dir.clone(),
        dispositivo_id,
        cambio_libro: Default::default(),
    });

    (app, dir)
}

/// Verifica que el error señale el campo esperado con mensaje claro en español.
fn asegurar_error_claro(err: &ErrorDominio, campo: &str) {
    assert_eq!(err.campo, campo);
    assert!(!err.mensaje.trim().is_empty());

    let json = serde_json::to_value(err).unwrap();
    assert_eq!(json["campo"], campo);
    assert!(json.get("mensaje").is_some());

    // Rechaza marcas técnicas o palabras en inglés que rompan RNF-18.
    let texto = err.mensaje.to_lowercase();
    let marcas_prohibidas = [
        "panic",
        "sqlite",
        "rusqlite",
        "serde",
        "serde_json",
        "::",
        "unwrap",
        "backtrace",
        "stack",
        "errordominio",
        "errorpresupuesto",
        "errorgastomensual",
        "errorinformegastos",
        "invalid",
        "failed",
        "cannot",
        "exception",
    ];
    for marca in marcas_prohibidas {
        assert!(
            !texto.contains(marca),
            "El mensaje expone detalles técnicos o texto no claro ({marca}): {}",
            err.mensaje
        );
    }
}

#[test]
/// Verifica el flujo completo y errores claros en los comandos de la Entrega 9.
fn comandos_tauri_entrega9_flujo_basico_y_errores_claros() {
    let (app, dir_temp) = crear_app_con_sqlite();

    // Usa la fecha local actual para coincidir con el reloj interno de Tauri.
    let hoy = Local::now().date_naive();
    let fecha_hoy = hoy.format("%Y-%m-%d").to_string();
    let mes_actual = hoy.format("%Y-%m").to_string();

    // 1. Crear cuenta.
    let cuenta = crear_cuenta(
        app.state(),
        "Efectivo".to_string(),
        "efectivo".to_string(),
        "USD".to_string(),
        "1000.00".to_string(),
    )
    .unwrap();
    let cuenta_json = serde_json::to_value(&cuenta).unwrap();
    assert_eq!(cuenta_json["id"], cuenta.id());
    assert_eq!(cuenta_json["nombre"], "Efectivo");
    assert_eq!(cuenta_json["tipo"], "efectivo");
    assert_eq!(cuenta_json["moneda"], "USD");
    assert_eq!(cuenta_json["saldo"]["cantidad"], "1000.00");
    assert_eq!(cuenta_json["saldo"]["moneda"], "USD");

    // 2. Crear categoría raíz y subcategoría de gasto.
    let cat_padre = crear_categoria_jerarquica(
        app.state(),
        "Comida hogar".to_string(),
        "gasto".to_string(),
        None,
    )
    .unwrap();
    let cat_padre_json = serde_json::to_value(&cat_padre).unwrap();
    assert_eq!(cat_padre_json["id"], cat_padre.id);
    assert_eq!(cat_padre_json["nombre"], "Comida hogar");
    assert_eq!(cat_padre_json["tipo"], "gasto");
    assert_eq!(cat_padre_json["padreId"], Value::Null);
    assert_eq!(cat_padre_json["archivada"], false);
    assert_eq!(cat_padre_json["eliminada"], false);
    assert_eq!(cat_padre_json["duplicada"], false);

    let cat_sub = crear_categoria_jerarquica(
        app.state(),
        "Supermercado".to_string(),
        "gasto".to_string(),
        Some(cat_padre.id.clone()),
    )
    .unwrap();
    let cat_sub_json = serde_json::to_value(&cat_sub).unwrap();
    assert_eq!(cat_sub_json["id"], cat_sub.id);
    assert_eq!(cat_sub_json["padreId"], cat_padre.id);

    // 3. Definir presupuesto mensual.
    let presupuesto_inicial = definir_presupuesto(
        app.state(),
        cat_padre.id.clone(),
        "100.00".to_string(),
        "USD".to_string(),
        Some(80),
    )
    .unwrap();
    let presupuesto_json = serde_json::to_value(&presupuesto_inicial).unwrap();
    assert_eq!(presupuesto_json["categoriaId"], cat_padre.id);
    assert_eq!(presupuesto_json["categoriaNombre"], "Comida hogar");
    assert_eq!(presupuesto_json["monto"]["cantidad"], "100.00");
    assert_eq!(presupuesto_json["monto"]["moneda"], "USD");
    assert_eq!(presupuesto_json["umbralAviso"], 80);
    assert_eq!(presupuesto_json["vigenteDesde"], mes_actual);

    // 4. Listar presupuestos del mes actual.
    let lista_presupuestos = listar_presupuestos(app.state(), Some(mes_actual.clone())).unwrap();
    assert_eq!(lista_presupuestos.len(), 1);
    let lista_json = serde_json::to_value(&lista_presupuestos).unwrap();
    assert_eq!(lista_json[0]["categoriaId"], cat_padre.id);
    assert_eq!(lista_json[0]["categoriaNombre"], "Comida hogar");
    assert_eq!(lista_json[0]["monto"]["cantidad"], "100.00");
    assert_eq!(lista_json[0]["umbralAviso"], 80);
    assert_eq!(lista_json[0]["vigenteDesde"], mes_actual);

    // 5. Cambiar presupuesto vigente.
    let presupuesto_actualizado = cambiar_presupuesto(
        app.state(),
        cat_padre.id.clone(),
        "200.00".to_string(),
        "USD".to_string(),
        Some(75),
    )
    .unwrap();
    let cambiado_json = serde_json::to_value(&presupuesto_actualizado).unwrap();
    assert_eq!(cambiado_json["categoriaId"], cat_padre.id);
    assert_eq!(cambiado_json["monto"]["cantidad"], "200.00");
    assert_eq!(cambiado_json["monto"]["moneda"], "USD");
    assert_eq!(cambiado_json["umbralAviso"], 75);
    assert_eq!(cambiado_json["vigenteDesde"], mes_actual);

    // 6. Registrar gasto en la subcategoría para disparar aviso de presupuesto.
    let registro = registrar_movimiento(
        app.state(),
        cuenta.id().to_string(),
        "gasto".to_string(),
        "160.00".to_string(),
        fecha_hoy.clone(),
        cat_sub.id.clone(),
        Some("Compra semanal".to_string()),
    )
    .unwrap();
    let registro_json = serde_json::to_value(&registro).unwrap();
    assert_eq!(registro_json["saldoActual"], "840.00");
    assert_eq!(registro_json["composicion"]["inicial"], "1000.00");
    assert_eq!(registro_json["composicion"]["ingresos"], "0.00");
    assert_eq!(registro_json["composicion"]["gastos"], "160.00");
    assert_eq!(registro_json["composicion"]["ajustes"], "0.00");

    let mov_json = &registro_json["movimientos"][0];
    assert!(mov_json.get("id").is_some());
    assert_eq!(mov_json["fecha"], fecha_hoy);
    assert_eq!(mov_json["tipo"], "gasto");
    assert_eq!(mov_json["categoria"], "Supermercado");
    assert_eq!(mov_json["categoriaId"], cat_sub.id);
    assert_eq!(mov_json["nota"], "Compra semanal");
    assert_eq!(mov_json["monto"], "-160.00");
    assert_eq!(mov_json["montoVigente"], "160.00");
    assert_eq!(mov_json["corregido"], false);
    assert_eq!(mov_json["esAjuste"], false);
    assert_eq!(mov_json["referenciaId"], Value::Null);
    assert_eq!(mov_json["esGastoDeGrupo"], false);

    let avisos_json = registro_json["avisosPresupuesto"].as_array().unwrap();
    assert_eq!(avisos_json.len(), 1);
    assert_eq!(avisos_json[0]["categoriaId"], cat_padre.id);
    assert_eq!(avisos_json[0]["categoriaNombre"], "Comida hogar");
    assert_eq!(avisos_json[0]["mes"], mes_actual);
    assert_eq!(avisos_json[0]["tipo"], "cerca_del_limite");
    assert_eq!(avisos_json[0]["gastadoEnBase"]["cantidad"], "160.00");
    assert_eq!(avisos_json[0]["limite"]["cantidad"], "200.00");
    assert_eq!(avisos_json[0]["porcentajeMostrado"], 80);
    assert_eq!(avisos_json[0]["umbralAviso"], 75);
    assert_eq!(avisos_json[0]["montoExcedido"], Value::Null);
    assert!(
        !avisos_json[0]["mensaje"]
            .as_str()
            .unwrap()
            .trim()
            .is_empty()
    );

    // 7. Consultar gasto mensual de la categoría padre.
    let gasto_mensual = consultar_gasto_mensual_categoria(
        app.state(),
        cat_padre.id.clone(),
        Some(mes_actual.clone()),
    )
    .unwrap();
    let gasto_json = serde_json::to_value(&gasto_mensual).unwrap();
    assert_eq!(gasto_json["categoriaId"], cat_padre.id);
    assert_eq!(gasto_json["categoriaNombre"], "Comida hogar");
    assert_eq!(gasto_json["mes"], mes_actual);
    assert_eq!(gasto_json["monedaBase"], "USD");
    assert_eq!(gasto_json["totalEnBase"]["cantidad"], "160.00");
    assert!(gasto_json.get("totalExactoEnBase").is_none());
    assert_eq!(gasto_json["subtotalesPorMoneda"][0]["codigo"], "USD");
    assert_eq!(gasto_json["subtotalesPorMoneda"][0]["simbolo"], "$");
    assert_eq!(gasto_json["subtotalesPorMoneda"][0]["subtotal"], "160.00");
    assert_eq!(gasto_json["cantidadGastos"], 1);
    assert_eq!(gasto_json["tasasFaltantes"].as_array().unwrap().len(), 0);
    assert!(gasto_json["detalle"][0].get("movimientoId").is_some());
    assert_eq!(gasto_json["detalle"][0]["fecha"], fecha_hoy);
    assert_eq!(gasto_json["detalle"][0]["categoriaId"], cat_sub.id);
    assert_eq!(
        gasto_json["detalle"][0]["montoOriginal"]["cantidad"],
        "160.00"
    );
    assert_eq!(gasto_json["detalle"][0]["montoEnBase"], "160.00");
    assert_eq!(gasto_json["detalle"][0]["tasaAplicada"], Value::Null);
    assert_eq!(gasto_json["detalle"][0]["esGastoDeGrupo"], false);

    // 8. Consultar avance de presupuestos.
    let avances = consultar_avance_presupuestos(app.state(), Some(mes_actual.clone())).unwrap();
    assert_eq!(avances.len(), 1);
    let avances_json = serde_json::to_value(&avances).unwrap();
    assert_eq!(avances_json[0]["presupuesto"]["categoriaId"], cat_padre.id);
    assert_eq!(avances_json[0]["gasto"]["cantidadGastos"], 1);
    assert_eq!(avances_json[0]["resultado"]["tipo"], "calculado");
    assert_eq!(
        avances_json[0]["resultado"]["gastadoEnBase"]["cantidad"],
        "160.00"
    );
    assert_eq!(avances_json[0]["resultado"]["porcentajeMostrado"], 80);
    assert_eq!(avances_json[0]["resultado"]["estado"], "cerca_del_limite");
    assert_eq!(avances_json[0]["resultado"]["montoExcedido"], Value::Null);

    // 9. Consultar informe de gastos por categoría.
    let informe = consultar_informe_gastos_por_categoria(app.state(), None, None, None).unwrap();
    let informe_json = serde_json::to_value(&informe).unwrap();
    assert!(informe_json.get("desde").is_some());
    assert!(informe_json.get("hasta").is_some());
    assert_eq!(informe_json["cuentaId"], Value::Null);
    assert_eq!(informe_json["cuentaNombre"], Value::Null);
    assert_eq!(informe_json["monedaBase"], "USD");
    assert_eq!(informe_json["presupuestosAplicables"], true);
    assert_eq!(informe_json["totalGeneralEnBase"]["cantidad"], "160.00");
    assert_eq!(
        informe_json["subtotalesGeneralesPorMoneda"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(informe_json["cantidadGastos"], 1);
    assert_eq!(informe_json["tasasFaltantes"].as_array().unwrap().len(), 0);

    let fila_padre = &informe_json["categorias"][0];
    assert_eq!(fila_padre["categoriaId"], cat_padre.id);
    assert_eq!(fila_padre["categoriaNombre"], "Comida hogar");
    assert_eq!(fila_padre["archivada"], false);
    assert_eq!(fila_padre["totalEnBase"]["cantidad"], "160.00");
    assert_eq!(
        fila_padre["subtotalesPorMoneda"].as_array().unwrap().len(),
        1
    );
    assert_eq!(fila_padre["cantidadGastos"], 1);
    assert_eq!(fila_padre["tasasFaltantes"].as_array().unwrap().len(), 0);
    assert_eq!(fila_padre["presupuesto"]["limite"]["cantidad"], "200.00");
    assert_eq!(fila_padre["presupuesto"]["umbralAviso"], 75);
    assert_eq!(fila_padre["presupuesto"]["resultado"]["tipo"], "calculado");
    assert_eq!(fila_padre["subcategorias"][0]["categoriaId"], cat_sub.id);

    // 10. Quitar presupuesto y comprobar que ya no está vigente.
    quitar_presupuesto(app.state(), cat_padre.id.clone()).unwrap();
    assert_eq!(serde_json::to_value(()).unwrap(), Value::Null);
    let tras_quitar = listar_presupuestos(app.state(), Some(mes_actual)).unwrap();
    assert!(tras_quitar.is_empty());

    // 11. Verificar errores claros para entradas inválidas.
    let err_monto_cero = definir_presupuesto(
        app.state(),
        cat_padre.id.clone(),
        "0".to_string(),
        "USD".to_string(),
        None,
    )
    .unwrap_err();
    asegurar_error_claro(&err_monto_cero, "monto");

    let cat_ingreso = crear_categoria_jerarquica(
        app.state(),
        "Bono extra".to_string(),
        "ingreso".to_string(),
        None,
    )
    .unwrap();
    let err_ingreso = definir_presupuesto(
        app.state(),
        cat_ingreso.id,
        "100.00".to_string(),
        "USD".to_string(),
        None,
    )
    .unwrap_err();
    asegurar_error_claro(&err_ingreso, "categoria");

    let err_mes_listar = listar_presupuestos(app.state(), Some("2026-13".to_string())).unwrap_err();
    asegurar_error_claro(&err_mes_listar, "mes");

    let err_mes_gasto = consultar_gasto_mensual_categoria(
        app.state(),
        cat_padre.id.clone(),
        Some("2026-13".to_string()),
    )
    .unwrap_err();
    asegurar_error_claro(&err_mes_gasto, "mes");

    let err_mes_avance =
        consultar_avance_presupuestos(app.state(), Some("2026-13".to_string())).unwrap_err();
    asegurar_error_claro(&err_mes_avance, "mes");

    let err_rango = consultar_informe_gastos_por_categoria(
        app.state(),
        Some("2026-11-20".to_string()),
        Some("2026-11-10".to_string()),
        None,
    )
    .unwrap_err();
    asegurar_error_claro(&err_rango, "desde");

    drop(app);
    let _ = std::fs::remove_dir_all(&dir_temp);
}

/// Construye un monto exacto en la moneda indicada a partir de texto.
fn monto_en(valor: &str, moneda: &str) -> Monto {
    Monto::nuevo(valor.parse::<Decimal>().unwrap(), moneda).unwrap()
}

/// Construye un monto en bolívares a partir de una cadena decimal.
fn monto_ves(valor: &str) -> Monto {
    monto_en(valor, "VES")
}

/// Registra un gasto en SQLite y devuelve detalle junto con avisos de presupuesto.
fn registrar_gasto_en_sqlite(
    repo: &mut RepositorioSqlite,
    cuenta_id: &str,
    monto_str: &str,
    fecha_str: &str,
    categoria_id: &str,
    nota: Option<&str>,
    reloj: &impl Reloj,
) -> ResultadoRegistroMovimiento {
    registrar_movimiento_con_avisos(
        repo,
        RegistrarMovimiento {
            cuenta_id,
            tipo_str: "gasto",
            monto_str,
            fecha_str,
            categoria_str: categoria_id,
            nota_opt: nota.map(str::to_string),
            dispositivo_id: "disp-a",
        },
        reloj,
        &GeneradorUuid,
    )
    .unwrap()
}

/// Verifica el avance presupuestario calculado en noviembre de 2026 para la moneda indicada.
fn verificar_avance_mes(
    repo: &RepositorioSqlite,
    reloj: &impl Reloj,
    moneda: &str,
    gastado_esperado: &str,
    porcentaje_esperado: u32,
    estado_esperado: EstadoPresupuesto,
    excedido_esperado: Option<&str>,
) {
    let avances = consultar_avance_presupuestos_mes(repo, Some("2026-11"), reloj).unwrap();
    assert_eq!(avances.len(), 1);

    match &avances[0].resultado {
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base,
            porcentaje_mostrado,
            estado,
            monto_excedido,
        } => {
            assert_eq!(gastado_en_base, &monto_en(gastado_esperado, moneda));
            assert_eq!(*porcentaje_mostrado, porcentaje_esperado);
            assert_eq!(*estado, estado_esperado);
            assert_eq!(
                *monto_excedido,
                excedido_esperado.map(|valor| monto_en(valor, moneda))
            );
        }
        ResultadoAvancePresupuesto::PendientePorTasasFaltantes { .. } => {
            panic!("El avance del presupuesto no debería quedar pendiente por tasas faltantes");
        }
    }
}

/// Verifica el avance presupuestario calculado en noviembre de 2026 en bolívares.
fn verificar_avance_ves(
    repo: &RepositorioSqlite,
    reloj: &impl Reloj,
    gastado_esperado: &str,
    porcentaje_esperado: u32,
    estado_esperado: EstadoPresupuesto,
    excedido_esperado: Option<&str>,
) {
    verificar_avance_mes(
        repo,
        reloj,
        "VES",
        gastado_esperado,
        porcentaje_esperado,
        estado_esperado,
        excedido_esperado,
    );
}

#[test]
/// Verifica de extremo a extremo sobre SQLite la secuencia completa del ejemplo §2.2.4.
fn sqlite_ejemplo_completo_enunciado_entrega9() {
    let dir = std::env::temp_dir().join(format!("cc-entrega9-ejemplo-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta_db = dir.join("ejemplo_entrega9.sqlite");
    let mut repo = RepositorioSqlite::inicializar(ruta_db.clone()).unwrap();
    let mut reloj = RelojEditablePrueba::nuevo("2026-11-01T12:00:00Z");

    // Configuración inicial: moneda base VES, cuentas, tasa BCV y subcategorías.
    ejecutar_cambiar_moneda_base(&mut repo, "VES", "disp-a", &reloj, &GeneradorUuid).unwrap();
    let cta_ves = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Bolívares",
        "efectivo",
        "VES",
        "100000.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Dólares",
        "efectivo",
        "USD",
        "500.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    ejecutar_registrar_tasa(
        &mut repo,
        "USD",
        "VES",
        "887.00",
        "2026-11-01",
        "BCV",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    // Usa la categoría de fábrica Alimentación como padre para las subcategorías.
    let cat_alimentacion_id = id_categoria_historica("Alimentación", &TipoMovimiento::Gasto);
    let sub_mercado = crear_categoria_jerarquica_app(
        &mut repo,
        "Mercado",
        "gasto",
        Some(&cat_alimentacion_id),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let sub_restaurantes = crear_categoria_jerarquica_app(
        &mut repo,
        "Restaurantes",
        "gasto",
        Some(&cat_alimentacion_id),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let sub_delivery = crear_categoria_jerarquica_app(
        &mut repo,
        "Delivery",
        "gasto",
        Some(&cat_alimentacion_id),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    definir_presupuesto_app(
        &mut repo,
        &cat_alimentacion_id,
        "60000.00",
        "VES",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    // Paso 1 (2026-11-03): gasto en Mercado por 20000.00 VES.
    reloj.fijar("2026-11-03T12:00:00Z");
    let res_1 = registrar_gasto_en_sqlite(
        &mut repo,
        cta_ves.id(),
        "20000.00",
        "2026-11-03",
        &sub_mercado.id,
        None,
        &reloj,
    );
    assert!(res_1.avisos_presupuesto.is_empty());
    assert_eq!(res_1.detalle.movimientos.len(), 1);
    verificar_avance_ves(
        &repo,
        &reloj,
        "20000.00",
        33,
        EstadoPresupuesto::EnOrden,
        None,
    );

    // Paso 2 (2026-11-10): gasto en Restaurantes por 30.00 USD (26610.00 VES).
    reloj.fijar("2026-11-10T12:00:00Z");
    let res_2 = registrar_gasto_en_sqlite(
        &mut repo,
        cta_usd.id(),
        "30.00",
        "2026-11-10",
        &sub_restaurantes.id,
        Some("Pizza"),
        &reloj,
    );
    assert!(res_2.avisos_presupuesto.is_empty());
    assert_eq!(res_2.detalle.movimientos.len(), 1);
    verificar_avance_ves(
        &repo,
        &reloj,
        "46610.00",
        78,
        EstadoPresupuesto::EnOrden,
        None,
    );

    // Paso 3 (2026-11-15): gasto en Delivery por 5000.00 VES cruza el umbral.
    reloj.fijar("2026-11-15T12:00:00Z");
    let res_3 = registrar_gasto_en_sqlite(
        &mut repo,
        cta_ves.id(),
        "5000.00",
        "2026-11-15",
        &sub_delivery.id,
        None,
        &reloj,
    );
    assert_eq!(res_3.detalle.movimientos.len(), 2);
    assert_eq!(res_3.avisos_presupuesto.len(), 1);
    assert_eq!(
        res_3.avisos_presupuesto[0].tipo,
        TipoAvisoPresupuesto::CercaDelLimite
    );
    assert_eq!(res_3.avisos_presupuesto[0].porcentaje_mostrado, 86);
    assert_eq!(res_3.avisos_presupuesto[0].monto_excedido, None);
    verificar_avance_ves(
        &repo,
        &reloj,
        "51610.00",
        86,
        EstadoPresupuesto::CercaDelLimite,
        None,
    );

    // Paso 4 (2026-11-22): gasto en Mercado por 9000.00 VES excede sin bloquear.
    reloj.fijar("2026-11-22T12:00:00Z");
    let res_4 = registrar_gasto_en_sqlite(
        &mut repo,
        cta_ves.id(),
        "9000.00",
        "2026-11-22",
        &sub_mercado.id,
        None,
        &reloj,
    );
    assert_eq!(res_4.detalle.movimientos.len(), 3);
    assert_eq!(res_4.avisos_presupuesto.len(), 1);
    assert_eq!(
        res_4.avisos_presupuesto[0].tipo,
        TipoAvisoPresupuesto::Excedido
    );
    assert_eq!(res_4.avisos_presupuesto[0].porcentaje_mostrado, 101);
    assert_eq!(
        res_4.avisos_presupuesto[0].monto_excedido,
        Some(monto_ves("610.00"))
    );
    verificar_avance_ves(
        &repo,
        &reloj,
        "60610.00",
        101,
        EstadoPresupuesto::Excedido,
        Some("610.00"),
    );

    // Paso 5: registra tasa posterior del 20/11 y reabre SQLite para validar persistencia.
    ejecutar_registrar_tasa(
        &mut repo,
        "USD",
        "VES",
        "900.00",
        "2026-11-20",
        "BCV",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    drop(repo);
    let reabierto = RepositorioSqlite::inicializar(ruta_db).unwrap();

    verificar_avance_ves(
        &reabierto,
        &reloj,
        "60610.00",
        101,
        EstadoPresupuesto::Excedido,
        Some("610.00"),
    );

    let informe = consultar_informe_gastos_app(
        &reabierto,
        Some("2026-11-01"),
        Some("2026-11-30"),
        None,
        &reloj,
    )
    .unwrap();
    assert_eq!(informe.moneda_base, "VES");
    assert!(informe.presupuestos_aplicables);
    assert_eq!(informe.cantidad_gastos, 4);
    assert_eq!(informe.total_general_en_base, Some(monto_ves("60610.00")));
    assert_eq!(informe.categorias.len(), 1);

    let fila_alimentacion = &informe.categorias[0];
    assert_eq!(fila_alimentacion.categoria_id, cat_alimentacion_id);
    assert_eq!(fila_alimentacion.total_en_base, Some(monto_ves("60610.00")));
    assert_eq!(fila_alimentacion.subcategorias.len(), 3);

    // Verifica que el gasto del 10/11 conserve su valoración histórica de 887.00 VES.
    let total_sub = |sub_id: &str| {
        fila_alimentacion
            .subcategorias
            .iter()
            .find(|s| s.categoria_id == sub_id)
            .unwrap()
            .total_en_base
            .clone()
    };
    assert_eq!(total_sub(&sub_restaurantes.id), Some(monto_ves("26610.00")));
    assert_eq!(total_sub(&sub_mercado.id), Some(monto_ves("29000.00")));
    assert_eq!(total_sub(&sub_delivery.id), Some(monto_ves("5000.00")));

    drop(reabierto);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
/// Verifica bordes decimales exactos y emisión única de avisos por cada cruce.
fn sqlite_limites_exactos_y_avisos_una_vez_por_cruce() {
    let dir = std::env::temp_dir().join(format!("cc-entrega9-limites-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let reloj = RelojEditablePrueba::nuevo("2026-11-15T12:00:00Z");

    // Escenario A: presupuesto de 1000.00 USD con umbral del 80%.
    let mut repo_a = RepositorioSqlite::inicializar(dir.join("escenario_a.sqlite")).unwrap();
    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut repo_a,
        "Dólares",
        "efectivo",
        "USD",
        "5000.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat_a = crear_categoria_jerarquica_app(
        &mut repo_a,
        "Compras hogar",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto_app(
        &mut repo_a,
        &cat_a.id,
        "1000.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    // Con 799.60 USD redondea 80% al mostrar, pero sigue en orden y sin aviso.
    let res_a1 = registrar_gasto_en_sqlite(
        &mut repo_a,
        cta_usd.id(),
        "799.60",
        "2026-11-05",
        &cat_a.id,
        None,
        &reloj,
    );
    assert!(res_a1.avisos_presupuesto.is_empty());
    verificar_avance_mes(
        &repo_a,
        &reloj,
        "USD",
        "799.60",
        80,
        EstadoPresupuesto::EnOrden,
        None,
    );

    // Al completar 800.00 USD exactos cruza el umbral y emite un único aviso.
    let res_a2 = registrar_gasto_en_sqlite(
        &mut repo_a,
        cta_usd.id(),
        "0.40",
        "2026-11-06",
        &cat_a.id,
        None,
        &reloj,
    );
    assert_eq!(res_a2.avisos_presupuesto.len(), 1);
    assert_eq!(
        res_a2.avisos_presupuesto[0].tipo,
        TipoAvisoPresupuesto::CercaDelLimite
    );
    assert_eq!(res_a2.avisos_presupuesto[0].porcentaje_mostrado, 80);
    assert_eq!(res_a2.avisos_presupuesto[0].monto_excedido, None);
    verificar_avance_mes(
        &repo_a,
        &reloj,
        "USD",
        "800.00",
        80,
        EstadoPresupuesto::CercaDelLimite,
        None,
    );

    // Un gasto más dentro del mismo estado no repite el aviso.
    let res_a3 = registrar_gasto_en_sqlite(
        &mut repo_a,
        cta_usd.id(),
        "10.00",
        "2026-11-07",
        &cat_a.id,
        None,
        &reloj,
    );
    assert!(res_a3.avisos_presupuesto.is_empty());
    verificar_avance_mes(
        &repo_a,
        &reloj,
        "USD",
        "810.00",
        81,
        EstadoPresupuesto::CercaDelLimite,
        None,
    );

    // Escenario B: presupuesto de 60000.00 VES con umbral del 80%.
    let mut repo_b = RepositorioSqlite::inicializar(dir.join("escenario_b.sqlite")).unwrap();
    ejecutar_cambiar_moneda_base(&mut repo_b, "VES", "disp-a", &reloj, &GeneradorUuid).unwrap();
    let cta_ves = ejecutar_crear_cuenta_con_puertos(
        &mut repo_b,
        "Bolívares",
        "efectivo",
        "VES",
        "100000.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat_b = crear_categoria_jerarquica_app(
        &mut repo_b,
        "Mercado mensual",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto_app(
        &mut repo_b,
        &cat_b.id,
        "60000.00",
        "VES",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    // Gastar exactamente el límite marca 100% sin excederlo.
    let res_b1 = registrar_gasto_en_sqlite(
        &mut repo_b,
        cta_ves.id(),
        "60000.00",
        "2026-11-05",
        &cat_b.id,
        None,
        &reloj,
    );
    assert_eq!(res_b1.avisos_presupuesto.len(), 1);
    assert_eq!(
        res_b1.avisos_presupuesto[0].tipo,
        TipoAvisoPresupuesto::CercaDelLimite
    );
    assert_eq!(res_b1.avisos_presupuesto[0].porcentaje_mostrado, 100);
    assert_eq!(res_b1.avisos_presupuesto[0].monto_excedido, None);
    verificar_avance_ves(
        &repo_b,
        &reloj,
        "60000.00",
        100,
        EstadoPresupuesto::CercaDelLimite,
        None,
    );

    // Superar el límite por 0.01 VES dispara el aviso de exceso.
    let res_b2 = registrar_gasto_en_sqlite(
        &mut repo_b,
        cta_ves.id(),
        "0.01",
        "2026-11-06",
        &cat_b.id,
        None,
        &reloj,
    );
    assert_eq!(res_b2.avisos_presupuesto.len(), 1);
    assert_eq!(
        res_b2.avisos_presupuesto[0].tipo,
        TipoAvisoPresupuesto::Excedido
    );
    assert_eq!(res_b2.avisos_presupuesto[0].porcentaje_mostrado, 100);
    assert_eq!(
        res_b2.avisos_presupuesto[0].monto_excedido,
        Some(monto_ves("0.01"))
    );
    verificar_avance_ves(
        &repo_b,
        &reloj,
        "60000.01",
        100,
        EstadoPresupuesto::Excedido,
        Some("0.01"),
    );

    // Otro gasto cuando ya está excedido no emite otro aviso.
    let res_b3 = registrar_gasto_en_sqlite(
        &mut repo_b,
        cta_ves.id(),
        "1.00",
        "2026-11-07",
        &cat_b.id,
        None,
        &reloj,
    );
    assert!(res_b3.avisos_presupuesto.is_empty());
    verificar_avance_ves(
        &repo_b,
        &reloj,
        "60001.01",
        100,
        EstadoPresupuesto::Excedido,
        Some("1.01"),
    );

    drop(repo_a);
    drop(repo_b);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
/// Verifica que los ajustes actualicen avance e informe conservando intactos los eventos previos.
fn sqlite_ajustes_actualizan_avance_e_informe_sin_reescribir_eventos() {
    let dir = std::env::temp_dir().join(format!("cc-entrega9-ajustes-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut repo = RepositorioSqlite::inicializar(dir.join("ajustes.sqlite")).unwrap();
    let reloj = RelojEditablePrueba::nuevo("2026-11-15T12:00:00Z");

    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Dólares",
        "efectivo",
        "USD",
        "1000.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat = crear_categoria_jerarquica_app(
        &mut repo,
        "Servicios hogar",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto_app(
        &mut repo,
        &cat.id,
        "100.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let res_inicial = registrar_gasto_en_sqlite(
        &mut repo,
        cta_usd.id(),
        "50.00",
        "2026-11-05",
        &cat.id,
        None,
        &reloj,
    );
    let mov_id = res_inicial.detalle.movimientos[0].id.clone();
    verificar_avance_mes(
        &repo,
        &reloj,
        "USD",
        "50.00",
        50,
        EstadoPresupuesto::EnOrden,
        None,
    );

    let eventos_antes = repo.obtener_eventos().unwrap();

    // Corrige el gasto a 85.00 USD agregando solo un evento nuevo.
    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        cta_usd.id(),
        &mov_id,
        "85.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let eventos_tras_subir = repo.obtener_eventos().unwrap();
    assert_eq!(eventos_tras_subir.len(), eventos_antes.len() + 1);
    assert!(eventos_tras_subir.starts_with(&eventos_antes));

    verificar_avance_mes(
        &repo,
        &reloj,
        "USD",
        "85.00",
        85,
        EstadoPresupuesto::CercaDelLimite,
        None,
    );
    let informe_subido =
        consultar_informe_gastos_app(&repo, Some("2026-11-01"), Some("2026-11-30"), None, &reloj)
            .unwrap();
    assert_eq!(
        informe_subido.total_general_en_base,
        Some(monto_en("85.00", "USD"))
    );
    assert_eq!(informe_subido.cantidad_gastos, 1);
    assert_eq!(informe_subido.categorias.len(), 1);
    assert_eq!(
        informe_subido.categorias[0].total_en_base,
        Some(monto_en("85.00", "USD"))
    );
    assert_eq!(
        informe_subido.categorias[0]
            .presupuesto
            .as_ref()
            .unwrap()
            .resultado,
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: monto_en("85.00", "USD"),
            porcentaje_mostrado: 85,
            estado: EstadoPresupuesto::CercaDelLimite,
            monto_excedido: None,
        }
    );

    // Anula el gasto corrigiendo a 0.00 USD sin reescribir eventos anteriores.
    ejecutar_corregir_movimiento_con_puertos(
        &mut repo,
        cta_usd.id(),
        &mov_id,
        "0.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    let eventos_tras_anular = repo.obtener_eventos().unwrap();
    assert_eq!(eventos_tras_anular.len(), eventos_tras_subir.len() + 1);
    assert!(eventos_tras_anular.starts_with(&eventos_tras_subir));
    assert!(eventos_tras_anular.starts_with(&eventos_antes));

    verificar_avance_mes(
        &repo,
        &reloj,
        "USD",
        "0.00",
        0,
        EstadoPresupuesto::EnOrden,
        None,
    );
    let informe_anulado =
        consultar_informe_gastos_app(&repo, Some("2026-11-01"), Some("2026-11-30"), None, &reloj)
            .unwrap();
    assert_eq!(
        informe_anulado.total_general_en_base,
        Some(monto_en("0.00", "USD"))
    );
    assert_eq!(informe_anulado.cantidad_gastos, 0);
    assert_eq!(informe_anulado.categorias.len(), 1);
    assert_eq!(
        informe_anulado.categorias[0].total_en_base,
        Some(monto_en("0.00", "USD"))
    );
    assert_eq!(
        informe_anulado.categorias[0]
            .presupuesto
            .as_ref()
            .unwrap()
            .resultado,
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: monto_en("0.00", "USD"),
            porcentaje_mostrado: 0,
            estado: EstadoPresupuesto::EnOrden,
            monto_excedido: None,
        }
    );

    drop(repo);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
/// Verifica que tasas faltantes no bloquean el gasto y omiten porcentajes en avance e informe.
fn sqlite_tasas_faltantes_no_bloquean_y_omiten_porcentaje_en_avance_e_informe() {
    let dir = std::env::temp_dir().join(format!(
        "cc-entrega9-tasas-faltantes-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut repo = RepositorioSqlite::inicializar(dir.join("tasas_faltantes.sqlite")).unwrap();
    let reloj = RelojEditablePrueba::nuevo("2026-11-20T12:00:00Z");

    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Dólares",
        "efectivo",
        "USD",
        "500.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cta_eur = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Euros",
        "efectivo",
        "EUR",
        "500.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat = crear_categoria_jerarquica_app(
        &mut repo,
        "Viajes",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto_app(
        &mut repo,
        &cat.id,
        "100.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    // Registra un gasto en USD y otro en EUR sin tasa de cambio.
    registrar_gasto_en_sqlite(
        &mut repo,
        cta_usd.id(),
        "20.00",
        "2026-11-10",
        &cat.id,
        None,
        &reloj,
    );
    let res_eur = registrar_gasto_en_sqlite(
        &mut repo,
        cta_eur.id(),
        "30.00",
        "2026-11-12",
        &cat.id,
        None,
        &reloj,
    );
    assert_eq!(res_eur.detalle.movimientos.len(), 1);
    assert!(res_eur.avisos_presupuesto.is_empty());

    // Comprueba que el avance quede pendiente sin emitir porcentaje ni estado.
    let avances = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
    assert_eq!(avances.len(), 1);
    match &avances[0].resultado {
        ResultadoAvancePresupuesto::PendientePorTasasFaltantes {
            tasas_faltantes,
            subtotales_por_moneda,
        } => {
            assert_eq!(tasas_faltantes.len(), 1);
            assert_eq!(tasas_faltantes[0].origen, "EUR");
            assert_eq!(tasas_faltantes[0].destino, "USD");
            assert_eq!(tasas_faltantes[0].fecha, "2026-11-12");
            assert_eq!(subtotales_por_moneda.len(), 2);
        }
        ResultadoAvancePresupuesto::Calculado { .. } => {
            panic!("No debe calcular porcentaje cuando falta la tasa EUR -> USD");
        }
    }

    let avance_json = serde_json::to_value(&avances[0].resultado).unwrap();
    assert_eq!(avance_json["tipo"], "pendiente_por_tasas_faltantes");
    assert!(avance_json.get("porcentajeMostrado").is_none());
    assert!(avance_json.get("estado").is_none());
    assert!(avance_json.get("montoExcedido").is_none());
    assert_eq!(avance_json["tasasFaltantes"][0]["origen"], "EUR");
    assert_eq!(avance_json["tasasFaltantes"][0]["destino"], "USD");
    assert_eq!(avance_json["tasasFaltantes"][0]["fecha"], "2026-11-12");
    assert_eq!(
        avance_json["subtotalesPorMoneda"].as_array().unwrap().len(),
        2
    );

    // Verifica que el informe omita el total general y liste subtotales separados.
    let informe =
        consultar_informe_gastos_app(&repo, Some("2026-11-01"), Some("2026-11-30"), None, &reloj)
            .unwrap();
    assert_eq!(informe.total_general_en_base, None);
    assert_eq!(informe.cantidad_gastos, 2);
    assert_eq!(informe.tasas_faltantes.len(), 1);
    assert_eq!(informe.tasas_faltantes[0].origen, "EUR");
    assert_eq!(informe.tasas_faltantes[0].destino, "USD");
    assert_eq!(informe.tasas_faltantes[0].fecha, "2026-11-12");
    assert_eq!(informe.subtotales_generales_por_moneda.len(), 2);
    assert!(
        informe
            .subtotales_generales_por_moneda
            .iter()
            .any(|s| s.codigo == "EUR" && s.subtotal == "30.00")
    );
    assert!(
        informe
            .subtotales_generales_por_moneda
            .iter()
            .any(|s| s.codigo == "USD" && s.subtotal == "20.00")
    );

    assert_eq!(informe.categorias.len(), 1);
    assert_eq!(informe.categorias[0].total_en_base, None);
    assert_eq!(informe.categorias[0].tasas_faltantes.len(), 1);
    assert_eq!(informe.categorias[0].subtotales_por_moneda.len(), 2);
    assert!(matches!(
        informe.categorias[0]
            .presupuesto
            .as_ref()
            .unwrap()
            .resultado,
        ResultadoAvancePresupuesto::PendientePorTasasFaltantes { .. }
    ));

    drop(repo);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
/// Verifica que los cambios de mes conservan límites históricos y aíslan los gastos.
fn sqlite_cambios_de_mes_conservan_limites_y_aislan_gastos() {
    let dir = std::env::temp_dir().join(format!("cc-entrega9-meses-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut repo = RepositorioSqlite::inicializar(dir.join("meses.sqlite")).unwrap();
    let mut reloj = RelojEditablePrueba::nuevo("2026-11-15T12:00:00Z");

    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Dólares",
        "efectivo",
        "USD",
        "1000.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat = crear_categoria_jerarquica_app(
        &mut repo,
        "Entretenimiento propio",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();

    // Noviembre: define límite de 100.00 USD y gasta 85.00 USD.
    definir_presupuesto_app(
        &mut repo,
        &cat.id,
        "100.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    registrar_gasto_en_sqlite(
        &mut repo,
        cta_usd.id(),
        "85.00",
        "2026-11-15",
        &cat.id,
        None,
        &reloj,
    );

    // Diciembre: sube el límite a 200.00 USD y gasta 50.00 USD.
    reloj.fijar("2026-12-10T12:00:00Z");
    cambiar_presupuesto_app(
        &mut repo,
        &cat.id,
        "200.00",
        "USD",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    registrar_gasto_en_sqlite(
        &mut repo,
        cta_usd.id(),
        "50.00",
        "2026-12-10",
        &cat.id,
        None,
        &reloj,
    );

    // Noviembre conserva el límite de 100.00 USD y sus 85.00 USD gastados.
    let nov = consultar_avance_presupuestos_mes(&repo, Some("2026-11"), &reloj).unwrap();
    assert_eq!(nov.len(), 1);
    assert_eq!(nov[0].presupuesto.monto, monto_en("100.00", "USD"));
    assert_eq!(
        nov[0].resultado,
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: monto_en("85.00", "USD"),
            porcentaje_mostrado: 85,
            estado: EstadoPresupuesto::CercaDelLimite,
            monto_excedido: None,
        }
    );

    // Diciembre usa el nuevo límite de 200.00 USD y sus 50.00 USD gastados.
    let dic = consultar_avance_presupuestos_mes(&repo, Some("2026-12"), &reloj).unwrap();
    assert_eq!(dic.len(), 1);
    assert_eq!(dic[0].presupuesto.monto, monto_en("200.00", "USD"));
    assert_eq!(
        dic[0].resultado,
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: monto_en("50.00", "USD"),
            porcentaje_mostrado: 25,
            estado: EstadoPresupuesto::EnOrden,
            monto_excedido: None,
        }
    );

    // Enero hereda automáticamente el límite vigente de 200.00 USD sin gastos.
    let ene = consultar_avance_presupuestos_mes(&repo, Some("2027-01"), &reloj).unwrap();
    assert_eq!(ene.len(), 1);
    assert_eq!(ene[0].presupuesto.monto, monto_en("200.00", "USD"));
    assert_eq!(
        ene[0].resultado,
        ResultadoAvancePresupuesto::Calculado {
            gastado_en_base: monto_en("0.00", "USD"),
            porcentaje_mostrado: 0,
            estado: EstadoPresupuesto::EnOrden,
            monto_excedido: None,
        }
    );

    drop(repo);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
/// Verifica que una categoría archivada impide borrarse y aparece solo si tuvo gastos.
fn sqlite_categoria_archivada_impide_eliminacion_y_aparece_solo_con_gastos() {
    let dir = std::env::temp_dir().join(format!("cc-entrega9-archivada-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut repo = RepositorioSqlite::inicializar(dir.join("archivada.sqlite")).unwrap();
    let reloj = RelojEditablePrueba::nuevo("2026-11-10T12:00:00Z");

    let cta_usd = ejecutar_crear_cuenta_con_puertos(
        &mut repo,
        "Dólares",
        "efectivo",
        "USD",
        "1000.00",
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    let cat = crear_categoria_jerarquica_app(
        &mut repo,
        "Viaje pasado",
        "gasto",
        None,
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    definir_presupuesto_app(
        &mut repo,
        &cat.id,
        "100.00",
        "USD",
        Some(80),
        "disp-a",
        &reloj,
        &GeneradorUuid,
    )
    .unwrap();
    registrar_gasto_en_sqlite(
        &mut repo,
        cta_usd.id(),
        "45.00",
        "2026-11-10",
        &cat.id,
        None,
        &reloj,
    );

    // Impide eliminar porque la categoría ya tiene presupuesto y gasto registrado.
    let err_eliminar =
        eliminar_categoria_jerarquica(&mut repo, &cat.id, "disp-a", &reloj, &GeneradorUuid)
            .unwrap_err();
    asegurar_error_claro(&err_eliminar, "categoria");

    archivar_categoria_jerarquica(&mut repo, &cat.id, "disp-a", &reloj, &GeneradorUuid).unwrap();

    // En noviembre aparece marcada como archivada porque conserva su gasto histórico.
    let informe_nov =
        consultar_informe_gastos_app(&repo, Some("2026-11-01"), Some("2026-11-30"), None, &reloj)
            .unwrap();
    assert_eq!(informe_nov.categorias.len(), 1);
    assert_eq!(informe_nov.categorias[0].categoria_id, cat.id);
    assert!(informe_nov.categorias[0].archivada);
    assert_eq!(
        informe_nov.categorias[0].total_en_base,
        Some(monto_en("45.00", "USD"))
    );
    assert_eq!(
        informe_nov.total_general_en_base,
        Some(monto_en("45.00", "USD"))
    );

    // En diciembre se oculta porque está archivada y no tiene gastos.
    let informe_dic =
        consultar_informe_gastos_app(&repo, Some("2026-12-01"), Some("2026-12-31"), None, &reloj)
            .unwrap();
    assert!(informe_dic.categorias.is_empty());
    assert_eq!(informe_dic.cantidad_gastos, 0);

    drop(repo);
    let _ = std::fs::remove_dir_all(&dir);
}
