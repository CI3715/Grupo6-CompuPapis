use super::*;
use rusqlite::Connection;

#[test]
fn integridad_bd_sin_problemas() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    let banco = cuenta(&mut repo, "Banco", "USD");

    movimiento(
        &mut repo,
        &banco,
        "ingreso",
        "50.00",
        "2026-10-15",
        "Salario",
        "Pago",
    );

    let antes = repo.obtener_eventos().unwrap();
    let dispositivo = repo.dispositivo_id().unwrap();

    let usuario = uuid::Uuid::new_v4().to_string();
    let mut grupos = repo.para_usuario(&usuario).unwrap();

    grupos.guardar_moneda_grupo("viaje", "USD").unwrap();

    grupos
        .encolar_gasto("gasto1", "viaje", "Taxi", "10.00", "{}")
        .unwrap();

    let cola = serde_json::to_value(grupos.listar_cola_gastos().unwrap()).unwrap();

    drop(grupos);
    drop(repo);

    // Abrimos de nuevo la bd para ver que todo siga igual
    let repo = dir.abrir();
    let grupos = repo.para_usuario(&usuario).unwrap();

    assert_eq!(repo.obtener_eventos().unwrap(), antes);
    assert_eq!(repo.dispositivo_id().unwrap(), dispositivo);

    let otra = serde_json::to_value(grupos.listar_cola_gastos().unwrap()).unwrap();

    assert_eq!(cola, otra);
}

#[test]
fn integridad_falta_tabla() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    cuenta(&mut repo, "Banco", "USD");

    let antes = repo.obtener_eventos().unwrap();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Simulamos que se perdio una tabla
    conn.execute_batch("DROP TABLE monedas_grupos;").unwrap();

    drop(conn);

    let resp = RepositorioSqlite::inicializar(ruta.clone());
    let error = resp.err().unwrap();

    assert!(error.contains("monedas_grupos"));

    // El libro no se debe modificar por este error
    assert_eq!(repo.obtener_eventos().unwrap(), antes);

    let conn = Connection::open(&ruta).unwrap();

    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master
         WHERE type = 'table' AND name = 'monedas_grupos'",
            [],
            |fila| fila.get(0),
        )
        .unwrap();

    assert_eq!(n, 0);
}

#[test]
fn integridad_tabla_con_otra_estructura() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    drop(repo);

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Dejamos una tabla sin su clave primaria
    conn.execute_batch(
        "
        DROP TABLE cuentas_grupos;
        CREATE TABLE cuentas_grupos (
            grupo_id TEXT,
            cuenta_id TEXT NOT NULL
        );
    ",
    )
    .unwrap();

    drop(conn);

    let resp = RepositorioSqlite::inicializar(ruta);
    let error = resp.err().unwrap();

    assert!(error.contains("cuentas_grupos"));
}

#[test]
fn integridad_falta_trigger() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    cuenta(&mut repo, "Banco", "USD");

    let antes = repo.obtener_eventos().unwrap();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Quitamos el trigger que protege los eventos
    conn.execute_batch("DROP TRIGGER impedir_modificar_eventos;")
        .unwrap();

    drop(conn);

    let resp = RepositorioSqlite::inicializar(ruta);
    let error = resp.err().unwrap();

    assert!(error.contains("impedir_modificar_eventos"));

    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn integridad_trigger_modificado() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    drop(repo);

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // El trigger sigue existiendo pero ya no protege los eventos
    conn.execute_batch(
        "
        DROP TRIGGER impedir_eliminar_eventos;

        CREATE TRIGGER impedir_eliminar_eventos
        BEFORE DELETE ON eventos_libro
        BEGIN
            SELECT 1;
        END;
    ",
    )
    .unwrap();

    drop(conn);

    let resp = RepositorioSqlite::inicializar(ruta);
    let error = resp.err().unwrap();

    assert!(error.contains("impedir_eliminar_eventos"));
}

#[test]
fn integridad_faltan_tablas_del_usuario() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let id = uuid::Uuid::new_v4();
    let usuario = id.to_string();

    let mut grupos = repo.para_usuario(&usuario).unwrap();

    grupos
        .encolar_gasto("gasto1", "viaje", "Taxi", "10.00", "{}")
        .unwrap();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    let tabla = format!("monedas_grupos_{}", id.simple());

    conn.execute_batch(&format!("DROP TABLE {};", tabla))
        .unwrap();

    drop(conn);

    let resp = repo.para_usuario(&usuario);
    let error = resp.err().unwrap();

    assert!(error.contains("Faltan tablas"));

    // Los gastos que teniamos en la cola siguen ahi
    let cola = grupos.listar_cola_gastos().unwrap();

    assert_eq!(cola.len(), 1);

    // Un usuario distinto puede seguir entrando
    let otro = uuid::Uuid::new_v4().to_string();

    assert!(repo.para_usuario(&otro).is_ok());
}

