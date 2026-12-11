use super::*;
use rusqlite::Connection;

fn version(conn: &Connection) -> i64 {
    conn.query_row("PRAGMA user_version", [], |fila| fila.get(0))
        .unwrap()
}

fn existe_tabla(conn: &Connection, nombre: &str) -> bool {
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [nombre],
            |fila| fila.get(0),
        )
        .unwrap();

    n > 0
}

#[test]
fn migraciones_bd_nueva() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    assert_eq!(version(&conn), 3);

    let tablas = [
        "eventos_libro",
        "config_local",
        "cuentas_grupos",
        "monedas_grupos",
        "categorias_grupos",
        "pendientes_aplicar",
        "cola_gastos",
        "estado_sincronizacion",
        "sync_personal_lotes_leidos",
        "sync_personal_eventos_enviados",
        "sync_personal_conflictos",
    ];

    // Vemos si se crearon todas las tablas
    for nombre in tablas {
        assert!(existe_tabla(&conn, nombre));
    }

    let dispositivo = repo.dispositivo_id().unwrap();

    assert!(!dispositivo.is_empty());

    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'trigger'
        AND name IN ('impedir_modificar_eventos', 'impedir_eliminar_eventos')",
            [],
            |fila| fila.get(0),
        )
        .unwrap();

    assert_eq!(n, 2);
}

#[test]
fn migraciones_bd_anterior() {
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

    movimiento(
        &mut repo,
        &banco,
        "gasto",
        "20.00",
        "2026-10-20",
        "Alimentación",
        "Comida",
    );

    let eventos = repo.obtener_eventos().unwrap();
    let dispositivo = repo.dispositivo_id().unwrap();

    let usuario = uuid::Uuid::new_v4().to_string();
    let mut grupos = repo.para_usuario(&usuario).unwrap();

    // Dejamos algunos datos de los grupos guardados
    grupos.guardar_moneda_grupo("viaje", "USD").unwrap();
    grupos
        .elegir_cuenta_grupo_verificada("viaje", &banco)
        .unwrap();

    grupos
        .encolar_gasto("gasto1", "viaje", "Taxi", "10.00", "{}")
        .unwrap();

    let parte = EventoCambioRecibido {
        id: "parte1".into(),
        cursor: 1,
        tipo: "gasto_grupo".into(),
        grupo_id: "otro-grupo".into(),
        grupo_nombre: "Otro grupo".into(),
        gasto_id: "gasto2".into(),
        concepto: "Comida".into(),
        fecha: "2026-10-25".into(),
        moneda: "USD".into(),
        monto_parte: "5.00".into(),
        incluye_centimos_redondeo: false,
    };

    grupos.aplicar_lote_cambios(1, vec![parte]).unwrap();

    let cola = serde_json::to_value(grupos.listar_cola_gastos().unwrap()).unwrap();
    let pendientes = serde_json::to_value(grupos.listar_pendientes_aplicar().unwrap()).unwrap();

    let lotes = vec!["lote1".to_string()];
    let ids = vec![eventos[0].id.clone()];

    repo.confirmar_publicacion_sync("destino", &lotes, &ids, "2026-12-01T12:00:00Z")
        .unwrap();

    let leidos = repo.lotes_leidos_destino("destino").unwrap();
    let enviados = repo.eventos_enviados_destino("destino").unwrap();

    drop(grupos);
    drop(repo);

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Simulamos una bd que aun no tiene guardada su version
    conn.execute_batch("PRAGMA user_version = 0;").unwrap();

    drop(conn);

    let repo = dir.abrir();

    assert_eq!(repo.obtener_eventos().unwrap(), eventos);
    assert_eq!(repo.dispositivo_id().unwrap(), dispositivo);

    assert_eq!(repo.lotes_leidos_destino("destino").unwrap(), leidos);
    assert_eq!(repo.eventos_enviados_destino("destino").unwrap(), enviados);

    let grupos = repo.para_usuario(&usuario).unwrap();

    assert_eq!(
        grupos.obtener_moneda_grupo("viaje").unwrap().as_deref(),
        Some("USD")
    );
    assert_eq!(
        grupos.obtener_cuenta_grupo("viaje").unwrap().as_deref(),
        Some(banco.as_str())
    );

    assert_eq!(grupos.obtener_cursor_sincronizacion().unwrap(), 1);

    assert_eq!(
        serde_json::to_value(grupos.listar_cola_gastos().unwrap()).unwrap(),
        cola
    );
    assert_eq!(
        serde_json::to_value(grupos.listar_pendientes_aplicar().unwrap()).unwrap(),
        pendientes
    );

    // Vemos que los datos de otro usuario sigan separados
    let otro = repo
        .para_usuario(&uuid::Uuid::new_v4().to_string())
        .unwrap();

    assert!(otro.listar_cola_gastos().unwrap().is_empty());
    assert!(otro.listar_pendientes_aplicar().unwrap().is_empty());

    let conn = Connection::open(&ruta).unwrap();

    assert_eq!(version(&conn), 3);

    drop(conn);
    drop(grupos);
    drop(otro);
    drop(repo);

    // Si volvemos a abrir no deberia cambiar nada
    let repo = dir.abrir();

    assert_eq!(repo.obtener_eventos().unwrap(), eventos);
    assert_eq!(repo.dispositivo_id().unwrap(), dispositivo);
}

