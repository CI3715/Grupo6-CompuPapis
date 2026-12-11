use super::*;
use rusqlite::Connection;
use std::sync::{Arc, Barrier, mpsc};
use std::thread;
use std::time::Duration;

fn parte(id: &str, cursor: i64) -> EventoCambioRecibido {
    EventoCambioRecibido {
        id: id.into(),
        cursor,
        tipo: "gasto_grupo".into(),
        grupo_id: "viaje".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: format!("gasto-{}", id),
        concepto: "Comida".into(),
        fecha: "2026-10-20".into(),
        moneda: "USD".into(),
        monto_parte: "10.00".into(),
        incluye_centimos_redondeo: false,
    }
}

#[test]
fn leer_mientras_guardamos() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco", "USD");

    let ruta = dir.0.join("libro.sqlite");
    let mut conn = Connection::open(&ruta).unwrap();

    let modo: String = conn
        .query_row("PRAGMA journal_mode", [], |fila| fila.get(0))
        .unwrap();

    assert_eq!(modo, "wal");

    // Dejamos una consulta abierta
    let tx = conn.transaction().unwrap();

    let sql = "SELECT COUNT(*) FROM eventos_libro
               WHERE tipo = 'MovimientoRegistrado'";

    let antes: i64 = tx.query_row(sql, [], |fila| fila.get(0)).unwrap();

    assert_eq!(antes, 0);

    // Guardamos un movimiento desde otra conexion
    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "30.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );

    let n: i64 = tx.query_row(sql, [], |fila| fila.get(0)).unwrap();

    // La consulta anterior sigue viendo los mismos datos
    assert_eq!(n, antes);

    tx.commit().unwrap();

    let n: i64 = conn.query_row(sql, [], |fila| fila.get(0)).unwrap();

    assert_eq!(n, 1);

    let detalle = ejecutar_obtener_detalle_cuenta(&repo, &banco).unwrap();

    assert_eq!(detalle.saldo_actual, "130.00");
}

#[test]
fn esperar_otra_escritura() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let usuario = uuid::Uuid::new_v4().to_string();
    let mut grupos = repo.para_usuario(&usuario).unwrap();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    conn.execute_batch("BEGIN IMMEDIATE;").unwrap();

    let (envio, recibir) = mpsc::channel();

    // Tratamos de guardar desde otro hilo mientras la bd esta ocupada
    let hilo = thread::spawn(move || {
        let resp = grupos.aplicar_lote_cambios(1, vec![parte("parte1", 1)]);

        envio.send(resp).unwrap();
    });

    let antes = recibir.recv_timeout(Duration::from_millis(100));

    // Liberamos la bd para que pueda continuar el otro hilo
    conn.execute_batch("COMMIT;").unwrap();

    assert!(matches!(antes, Err(mpsc::RecvTimeoutError::Timeout)));

    let resp = recibir.recv().unwrap();

    assert!(resp.is_ok());

    hilo.join().unwrap();

    let grupos = repo.para_usuario(&usuario).unwrap();

    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), 1);
    assert_eq!(grupos.listar_pendientes_aplicar().unwrap().len(), 1);
}

#[test]
fn bd_ocupada_por_mucho_tiempo() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let usuario = uuid::Uuid::new_v4().to_string();
    let mut grupos = repo.para_usuario(&usuario).unwrap();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    conn.execute_batch("BEGIN IMMEDIATE;").unwrap();

    let p = parte("parte1", 1);

    // No soltamos el bloqueo mientras se intenta guardar
    let resp = grupos.aplicar_lote_cambios(1, vec![p.clone()]);

    let error = resp.unwrap_err();

    assert!(error.contains("ocupada"));

    conn.execute_batch("ROLLBACK;").unwrap();

    // Como no pudo guardar nada el cursor sigue en 0
    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), 0);
    assert!(grupos.listar_pendientes_aplicar().unwrap().is_empty());

    // Ahora que la bd esta libre volvemos a intentar
    grupos.aplicar_lote_cambios(1, vec![p]).unwrap();

    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), 1);
    assert_eq!(grupos.listar_pendientes_aplicar().unwrap().len(), 1);
}