#[test]
fn integridad_cursor_invalido() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let id = uuid::Uuid::new_v4();
    let usuario = id.to_string();

    repo.para_usuario(&usuario).unwrap();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    let tabla = format!("estado_sincronizacion_{}", id.simple());

    // Ponemos un cursor que no deberiamos tener
    conn.execute(
        &format!(
            "INSERT INTO {} (clave, valor)
                  VALUES ('ultimo_cursor', '-1')",
            tabla
        ),
        [],
    )
    .unwrap();

    let resp = repo.para_usuario(&usuario);
    let error = resp.err().unwrap();

    assert!(error.contains("cursor"));

    // Vemos que la comprobacion no haya cambiado el valor
    let valor: String = conn
        .query_row(
            &format!("SELECT valor FROM {} WHERE clave = 'ultimo_cursor'", tabla),
            [],
            |fila| fila.get(0),
        )
        .unwrap();

    assert_eq!(valor, "-1");

    // Probamos tambien con un cursor que no sea un numero
    conn.execute(
        &format!(
            "UPDATE {} SET valor = 'texto'
                  WHERE clave = 'ultimo_cursor'",
            tabla
        ),
        [],
    )
    .unwrap();

    assert!(repo.para_usuario(&usuario).is_err());
}

#[test]
fn integridad_moneda_de_parte_pendiente() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let id = uuid::Uuid::new_v4();
    let usuario = id.to_string();

    let mut grupos = repo.para_usuario(&usuario).unwrap();

    let parte = EventoCambioRecibido {
        id: "parte1".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "viaje".into(),
        grupo_nombre: "Viaje".into(),
        gasto_id: "gasto1".into(),
        concepto: "Comida".into(),
        fecha: "2026-10-20".into(),
        moneda: "USD".into(),
        monto_parte: "5.00".into(),
        incluye_centimos_redondeo: false,
    };

    grupos.aplicar_lote_cambios(1, vec![parte]).unwrap();

    assert!(repo.para_usuario(&usuario).is_ok());

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    let tabla = format!("monedas_grupos_{}", id.simple());

    // Cambiamos la moneda del grupo pero no la de la parte
    conn.execute(
        &format!(
            "UPDATE {} SET moneda = 'EUR'
                  WHERE grupo_id = 'viaje'",
            tabla
        ),
        [],
    )
    .unwrap();

    let resp = repo.para_usuario(&usuario);
    let error = resp.err().unwrap();

    assert!(error.contains("moneda"));

    let partes = grupos.listar_pendientes_aplicar().unwrap();

    assert_eq!(partes.len(), 1);
    assert_eq!(partes[0].moneda, "USD");
}

#[test]
fn integridad_gasto_en_cola_invalido() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let id = uuid::Uuid::new_v4();
    let usuario = id.to_string();

    let mut grupos = repo.para_usuario(&usuario).unwrap();

    grupos
        .encolar_gasto("gasto1", "viaje", "Taxi", "10.00", "{}")
        .unwrap();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    let tabla = format!("cola_gastos_{}", id.simple());

    // Ponemos un estado que no usamos en la cola
    conn.execute(
        &format!(
            "UPDATE {} SET estado = 'otro'
                  WHERE clave = 'gasto1'",
            tabla
        ),
        [],
    )
    .unwrap();

    let resp = repo.para_usuario(&usuario);
    let error = resp.err().unwrap();

    assert!(error.contains("cola de gastos"));

    // Ahora dejamos bien el estado pero dañamos los datos
    conn.execute(
        &format!(
            "UPDATE {} SET estado = 'pendiente',
                  datos_json = 'texto'
                  WHERE clave = 'gasto1'",
            tabla
        ),
        [],
    )
    .unwrap();

    assert!(repo.para_usuario(&usuario).is_err());

    // No deberia haberse eliminado el gasto
    assert_eq!(grupos.listar_cola_gastos().unwrap().len(), 1);
}
