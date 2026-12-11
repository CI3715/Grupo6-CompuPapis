use crate::amistades_db::CONSULTA_AMIGOS;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

async fn medir(
    tx: &mut Transaction<'_, Postgres>,
    consulta: &str,
    id: Uuid,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let sql = format!("EXPLAIN (ANALYZE, BUFFERS) {}", consulta);

    let filas: Vec<String> = sqlx::query_scalar(&sql)
        .bind(id)
        .fetch_all(&mut **tx)
        .await?;

    // Mostramos como se hizo la consulta
    for fila in filas {
        println!("{}", fila);
    }

    let datos: Vec<Uuid> = sqlx::query_scalar(consulta)
        .bind(id)
        .fetch_all(&mut **tx)
        .await?;

    Ok(datos)
}

#[tokio::test]
#[ignore = "requiere PostgreSQL de pruebas"]
async fn comparar_consultas_con_indices() -> Result<(), sqlx::Error> {
    let url = std::env::var("E5_TEST_DATABASE_URL").expect("Falta E5_TEST_DATABASE_URL");

    let pool = PgPool::connect(&url).await?;

    let base: String = sqlx::query_scalar("SELECT current_database()")
        .fetch_one(&pool)
        .await?;

    assert_eq!(base, "cuentas_claras_pruebas");

    let mut tx = pool.begin().await?;

    let esquema = format!("prueba_indices_{}", Uuid::new_v4().simple());

    // Trabajamos aparte para no tocar las tablas que ya tenemos
    sqlx::query(&format!("CREATE SCHEMA {}", esquema))
        .execute(&mut *tx)
        .await?;

    sqlx::query(&format!("SET LOCAL search_path TO {}", esquema))
        .execute(&mut *tx)
        .await?;

    // Primero usamos las migraciones que teniamos de antes
    let migraciones = [
        include_str!("../../migrations/001_usuarios.sql"),
        include_str!("../../migrations/002_grupos.sql"),
        include_str!("../../migrations/003_gastos.sql"),
        include_str!("../../migrations/010_amistades.sql"),
    ];

    for sql in migraciones {
        sqlx::raw_sql(sql).execute(&mut *tx).await?;
    }

    // Creamos varios usuarios para tener suficientes datos
    sqlx::query(
        "
        INSERT INTO usuarios
        (id, nombre_usuario, nombre_visible, correo, password_hash)
        SELECT lpad(n::text, 32, '0')::uuid,
               'usuario' || n,
               'Usuario ' || n,
               'usuario' || n || '@ejemplo.com',
               'hash_prueba'
        FROM generate_series(1, 5002) AS datos(n)
    ",
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "
        INSERT INTO amistades
        (id, usuario1_id, usuario2_id, creada_en)
        SELECT md5('amistad' || n)::uuid,
               lpad(n::text, 32, '0')::uuid,
               lpad((n + 1)::text, 32, '0')::uuid,
               now()
        FROM generate_series(1, 5000) AS datos(n)
    ",
    )
    .execute(&mut *tx)
    .await?;

    // Dejamos algunas solicitudes pendientes y otras rechazadas
    sqlx::query(
        "
        INSERT INTO solicitudes_amistad
        (id, emisor_id, destinatario_id, estado, creada_en, respondida_en)
        SELECT md5('solicitud' || n)::uuid,
               lpad(n::text, 32, '0')::uuid,
               lpad((n + 2)::text, 32, '0')::uuid,
               CASE WHEN n % 3 = 0 THEN 'rechazada'
                    ELSE 'pendiente' END,
               now(),
               CASE WHEN n % 3 = 0 THEN now()
                    ELSE NULL END
        FROM generate_series(1, 5000) AS datos(n)
    ",
    )
    .execute(&mut *tx)
    .await?;

    // Creamos los grupos y repartimos los gastos entre ellos
    sqlx::query(
        "
        INSERT INTO grupos
        (id, nombre, moneda, creador_id)
        SELECT md5('grupo' || n)::uuid,
               'Grupo ' || n,
               'USD',
               lpad('1', 32, '0')::uuid
        FROM generate_series(1, 100) AS datos(n)
    ",
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "
        INSERT INTO gastos
        (id, grupo_id, pagado_por, concepto, monto, fecha_gasto)
        SELECT md5('gasto' || n)::uuid,
               md5('grupo' || ((n % 100) + 1))::uuid,
               lpad('1', 32, '0')::uuid,
               'Comida',
               10.00,
               TIMESTAMPTZ '2026-01-01 00:00:00+00'
                   + n * INTERVAL '1 day'
        FROM generate_series(1, 5000) AS datos(n)
    ",
    )
    .execute(&mut *tx)
    .await?;

    sqlx::raw_sql(
        "
        ANALYZE usuarios;
        ANALYZE amistades;
        ANALYZE solicitudes_amistad;
        ANALYZE gastos;
    ",
    )
    .execute(&mut *tx)
    .await?;

    let usuario = Uuid::parse_str("00000000-0000-0000-0000-000000002500").unwrap();

    let grupo: Uuid = sqlx::query_scalar("SELECT md5('grupo50')::uuid")
        .fetch_one(&mut *tx)
        .await?;

    let amigos_antes = "
        SELECT a.id AS amistad_id, u.id, u.nombre_usuario, u.nombre_visible
        FROM amistades a
        JOIN usuarios u ON u.id = a.usuario1_id OR u.id = a.usuario2_id
        WHERE (a.usuario1_id = $1 OR a.usuario2_id = $1)
        AND u.id <> $1
        ORDER BY u.nombre_usuario
    ";

    let enviadas = "
        SELECT s.id, s.emisor_id, s.destinatario_id, s.creada_en,
               u.nombre_usuario, u.nombre_visible
        FROM solicitudes_amistad s
        JOIN usuarios u ON u.id = s.destinatario_id
        WHERE s.emisor_id = $1 AND s.estado = 'pendiente'
        ORDER BY s.creada_en, s.id
    ";

    let recibidas = "
        SELECT s.id, s.emisor_id, s.destinatario_id, s.creada_en,
               u.nombre_usuario, u.nombre_visible
        FROM solicitudes_amistad s
        JOIN usuarios u ON u.id = s.emisor_id
        WHERE s.destinatario_id = $1 AND s.estado = 'pendiente'
        ORDER BY s.creada_en, s.id
    ";

    let gastos = "
        SELECT id, pagado_por, concepto, monto::text AS monto,
               (fecha_gasto AT TIME ZONE 'UTC')::date::text AS fecha
        FROM gastos
        WHERE grupo_id = $1
        ORDER BY fecha_gasto, id
    ";

    // Hacemos las consultas antes de agregar los indices
    println!("\nAmigos antes:");
    let a1 = medir(&mut tx, amigos_antes, usuario).await?;

    println!("\nSolicitudes enviadas antes:");
    let e1 = medir(&mut tx, enviadas, usuario).await?;

    println!("\nSolicitudes recibidas antes:");
    let r1 = medir(&mut tx, recibidas, usuario).await?;

    println!("\nGastos antes:");
    let g1 = medir(&mut tx, gastos, grupo).await?;

    assert_eq!(a1.len(), 2);
    assert_eq!(e1.len(), 1);
    assert_eq!(r1.len(), 1);
    assert_eq!(g1.len(), 50);

    // Ahora agregamos los indices nuevos
    sqlx::raw_sql(include_str!("../../migrations/015_indices_consultas.sql"))
        .execute(&mut *tx)
        .await?;

    sqlx::raw_sql(
        "
        ANALYZE amistades;
        ANALYZE solicitudes_amistad;
        ANALYZE gastos;
    ",
    )
    .execute(&mut *tx)
    .await?;

    println!("\nAmigos despues:");
    let a2 = medir(&mut tx, CONSULTA_AMIGOS, usuario).await?;

    println!("\nSolicitudes enviadas despues:");
    let e2 = medir(&mut tx, enviadas, usuario).await?;

    println!("\nSolicitudes recibidas despues:");
    let r2 = medir(&mut tx, recibidas, usuario).await?;

    println!("\nGastos despues:");
    let g2 = medir(&mut tx, gastos, grupo).await?;

    // Deberiamos seguir obteniendo los mismos registros
    assert_eq!(a1, a2);
    assert_eq!(e1, e2);
    assert_eq!(r1, r2);
    assert_eq!(g1, g2);

    let indices = [
        "idx_solicitudes_emisor_pendientes",
        "idx_solicitudes_destinatario_pendientes",
        "idx_amistades_usuario2",
        "idx_gastos_grupo_fecha",
    ];

    for nombre in indices {
        let existe: bool = sqlx::query_scalar(
            "
            SELECT EXISTS(
                SELECT 1 FROM pg_indexes
                WHERE schemaname = current_schema()
                AND indexname = $1
            )
        ",
        )
        .bind(nombre)
        .fetch_one(&mut *tx)
        .await?;

        assert!(existe);
    }

    // No hace falta guardar los datos que creamos para la prueba
    tx.rollback().await?;

    Ok(())
}
