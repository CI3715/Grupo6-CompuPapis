use super::{RepositorioSqlite, TABLAS_POR_USUARIO, validar_parte};
use rusqlite::{Connection, OptionalExtension};

type Columna = (String, String, i64, i64, Option<String>);

pub(super) fn existe_tabla(conn: &Connection, tabla: &str) -> Result<bool, String> {
    let existe = conn
        .query_row(
            "SELECT EXISTS(
            SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1
        )",
            [tabla],
            |fila| fila.get(0),
        )
        .map_err(|e| e.to_string())?;

    Ok(existe)
}

fn columnas(conn: &Connection, tabla: &str) -> Result<Vec<Columna>, String> {
    let mut consulta = conn
        .prepare(
            "SELECT name, type, \"notnull\", pk, dflt_value
         FROM pragma_table_info(?1) ORDER BY cid",
        )
        .map_err(|e| e.to_string())?;

    let filas = consulta
        .query_map([tabla], |fila| {
            Ok((
                fila.get(0)?,
                fila.get(1)?,
                fila.get(2)?,
                fila.get(3)?,
                fila.get(4)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    let mut datos = Vec::new();

    for f in filas {
        datos.push(f.map_err(|e| e.to_string())?);
    }

    Ok(datos)
}

pub(super) fn revisar_tabla(
    conn: &Connection,
    tabla: &str,
    modelo: &Connection,
    original: &str,
) -> Result<(), String> {
    // Primero vemos si tenemos la tabla
    if !existe_tabla(conn, tabla)? {
        return Err(format!("Falta la tabla {}.", tabla));
    }

    let actual = columnas(conn, tabla)?;
    let esperado = columnas(modelo, original)?;

    // Comparamos las columnas con las que deberia tener
    if actual != esperado {
        return Err(format!(
            "La estructura de la tabla {} no es correcta.",
            tabla
        ));
    }

    Ok(())
}

fn definicion(conn: &Connection, nombre: &str) -> Result<String, String> {
    let sql: Option<String> = conn
        .query_row(
            "SELECT sql FROM sqlite_master
         WHERE name = ?1 AND type IN ('trigger', 'index')",
            [nombre],
            |fila| fila.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    let texto = match sql {
        Some(s) => s,
        None => return Err(format!("Falta {} en la base de datos.", nombre)),
    };

    // Quitamos las diferencias de espacios entre las instrucciones
    let partes: Vec<&str> = texto.split_whitespace().collect();

    Ok(partes.join(" "))
}

pub(super) fn revisar_bd(conn: &Connection) -> Result<(), String> {
    let resp: String = conn
        .query_row("PRAGMA integrity_check(1)", [], |fila| fila.get(0))
        .map_err(|e| e.to_string())?;

    if resp != "ok" {
        return Err("La base de datos tiene problemas de integridad.".into());
    }

    // Armamos una bd en memoria con las tablas que deberiamos tener
    let mut modelo = Connection::open_in_memory().map_err(|e| e.to_string())?;

    let tx = modelo.transaction().map_err(|e| e.to_string())?;

    super::migraciones::actualizar_esquema(&tx)?;

    tx.commit().map_err(|e| e.to_string())?;

    let mut tablas = vec![
        "eventos_libro",
        "config_local",
        "sync_personal_lotes_leidos",
        "sync_personal_eventos_enviados",
        "sync_personal_conflictos",
    ];

    tablas.extend(TABLAS_POR_USUARIO);

    // Revisamos todas las tablas que usamos en la bd
    for tabla in tablas {
        revisar_tabla(conn, tabla, &modelo, tabla)?;
    }

    let objetos = [
        "idx_eventos_libro_tipo",
        "impedir_modificar_eventos",
        "impedir_eliminar_eventos",
    ];

    // Vemos que sigamos teniendo el indice y los triggers
    for nombre in objetos {
        let actual = definicion(conn, nombre)?;
        let esperado = definicion(&modelo, nombre)?;

        if actual != esperado {
            return Err(format!("La definicion de {} no es correcta.", nombre));
        }
    }

    Ok(())
}

pub(super) fn revisar_datos_sociales(
    conn: &Connection,
    repo: &RepositorioSqlite,
) -> Result<(), String> {
    let cursor: Option<String> = conn
        .query_row(
            &repo.sql(
                "SELECT valor FROM estado_sincronizacion
                   WHERE clave = 'ultimo_cursor'",
            ),
            [],
            |fila| fila.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    // Si ya hemos sincronizado, el cursor debe ser valido
    if let Some(texto) = cursor {
        let n = match texto.parse::<i64>() {
            Ok(n) => n,
            Err(_) => return Err("El cursor de sincronizacion no es valido.".into()),
        };

        if n < 0 {
            return Err("El cursor de sincronizacion no es valido.".into());
        }
    }

    let mut consulta = conn
        .prepare(&repo.sql(
            "SELECT id, grupo_id, gasto_id, concepto, fecha,
                         monto_parte, moneda, recibio_residuo
                   FROM pendientes_aplicar",
        ))
        .map_err(|e| e.to_string())?;

    let mut filas = consulta.query([]).map_err(|e| e.to_string())?;

    // Revisamos las partes que aun no se han aplicado
    while let Some(fila) = filas.next().map_err(|e| e.to_string())? {
        let id: String = fila.get(0).map_err(|e| e.to_string())?;
        let grupo: String = fila.get(1).map_err(|e| e.to_string())?;
        let gasto: String = fila.get(2).map_err(|e| e.to_string())?;
        let concepto: String = fila.get(3).map_err(|e| e.to_string())?;
        let fecha: String = fila.get(4).map_err(|e| e.to_string())?;
        let monto: String = fila.get(5).map_err(|e| e.to_string())?;
        let moneda: String = fila.get(6).map_err(|e| e.to_string())?;
        let residuo: i64 = fila.get(7).map_err(|e| e.to_string())?;

        validar_parte(&id, &grupo, &gasto, &concepto, &fecha, &monto)?;

        if moneda.trim().is_empty() || (residuo != 0 && residuo != 1) {
            return Err("Hay una parte pendiente con datos invalidos.".into());
        }
    }

    drop(filas);
    drop(consulta);

    // La moneda de una parte debe coincidir con la del grupo
    let monedas: bool = conn
        .query_row(
            &repo.sql(
                "SELECT EXISTS(
            SELECT 1 FROM pendientes_aplicar p
            JOIN monedas_grupos m ON p.grupo_id = m.grupo_id
            WHERE p.moneda != m.moneda
        )",
            ),
            [],
            |fila| fila.get(0),
        )
        .map_err(|e| e.to_string())?;

    if monedas {
        return Err("Hay gastos pendientes con una moneda distinta a la del grupo.".into());
    }

    // Vemos si hay gastos en la cola que no podamos leer
    let cola: bool = conn
        .query_row(
            &repo.sql(
                "SELECT EXISTS(
            SELECT 1 FROM cola_gastos
            WHERE clave IS NULL OR TRIM(clave) = ''
               OR estado NOT IN ('pendiente', 'rechazado')
               OR json_valid(datos_json) = 0
        )",
            ),
            [],
            |fila| fila.get(0),
        )
        .map_err(|e| e.to_string())?;

    if cola {
        return Err("Hay datos invalidos en la cola de gastos.".into());
    }

    Ok(())
}
