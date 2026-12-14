//! Adaptadores de salida PostgreSQL (pool, migraciones y repositorios SQLx).

pub mod amistades;
pub mod gastos;
pub mod montos;
pub mod sincronizacion;
pub mod usuarios;

use sqlx::{PgPool, postgres::PgPoolOptions};

pub async fn conectar_y_migrar(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await?;

    ejecutar_migraciones(&pool).await?;
    Ok(pool)
}

pub async fn ejecutar_migraciones(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::migrate!("./migrations").run(pool).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[tokio::test]
    #[ignore = "requiere PostgreSQL de pruebas"]
    async fn migraciones_funcionan_en_bd_nueva_y_con_datos_existentes() {
        let url = std::env::var("E5_TEST_DATABASE_URL")
            .expect("Configura E5_TEST_DATABASE_URL con una base de pruebas");

        let pool = conectar_y_migrar(&url)
            .await
            .expect("Debe conectar y migrar por primera vez");

        let id = Uuid::new_v4();
        let usuario = format!("test_{}", id.simple());
        let correo = format!("{}@ejemplo.com", id.simple());

        sqlx::query(
            "INSERT INTO usuarios (id, nombre_usuario, nombre_visible, correo, password_hash)
             VALUES ($1, $2, 'Usuario Prueba', $3, 'hash_falso')",
        )
        .bind(id)
        .bind(&usuario)
        .bind(&correo)
        .execute(&pool)
        .await
        .expect("Debe insertar usuario de prueba");

        // Segunda ejecución sobre una BD que ya tiene datos (idempotencia)
        ejecutar_migraciones(&pool)
            .await
            .expect("Re-ejecutar migraciones no debe fallar ni borrar datos");

        let sigue_existiendo: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM usuarios WHERE id = $1")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap();

        assert_eq!(sigue_existiendo.0, 1);

        // Limpieza
        let _ = sqlx::query("DELETE FROM usuarios WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await;
    }

    #[tokio::test]
    #[ignore = "requiere PostgreSQL de pruebas"]
    async fn migraciones_monedas_y_precision() {
        let url = std::env::var("E5_TEST_DATABASE_URL").expect("Falta E5_TEST_DATABASE_URL");

        let pool = PgPool::connect(&url).await.unwrap();

        // Revisamos que estemos trabajando con la bd de pruebas
        let base: String = sqlx::query_scalar("SELECT current_database()")
            .fetch_one(&pool)
            .await
            .unwrap();

        assert_eq!(base, "cuentas_claras_pruebas");

        let mut tx = pool.begin().await.unwrap();
        let esquema = format!("prueba_monedas_{}", Uuid::new_v4().simple());

        sqlx::query(&format!("CREATE SCHEMA {}", esquema))
            .execute(&mut *tx)
            .await
            .unwrap();

        sqlx::query(&format!("SET LOCAL search_path TO {}", esquema))
            .execute(&mut *tx)
            .await
            .unwrap();

        // Primero creamos las tablas que teniamos de antes
        let migraciones = [
            include_str!("../../../migrations/001_usuarios.sql"),
            include_str!("../../../migrations/002_grupos.sql"),
            include_str!("../../../migrations/003_gastos.sql"),
            include_str!("../../../migrations/010_amistades.sql"),
            include_str!("../../../migrations/011_gastos_division.sql"),
            include_str!("../../../migrations/012_grupos_actividad.sql"),
            include_str!("../../../migrations/013_sincronizacion.sql"),
            include_str!("../../../migrations/014_claves_gastos.sql"),
            include_str!("../../../migrations/015_indices_consultas.sql"),
        ];

        for sql in migraciones {
            sqlx::raw_sql(sql).execute(&mut *tx).await.unwrap();
        }

        // Guardamos un gasto con el formato anterior
        sqlx::raw_sql(
            "
            INSERT INTO usuarios
                (id, nombre_usuario, nombre_visible, correo, password_hash)
            VALUES
                ('00000000000000000000000000000001',
                 'ana', 'Ana', 'ana@ejemplo.com', 'hash_prueba');

            INSERT INTO grupos
                (id, nombre, moneda, creador_id)
            VALUES
                ('00000000000000000000000000000002',
                 'Viaje', 'USD', '00000000000000000000000000000001');

            INSERT INTO gastos
                (id, grupo_id, pagado_por, concepto, monto, fecha_gasto)
            VALUES
                ('00000000000000000000000000000003',
                 '00000000000000000000000000000002',
                 '00000000000000000000000000000001',
                 'Comida', 12.34, '2026-11-20T00:30:00+01:00');

            INSERT INTO gasto_participantes
                (gasto_id, usuario_id, monto_parte)
            VALUES
                ('00000000000000000000000000000003',
                 '00000000000000000000000000000001', 12.34);

            INSERT INTO eventos_usuario
                (id, usuario_id, posicion, tipo, gasto_id, grupo_id,
                 concepto, fecha, moneda, monto_parte, recibio_residuo)
            VALUES
                ('00000000000000000000000000000004',
                 '00000000000000000000000000000001', 1, 'gasto_grupo',
                 '00000000000000000000000000000003',
                 '00000000000000000000000000000002',
                 'Comida', '2026-11-20', 'USD', 12.34, false);
            ",
        )
        .execute(&mut *tx)
        .await
        .unwrap();

        let consulta = "
            SELECT g.moneda, e.moneda, ga.monto::text,
                   p.monto_parte::text, e.monto_parte::text,
                   e.fecha = DATE '2026-11-20'
                       AND ga.fecha_gasto = TIMESTAMPTZ '2026-11-19 23:30:00+00'
            FROM eventos_usuario e
            JOIN grupos g ON g.id = e.grupo_id
            JOIN gastos ga ON ga.id = e.gasto_id
            JOIN gasto_participantes p
                ON p.gasto_id = e.gasto_id AND p.usuario_id = e.usuario_id
            ORDER BY e.posicion
        ";

        let antes: Vec<(String, String, String, String, String, bool)> = sqlx::query_as(consulta)
            .persistent(false)
            .fetch_all(&mut *tx)
            .await
            .unwrap();

        assert_eq!(antes.len(), 1);
        assert_eq!(antes[0].2, "12.34");
        assert!(antes[0].5);

        // Ahora aplicamos las 2 migraciones nuevas
        for sql in [
            include_str!("../../../migrations/016_codigos_monedas.sql"),
            include_str!("../../../migrations/017_precision_monetaria.sql"),
        ] {
            sqlx::raw_sql(sql).execute(&mut *tx).await.unwrap();
        }

        let despues: Vec<(String, String, String, String, String, bool)> = sqlx::query_as(consulta)
            .persistent(false)
            .fetch_all(&mut *tx)
            .await
            .unwrap();

        assert_eq!(antes, despues);

        // Creamos un grupo en USDT y otro con una moneda de 5 letras
        sqlx::raw_sql(
            "
            INSERT INTO grupos
                (id, nombre, moneda, creador_id)
            VALUES
                ('00000000000000000000000000000005',
                 'Grupo USDT', 'USDT', '00000000000000000000000000000001'),
                ('00000000000000000000000000000006',
                 'Grupo prueba', 'PRUEB', '00000000000000000000000000000001');

            INSERT INTO gastos
                (id, grupo_id, pagado_por, concepto, monto, fecha_gasto)
            VALUES
                ('00000000000000000000000000000007',
                 '00000000000000000000000000000005',
                 '00000000000000000000000000000001',
                 'Compra USDT', 0.12, '2026-11-20T00:30:00+01:00'),
                ('00000000000000000000000000000008',
                 '00000000000000000000000000000006',
                 '00000000000000000000000000000001',
                 'Monto preciso', 9999999999.99999999,
                 '2026-11-20T00:30:00+01:00');

            INSERT INTO gasto_participantes
                (gasto_id, usuario_id, monto_parte)
            VALUES
                ('00000000000000000000000000000007',
                 '00000000000000000000000000000001', 0.12),
                ('00000000000000000000000000000008',
                 '00000000000000000000000000000001', 9999999999.99999999);

            INSERT INTO eventos_usuario
                (id, usuario_id, posicion, tipo, gasto_id, grupo_id,
                 concepto, fecha, moneda, monto_parte, recibio_residuo)
            VALUES
                ('00000000000000000000000000000009',
                 '00000000000000000000000000000001', 2, 'gasto_grupo',
                 '00000000000000000000000000000007',
                 '00000000000000000000000000000005',
                 'Compra USDT', '2026-11-20', 'USDT', 0.12, false),
                ('00000000000000000000000000000010',
                 '00000000000000000000000000000001', 3, 'gasto_grupo',
                 '00000000000000000000000000000008',
                 '00000000000000000000000000000006',
                 'Monto preciso', '2026-11-20', 'PRUEB',
                 9999999999.99999999, false);
            ",
        )
        .execute(&mut *tx)
        .await
        .unwrap();

        let datos: Vec<(String, String, String, String, String, bool)> = sqlx::query_as(consulta)
            .persistent(false)
            .fetch_all(&mut *tx)
            .await
            .unwrap();

        assert_eq!(datos.len(), 3);
        assert_eq!(datos[0], antes[0]);

        assert_eq!(datos[1].0, "USDT");
        assert_eq!(datos[1].1, "USDT");
        assert_eq!(datos[1].2, "0.12");
        assert_eq!(datos[1].3, "0.12");
        assert_eq!(datos[1].4, "0.12");

        // Vemos si los 8 decimales se conservaron en las 3 tablas
        assert_eq!(datos[2].0, "PRUEB");
        assert_eq!(datos[2].1, "PRUEB");
        assert_eq!(datos[2].2, "9999999999.99999999");
        assert_eq!(datos[2].3, "9999999999.99999999");
        assert_eq!(datos[2].4, "9999999999.99999999");

        assert!(datos.iter().all(|d| d.5));

        // Ahora tratamos de guardar monedas y montos invalidos
        let consultas = [
            ("UPDATE grupos SET moneda = 'US'", "23514"),
            ("UPDATE grupos SET moneda = 'usdt'", "23514"),
            ("UPDATE grupos SET moneda = 'ABCDEF'", "22001"),
            ("UPDATE eventos_usuario SET moneda = 'U1D'", "23514"),
            ("UPDATE gastos SET monto = 0", "23514"),
            ("UPDATE gastos SET monto = -1", "23514"),
            ("UPDATE gastos SET monto = 10000000000", "23514"),
            ("UPDATE gastos SET monto = 0.000000001", "23514"),
            ("UPDATE gasto_participantes SET monto_parte = -1", "23514"),
            (
                "UPDATE gasto_participantes SET monto_parte = 10000000000",
                "23514",
            ),
            (
                "UPDATE gasto_participantes SET monto_parte = 0.000000001",
                "23514",
            ),
            ("UPDATE eventos_usuario SET monto_parte = -1", "23514"),
            (
                "UPDATE eventos_usuario SET monto_parte = 10000000000",
                "23514",
            ),
            (
                "UPDATE eventos_usuario SET monto_parte = 0.000000001",
                "23514",
            ),
        ];

        for (sql, esperado) in consultas {
            sqlx::query("SAVEPOINT cambio")
                .execute(&mut *tx)
                .await
                .unwrap();

            let error = sqlx::query(sql).execute(&mut *tx).await.unwrap_err();

            let codigo = error.as_database_error().and_then(|e| e.code());

            assert_eq!(codigo.as_deref(), Some(esperado));

            // Deshacemos el intento para poder seguir probando
            sqlx::query("ROLLBACK TO SAVEPOINT cambio")
                .execute(&mut *tx)
                .await
                .unwrap();

            sqlx::query("RELEASE SAVEPOINT cambio")
                .execute(&mut *tx)
                .await
                .unwrap();
        }

        let final_bd: Vec<(String, String, String, String, String, bool)> =
            sqlx::query_as(consulta)
                .persistent(false)
                .fetch_all(&mut *tx)
                .await
                .unwrap();

        assert_eq!(final_bd, datos);

        // Quitamos todo lo que creamos en la prueba
        tx.rollback().await.unwrap();
    }
}
