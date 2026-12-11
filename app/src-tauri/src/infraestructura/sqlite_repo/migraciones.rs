use rusqlite::Transaction;

const VERSION_ACTUAL: i64 = 3;

const MIGRACION_1: &str = "
    CREATE TABLE IF NOT EXISTS eventos_libro (
        id TEXT PRIMARY KEY,
        tipo TEXT NOT NULL,
        momento_registro TEXT NOT NULL,
        dispositivo_origen TEXT NOT NULL,
        datos_json TEXT NOT NULL
    );

    CREATE INDEX IF NOT EXISTS idx_eventos_libro_tipo
    ON eventos_libro(tipo);

    CREATE TABLE IF NOT EXISTS config_local (
        clave TEXT PRIMARY KEY,
        valor TEXT NOT NULL
    );

    CREATE TRIGGER IF NOT EXISTS impedir_modificar_eventos
    BEFORE UPDATE ON eventos_libro
    BEGIN
        SELECT RAISE(ABORT, 'Los eventos no pueden modificarse');
    END;

    CREATE TRIGGER IF NOT EXISTS impedir_eliminar_eventos
    BEFORE DELETE ON eventos_libro
    BEGIN
        SELECT RAISE(ABORT, 'Los eventos no pueden eliminarse');
    END;
";

const MIGRACION_2: &str = "
    CREATE TABLE IF NOT EXISTS cuentas_grupos (
        grupo_id TEXT PRIMARY KEY,
        cuenta_id TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS monedas_grupos (
        grupo_id TEXT PRIMARY KEY,
        moneda TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS categorias_grupos (
        grupo_id TEXT PRIMARY KEY,
        categoria TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS pendientes_aplicar (
        id TEXT PRIMARY KEY,
        gasto_id TEXT NOT NULL,
        grupo_id TEXT NOT NULL,
        grupo_nombre TEXT NOT NULL,
        concepto TEXT NOT NULL,
        fecha TEXT NOT NULL,
        moneda TEXT NOT NULL,
        monto_parte TEXT NOT NULL,
        recibio_residuo INTEGER NOT NULL
    );

    CREATE TABLE IF NOT EXISTS cola_gastos (
        clave TEXT PRIMARY KEY,
        grupo_id TEXT NOT NULL,
        concepto TEXT NOT NULL,
        monto TEXT NOT NULL,
        datos_json TEXT NOT NULL,
        estado TEXT NOT NULL,
        motivo TEXT,
        creado_en TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS estado_sincronizacion (
        clave TEXT PRIMARY KEY,
        valor TEXT NOT NULL
    );
";

const MIGRACION_3: &str = "
    CREATE TABLE IF NOT EXISTS sync_personal_lotes_leidos (
        destino_clave TEXT NOT NULL,
        lote_clave TEXT NOT NULL,
        leido_en TEXT NOT NULL,
        PRIMARY KEY (destino_clave, lote_clave)
    );

    CREATE TABLE IF NOT EXISTS sync_personal_eventos_enviados (
        destino_clave TEXT NOT NULL,
        evento_id TEXT NOT NULL,
        PRIMARY KEY (destino_clave, evento_id)
    );

    CREATE TABLE IF NOT EXISTS sync_personal_conflictos (
        evento_id TEXT NOT NULL,
        tipo TEXT NOT NULL,
        motivo TEXT NOT NULL,
        servidor_id TEXT,
        PRIMARY KEY (evento_id, tipo)
    );
";

pub(super) fn actualizar_esquema(tx: &Transaction<'_>) -> Result<(), String> {

    // Buscamos la version que tiene la bd
    let version: i64 = tx.query_row(
        "PRAGMA user_version",
        [],
        |fila| fila.get(0),
    ).map_err(|e| e.to_string())?;

    // No queremos abrir una bd de una version mas nueva
    if !(0..=VERSION_ACTUAL).contains(&version) {
        return Err("La version de la base de datos no es compatible.".into());
    }

    let migraciones = [MIGRACION_1, MIGRACION_2, MIGRACION_3];

    let mut v = version;

    // Vamos aplicando las migraciones que nos faltan
    while v < VERSION_ACTUAL {

        let sql = migraciones[v as usize];

        if let Err(e) = tx.execute_batch(sql) {
            return Err(format!("No se pudo hacer la migracion {}: {}", v + 1, e));
        }

        v += 1;

        // Guardamos la version a la que acabamos de llegar
        tx.pragma_update(None, "user_version", v)
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}