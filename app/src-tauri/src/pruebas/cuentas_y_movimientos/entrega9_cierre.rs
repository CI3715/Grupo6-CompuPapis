//! Pruebas de cierre para comandos Tauri de la Entrega 9 y sus contratos de respuesta.

use crate::domain::{ErrorDominio, Reloj};
use crate::sqlite_repo::RepositorioSqlite;
use crate::{
    AppState, cambiar_presupuesto, consultar_avance_presupuestos, consultar_gasto_mensual_categoria,
    consultar_informe_gastos_por_categoria, crear_categoria_jerarquica, crear_cuenta,
    definir_presupuesto, listar_presupuestos, quitar_presupuesto, registrar_movimiento,
};
use chrono::{DateTime, Local, Utc};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

/// Reloj editable en memoria para controlar fechas en pruebas futuras.
#[allow(dead_code)]
struct RelojEditablePrueba {
    actual: DateTime<Utc>,
}

#[allow(dead_code)]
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
    assert_eq!(
        fila_padre["presupuesto"]["limite"]["cantidad"],
        "200.00"
    );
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

    let err_mes_listar =
        listar_presupuestos(app.state(), Some("2026-13".to_string())).unwrap_err();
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