#[test]
fn guardar_movimiento_y_sincronizar() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco", "USD");

    let usuario = uuid::Uuid::new_v4().to_string();
    let mut grupos = repo.para_usuario(&usuario).unwrap();

    grupos.guardar_moneda_grupo("viaje", "USD").unwrap();
    grupos
        .elegir_cuenta_grupo_verificada("viaje", &banco)
        .unwrap();

    let barrera = Arc::new(Barrier::new(3));

    let mut otro = repo.clone();
    let cuenta_id = banco.clone();
    let b = barrera.clone();

    // En este hilo registramos un ingreso
    let hilo1 = thread::spawn(move || {
        b.wait();

        movimiento(
            &mut otro,
            &cuenta_id,
            "ingreso",
            "30.00",
            "2026-10-15",
            "Salario",
            "Pago",
        );
    });

    let mut grupo1 = grupos.clone();
    let b = barrera.clone();

    // Los otros 2 hilos reciben el mismo gasto
    let hilo2 = thread::spawn(move || {
        b.wait();

        grupo1
            .aplicar_lote_cambios(1, vec![parte("parte1", 1)])
            .unwrap()
    });

    let mut grupo2 = grupos.clone();
    let b = barrera.clone();

    let hilo3 = thread::spawn(move || {
        b.wait();

        grupo2
            .aplicar_lote_cambios(1, vec![parte("parte1", 1)])
            .unwrap()
    });

    hilo1.join().unwrap();

    let n1 = hilo2.join().unwrap();
    let n2 = hilo3.join().unwrap();

    // Aunque recibimos el gasto 2 veces solo debe aplicarse una vez
    assert_eq!(n1 + n2, 1);

    let eventos = repo.obtener_eventos().unwrap();

    let mut gastos = 0;
    let mut movimientos = 0;

    for e in eventos {
        if e.tipo == "GastoDeGrupoAplicado" {
            gastos += 1;
        }

        if e.tipo == "MovimientoRegistrado" {
            movimientos += 1;
        }
    }

    assert_eq!(gastos, 1);
    assert_eq!(movimientos, 1);

    // Teniamos 100, entraron 30 y salieron 10
    let detalle = ejecutar_obtener_detalle_cuenta(&repo, &banco).unwrap();

    assert_eq!(detalle.saldo_actual, "120.00");
    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), 1);
    assert!(grupos.listar_pendientes_aplicar().unwrap().is_empty());
}

#[test]
fn no_retroceder_cursor() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let usuario = uuid::Uuid::new_v4().to_string();
    let mut grupos = repo.para_usuario(&usuario).unwrap();

    let p1 = parte("parte1", 1);
    let p2 = parte("parte2", 2);

    grupos
        .aplicar_lote_cambios(2, vec![p1.clone(), p2])
        .unwrap();

    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), 2);

    // Recibimos otra vez un lote que era anterior
    grupos.aplicar_lote_cambios(1, vec![p1]).unwrap();

    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), 2);
    assert_eq!(grupos.listar_pendientes_aplicar().unwrap().len(), 2);

    assert!(grupos.aplicar_lote_cambios(-1, vec![]).is_err());

    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), 2);

    // El usuario si puede reiniciar el cursor cuando quiera
    grupos.reiniciar_cursor_sincronizacion().unwrap();

    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), 0);

    assert_eq!(grupos.listar_pendientes_aplicar().unwrap().len(), 2);
}

#[test]
fn guardar_cursor_y_fecha_juntos() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let fecha1 = "2026-11-01T12:00:00Z";
    let fecha2 = "2026-11-02T12:00:00Z";

    repo.aplicar_lote_cambios_con_fecha(1, vec![parte("parte1", 1)], Some(fecha1))
        .unwrap();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Hacemos que falle al tratar de guardar la fecha
    conn.execute_batch(
        "
        CREATE TRIGGER error_fecha
        BEFORE INSERT ON estado_sincronizacion
        WHEN NEW.clave = 'ultima_sincronizacion'
        BEGIN
            SELECT RAISE(ABORT, 'Error de prueba');
        END;
    ",
    )
    .unwrap();

    let resp = repo.aplicar_lote_cambios_con_fecha(2, vec![parte("parte2", 2)], Some(fecha2));

    assert!(resp.is_err());

    assert_eq!(repo.listar_pendientes_aplicar().unwrap().len(), 1);

    // Tampoco deberia haberse guardado el cursor nuevo
    assert_eq!(repo.obtener_cursor_sincronizacion().unwrap(), 1);
    assert_eq!(
        repo.obtener_ultima_sincronizacion().unwrap().as_deref(),
        Some(fecha1)
    );

    conn.execute_batch("DROP TRIGGER error_fecha;").unwrap();

    repo.aplicar_lote_cambios_con_fecha(2, vec![parte("parte2", 2)], Some(fecha2))
        .unwrap();

    assert_eq!(repo.listar_pendientes_aplicar().unwrap().len(), 2);

    assert_eq!(repo.obtener_cursor_sincronizacion().unwrap(), 2);
    assert_eq!(
        repo.obtener_ultima_sincronizacion().unwrap().as_deref(),
        Some(fecha2)
    );

    // No queremos que se vuelvan a guardar los datos anteriores
    repo.aplicar_lote_cambios_con_fecha(1, vec![parte("parte1", 1)], Some(fecha1))
        .unwrap();

    assert_eq!(repo.obtener_cursor_sincronizacion().unwrap(), 2);
    assert_eq!(
        repo.obtener_ultima_sincronizacion().unwrap().as_deref(),
        Some(fecha2)
    );
}