#[test]
fn migrar_desde_version_1() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    cuenta(&mut repo, "Banco", "USD");

    let eventos = repo.obtener_eventos().unwrap();
    let dispositivo = repo.dispositivo_id().unwrap();

    drop(repo);

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Simulamos que solo tenemos las tablas de la primera version
    conn.execute_batch(
        "
        DROP TABLE cuentas_grupos;
        DROP TABLE monedas_grupos;
        DROP TABLE categorias_grupos;
        DROP TABLE pendientes_aplicar;
        DROP TABLE cola_gastos;
        DROP TABLE estado_sincronizacion;
        DROP TABLE sync_personal_lotes_leidos;
        DROP TABLE sync_personal_eventos_enviados;
        DROP TABLE sync_personal_conflictos;

        PRAGMA user_version = 1;
    ",
    )
    .unwrap();

    assert_eq!(version(&conn), 1);

    drop(conn);

    let repo = dir.abrir();

    assert_eq!(repo.obtener_eventos().unwrap(), eventos);
    assert_eq!(repo.dispositivo_id().unwrap(), dispositivo);

    let conn = Connection::open(&ruta).unwrap();

    assert_eq!(version(&conn), 3);

    assert!(existe_tabla(&conn, "cuentas_grupos"));
    assert!(existe_tabla(&conn, "cola_gastos"));
    assert!(existe_tabla(&conn, "sync_personal_conflictos"));
}

#[test]
fn migrar_desde_version_2() {
    let dir = LibroPrueba::nuevo();
    let repo = dir.abrir();

    let usuario = uuid::Uuid::new_v4().to_string();
    let mut grupos = repo.para_usuario(&usuario).unwrap();

    grupos.guardar_moneda_grupo("viaje", "USD").unwrap();
    grupos
        .encolar_gasto("gasto1", "viaje", "Taxi", "15.00", "{}")
        .unwrap();

    let cola = serde_json::to_value(grupos.listar_cola_gastos().unwrap()).unwrap();

    drop(grupos);
    drop(repo);

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Ahora dejamos pendiente solamente la ultima migracion
    conn.execute_batch(
        "
        DROP TABLE sync_personal_lotes_leidos;
        DROP TABLE sync_personal_eventos_enviados;
        DROP TABLE sync_personal_conflictos;

        PRAGMA user_version = 2;
    ",
    )
    .unwrap();

    drop(conn);

    let repo = dir.abrir();
    let grupos = repo.para_usuario(&usuario).unwrap();

    assert_eq!(
        serde_json::to_value(grupos.listar_cola_gastos().unwrap()).unwrap(),
        cola
    );

    let conn = Connection::open(&ruta).unwrap();

    assert_eq!(version(&conn), 3);

    assert!(existe_tabla(&conn, "sync_personal_lotes_leidos"));
    assert!(existe_tabla(&conn, "sync_personal_eventos_enviados"));
    assert!(existe_tabla(&conn, "sync_personal_conflictos"));
}

#[test]
fn migracion_con_error() {
    let dir = LibroPrueba::nuevo();

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Creamos un indice con el mismo nombre de una tabla de la migracion 3
    conn.execute_batch(
        "
        CREATE TABLE auxiliar (id TEXT);
        INSERT INTO auxiliar VALUES ('prueba');
        CREATE INDEX sync_personal_conflictos ON auxiliar(id);
    ",
    )
    .unwrap();

    drop(conn);

    let resp = RepositorioSqlite::inicializar(ruta.clone());

    assert!(resp.is_err());

    let conn = Connection::open(&ruta).unwrap();

    // Si fallo la migracion 3 tampoco deben quedar guardadas las otras 2
    assert_eq!(version(&conn), 0);

    assert!(!existe_tabla(&conn, "eventos_libro"));
    assert!(!existe_tabla(&conn, "config_local"));
    assert!(!existe_tabla(&conn, "cuentas_grupos"));
    assert!(!existe_tabla(&conn, "sync_personal_lotes_leidos"));

    let dato: String = conn
        .query_row("SELECT id FROM auxiliar", [], |fila| fila.get(0))
        .unwrap();

    assert_eq!(dato, "prueba");

    // Quitamos lo que hacia fallar la migracion y volvemos a intentar
    conn.execute_batch("DROP INDEX sync_personal_conflictos;")
        .unwrap();

    drop(conn);

    let repo = dir.abrir();
    let conn = Connection::open(&ruta).unwrap();

    assert_eq!(version(&conn), 3);
    assert!(existe_tabla(&conn, "sync_personal_conflictos"));

    assert!(!repo.dispositivo_id().unwrap().is_empty());
}

#[test]
fn no_abrir_version_mas_nueva() {
    let dir = LibroPrueba::nuevo();
    let mut repo = dir.abrir();

    cuenta(&mut repo, "Banco", "USD");

    let dispositivo = repo.dispositivo_id().unwrap();

    drop(repo);

    let ruta = dir.0.join("libro.sqlite");
    let conn = Connection::open(&ruta).unwrap();

    // Simulamos que la bd pertenece a una version mas nueva de la app
    conn.execute_batch("PRAGMA user_version = 4;").unwrap();

    drop(conn);

    let resp = RepositorioSqlite::inicializar(ruta.clone());

    assert!(resp.is_err());

    let conn = Connection::open(&ruta).unwrap();

    // No debemos cambiar ni la version ni los datos que tenia
    assert_eq!(version(&conn), 4);

    let id: String = conn
        .query_row(
            "SELECT valor FROM config_local WHERE clave = 'dispositivo_id'",
            [],
            |fila| fila.get(0),
        )
        .unwrap();

    assert_eq!(id, dispositivo);

    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM eventos_libro", [], |fila| fila.get(0))
        .unwrap();

    assert_eq!(n, 1);
}
