//! Persistencia de gastos compartidos; el acceso se comprueba en cada operación.
use crate::division::{self, Participante, Regla};
use crate::sincronizacion_db::{self, ResultadoClave};
use chrono::NaiveDate;
use serde::Serialize;
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::collections::HashSet;
use uuid::Uuid;

#[derive(Debug)]
pub enum ErrorGasto {
    SinAcceso,
    Invalido(String),
    Base(sqlx::Error),
}
impl From<sqlx::Error> for ErrorGasto {
    fn from(error: sqlx::Error) -> Self {
        Self::Base(error)
    }
}
#[derive(Debug)]
pub struct ParticipanteNuevo {
    pub usuario_id: Uuid,
    pub valor: Option<String>,
}
#[derive(Debug)]
pub struct GastoNuevo {
    pub grupo_id: Uuid,
    pub pagado_por: Uuid,
    pub concepto: String,
    pub monto: String,
    pub fecha: NaiveDate,
    pub regla: Regla,
    pub participantes: Vec<ParticipanteNuevo>,
}
#[derive(Debug, Serialize)]
pub struct ParteGuardada {
    pub usuario_id: Uuid,
    pub nombre_usuario: String,
    pub monto: String,
    pub recibio_residuo: Option<bool>,
}
#[derive(Debug, Serialize)]
pub struct GastoGuardado {
    pub id: Uuid,
    pub pagado_por: Uuid,
    pub concepto: String,
    pub monto: String,
    pub fecha: String,
    pub regla: Option<String>,
    pub partes: Vec<ParteGuardada>,
}
#[derive(Debug, Serialize)]
pub struct Balance {
    pub usuario_id: Uuid,
    pub nombre_usuario: String,
    pub nombre_visible: String,
    pub pagado: String,
    pub corresponde: String,
    pub balance: String,
}

// Desenlace del registro de un gasto con control de idempotencia
#[derive(Debug)]
pub enum ResultadoRegistroGasto {
    // Gasto recién creado y persistido junto con su clave opcional
    Creado(GastoGuardado),
    // Gasto previamente registrado recuperado por coincidencia exacta de clave
    Existente(GastoGuardado),
    // Clave ya procesada anteriormente con grupo o datos distintos
    ConflictoIdempotencia,
}

// Recupera un gasto existente y sus partes ordenadas dentro de la transacción
async fn cargar_gasto_por_id(
    tx: &mut Transaction<'_, Postgres>,
    grupo_id: Uuid,
    gasto_id: Uuid,
) -> Result<GastoGuardado, ErrorGasto> {
    let fila = sqlx::query(
        "SELECT id,pagado_por,concepto,monto::text AS monto,(fecha_gasto AT TIME ZONE 'UTC')::date::text AS fecha,regla_division FROM gastos WHERE id=$1 AND grupo_id=$2",
    )
    .bind(gasto_id)
    .bind(grupo_id)
    .fetch_one(&mut **tx)
    .await?;

    let partes_rows = sqlx::query(
        "SELECT p.usuario_id,u.nombre_usuario,p.monto_parte::text AS monto,p.recibio_residuo FROM gasto_participantes p JOIN usuarios u ON u.id=p.usuario_id WHERE p.gasto_id=$1 ORDER BY u.nombre_usuario,p.usuario_id",
    )
    .bind(gasto_id)
    .fetch_all(&mut **tx)
    .await?;

    let partes = partes_rows
        .into_iter()
        .map(|r| ParteGuardada {
            usuario_id: r.get("usuario_id"),
            nombre_usuario: r.get("nombre_usuario"),
            monto: crate::montos_db::formato_monto(&r.get::<String, _>("monto")),
            recibio_residuo: r.get("recibio_residuo"),
        })
        .collect();

    Ok(GastoGuardado {
        id: fila.get("id"),
        pagado_por: fila.get("pagado_por"),
        concepto: fila.get("concepto"),
        monto: crate::montos_db::formato_monto(&fila.get::<String, _>("monto")),
        fecha: fila.get("fecha"),
        regla: fila.get("regla_division"),
        partes,
    })
}

// Registra un gasto con idempotencia atómica o recupera el gasto existente
pub async fn registrar_con_idempotencia(
    pool: &PgPool,
    solicitante: Uuid,
    datos: GastoNuevo,
    clave_idempotencia: Option<&str>,
) -> Result<ResultadoRegistroGasto, ErrorGasto> {
    let mut tx = pool.begin().await?;
    // Bloquea membresías antes de consultar claves para responder 404 uniforme
    let miembros = sqlx::query("SELECT m.usuario_id, u.nombre_usuario FROM grupo_miembros m JOIN usuarios u ON u.id=m.usuario_id WHERE m.grupo_id=$1 AND m.estado_invitacion='aceptada' FOR SHARE OF m")
        .bind(datos.grupo_id)
        .fetch_all(&mut *tx)
        .await?;
    let nombres: std::collections::HashMap<Uuid, String> = miembros
        .into_iter()
        .map(|r| (r.get("usuario_id"), r.get("nombre_usuario")))
        .collect();
    if !nombres.contains_key(&solicitante) {
        return Err(ErrorGasto::SinAcceso);
    }

    if let Some(clave) = clave_idempotencia {
        let huella = calcular_huella_gasto(&datos);
        // Reserva o inspecciona la clave dentro de la misma transacción
        match sincronizacion_db::revisar_clave(
            &mut tx,
            solicitante,
            clave,
            datos.grupo_id,
            huella.as_str(),
        )
        .await?
        {
            ResultadoClave::Nueva => {}
            ResultadoClave::YaExiste(gasto_id) => {
                let existente = cargar_gasto_por_id(&mut tx, datos.grupo_id, gasto_id).await?;
                tx.commit().await?;
                return Ok(ResultadoRegistroGasto::Existente(existente));
            }
            ResultadoClave::DatosDistintos => {
                return Ok(ResultadoRegistroGasto::ConflictoIdempotencia);
            }
        }
    }

    if datos.concepto.trim().is_empty() {
        return Err(ErrorGasto::Invalido("El concepto es obligatorio.".into()));
    }
    let mut ids = HashSet::new();
    if datos.participantes.is_empty()
        || datos
            .participantes
            .iter()
            .any(|p| !ids.insert(p.usuario_id))
    {
        return Err(ErrorGasto::Invalido(
            "Selecciona participantes únicos.".into(),
        ));
    }
    if !nombres.contains_key(&datos.pagado_por) {
        return Err(ErrorGasto::Invalido(
            "Quien pagó debe ser miembro del grupo.".into(),
        ));
    }
    let participantes: Vec<Participante> = datos
        .participantes
        .iter()
        .map(|p| {
            let nombre = nombres.get(&p.usuario_id).ok_or_else(|| {
                ErrorGasto::Invalido("Cada participante debe ser miembro del grupo.".into())
            })?;
            Ok(Participante {
                usuario_id: p.usuario_id,
                nombre_usuario: nombre.clone(),
                valor: p.valor.clone(),
            })
        })
        .collect::<Result<_, ErrorGasto>>()?;
    let partes = division::dividir(&datos.monto, &datos.regla, &participantes)
        .map_err(ErrorGasto::Invalido)?;

    // Guardamos el monto sin perder los decimales que tenia
    let monto_guardado = crate::montos_db::normalizar_monto(&datos.monto);
    let regla = match datos.regla {
        Regla::Iguales => "iguales",
        Regla::Porcentajes => "porcentajes",
        Regla::MontosFijos => "montos_fijos",
    };
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO gastos(id,grupo_id,pagado_por,concepto,monto,fecha_gasto,regla_division) VALUES ($1,$2,$3,$4,$5::text::numeric,$6::date::timestamp AT TIME ZONE 'UTC',$7)")
        .bind(id)
        .bind(datos.grupo_id)
        .bind(datos.pagado_por)
        .bind(datos.concepto.trim())
        .bind(&monto_guardado)
        .bind(datos.fecha)
        .bind(regla)
        .execute(&mut *tx)
        .await?;
    let mut guardadas = Vec::with_capacity(partes.len());
    for parte in partes {
        sqlx::query("INSERT INTO gasto_participantes(gasto_id,usuario_id,monto_parte,recibio_residuo) VALUES($1,$2,$3::text::numeric,$4)")
            .bind(id)
            .bind(parte.usuario_id)
            .bind(&parte.monto)
            .bind(parte.recibio_residuo)
            .execute(&mut *tx)
            .await?;
        guardadas.push(ParteGuardada {
            usuario_id: parte.usuario_id,
            nombre_usuario: nombres[&parte.usuario_id].clone(),
            monto: crate::montos_db::formato_monto(&parte.monto),
            recibio_residuo: Some(parte.recibio_residuo),
        });
    }
    // Reúne miembros activos y participantes del gasto para emitir cambios
    let miembros_activos: HashSet<Uuid> = nombres.keys().copied().collect();
    let participantes_gasto: Vec<Uuid> = guardadas.iter().map(|p| p.usuario_id).collect();
    // Emite eventos en la misma transacción para revertir todo si falla.
    crate::emitir_eventos_gasto(
        &mut tx,
        solicitante,
        &miembros_activos,
        &participantes_gasto,
        id,
    )
    .await?;
    if let Some(clave) = clave_idempotencia {
        // Vincula la clave reservada con el gasto antes de confirmar
        sincronizacion_db::guardar_clave(&mut tx, solicitante, clave, id).await?;
    }
    tx.commit().await?;
    Ok(ResultadoRegistroGasto::Creado(GastoGuardado {
        id,
        pagado_por: datos.pagado_por,
        concepto: datos.concepto.trim().into(),
        monto: monto_guardado,
        fecha: datos.fecha.to_string(),
        regla: Some(regla.into()),
        partes: guardadas,
    }))
}

// Registra un gasto compartido sin clave de idempotencia
pub async fn registrar(
    pool: &PgPool,
    solicitante: Uuid,
    datos: GastoNuevo,
) -> Result<GastoGuardado, ErrorGasto> {
    match registrar_con_idempotencia(pool, solicitante, datos, None).await? {
        ResultadoRegistroGasto::Creado(gasto) => Ok(gasto),
        ResultadoRegistroGasto::Existente(_) | ResultadoRegistroGasto::ConflictoIdempotencia => {
            unreachable!("Sin clave de idempotencia siempre se crea un gasto nuevo")
        }
    }
}

// Representación canónica de un gasto para detectar conflictos de idempotencia
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HuellaGasto(String);

// Participante normalizado para construir una huella determinística de gasto
#[allow(dead_code)]
#[derive(Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct ParticipanteCanonico {
    usuario_id: Uuid,
    valor: Option<String>,
}

// Estructura canónica ordenada con los campos relevantes del gasto
#[allow(dead_code)]
#[derive(Serialize)]
struct GastoCanonico<'a> {
    grupo_id: Uuid,
    pagado_por: Uuid,
    concepto: &'a str,
    monto: String,
    fecha: String,
    regla: &'static str,
    participantes: Vec<ParticipanteCanonico>,
}

// Normaliza textos decimales a dos dígitos o conserva el texto limpio
#[allow(dead_code)]
fn normalizar_decimal(texto: &str) -> String {
    let limpio = texto.trim();
    // Unifica equivalentes decimales como 100 y 100.00 en formato canónico.
    match division::centesimas(limpio) {
        Ok(valor) => division::formato(valor),
        Err(_) => limpio.to_owned(),
    }
}

#[allow(dead_code)]
impl HuellaGasto {
    // Construye la huella canónica y determinística a partir de un gasto
    pub fn desde_gasto(datos: &GastoNuevo) -> Self {
        let regla = match datos.regla {
            Regla::Iguales => "iguales",
            Regla::Porcentajes => "porcentajes",
            Regla::MontosFijos => "montos_fijos",
        };

        let mut participantes: Vec<ParticipanteCanonico> = datos
            .participantes
            .iter()
            .map(|p| ParticipanteCanonico {
                usuario_id: p.usuario_id,
                valor: p.valor.as_deref().map(|valor| {
                    // Los montos fijos pueden tener mas decimales que los porcentajes
                    if matches!(datos.regla, Regla::MontosFijos) {
                        crate::montos_db::normalizar_monto(valor)
                    } else {
                        normalizar_decimal(valor)
                    }
                }),
            })
            .collect();

        // Ordena participantes para ignorar diferencias de posición en el JSON
        participantes.sort();

        let canonico = GastoCanonico {
            grupo_id: datos.grupo_id,
            pagado_por: datos.pagado_por,
            concepto: datos.concepto.trim(),
            monto: crate::montos_db::normalizar_monto(&datos.monto),
            fecha: datos.fecha.to_string(),
            regla,
            participantes,
        };

        let serializado = serde_json::to_string(&canonico)
            .expect("La serialización canónica del gasto no debe fallar");
        Self(serializado)
    }

    // Devuelve la reperesentación textual lista para guardar en base de datos
    pub fn as_str(&self) -> &str {
        &self.0
    }

    // Comprueba si la guella coincide exactamente con los datos previamente
    pub fn coincide_con(&self, datos_guardados: &str) -> bool {
        self.0 == datos_guardados
    }
}

// Genera la huella determinística del gasto para detectar reintentos distintos
pub fn calcular_huella_gasto(datos: &GastoNuevo) -> HuellaGasto {
    HuellaGasto::desde_gasto(datos)
}

/// Lectura en una transacción de instantánea coherente para gastos y balances
pub async fn consultar(
    pool: &PgPool,
    solicitante: Uuid,
    grupo: Uuid,
) -> Result<(Vec<GastoGuardado>, Vec<Balance>), ErrorGasto> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *tx)
        .await?;
    let miembro: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM grupo_miembros WHERE grupo_id=$1 AND usuario_id=$2 AND estado_invitacion='aceptada')").bind(grupo).bind(solicitante).fetch_one(&mut *tx).await?;
    if !miembro {
        return Err(ErrorGasto::SinAcceso);
    }
    // Un gasto histórico inconsistente no debe producir un balance aparentemente válido.
    let inconsistente: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM gastos g WHERE g.grupo_id=$1 AND (           NOT EXISTS (SELECT 1 FROM grupo_miembros m WHERE m.grupo_id=g.grupo_id AND m.usuario_id=g.pagado_por AND m.estado_invitacion='aceptada')            OR NOT EXISTS (SELECT 1 FROM gasto_participantes p WHERE p.gasto_id=g.id)            OR (SELECT COALESCE(SUM(p.monto_parte),0) FROM gasto_participantes p WHERE p.gasto_id=g.id) <> g.monto            OR EXISTS (SELECT 1 FROM gasto_participantes p WHERE p.gasto_id=g.id AND NOT EXISTS (SELECT 1 FROM grupo_miembros m WHERE m.grupo_id=g.grupo_id AND m.usuario_id=p.usuario_id AND m.estado_invitacion='aceptada'))))"
    ).bind(grupo).fetch_one(&mut *tx).await?;
    if inconsistente {
        return Err(ErrorGasto::Invalido(
            "Los datos de gastos del grupo son inconsistentes.".into(),
        ));
    }
    let filas = sqlx::query("SELECT id,pagado_por,concepto,monto::text AS monto,(fecha_gasto AT TIME ZONE 'UTC')::date::text AS fecha,regla_division FROM gastos WHERE grupo_id=$1 ORDER BY fecha_gasto,id").bind(grupo).fetch_all(&mut *tx).await?;
    let partes_rows = sqlx::query("SELECT p.gasto_id,p.usuario_id,u.nombre_usuario,p.monto_parte::text AS monto,p.recibio_residuo FROM gasto_participantes p JOIN gastos g ON g.id=p.gasto_id JOIN usuarios u ON u.id=p.usuario_id WHERE g.grupo_id=$1 ORDER BY u.nombre_usuario,p.usuario_id").bind(grupo).fetch_all(&mut *tx).await?;
    let mut partes_por_gasto: std::collections::HashMap<Uuid, Vec<ParteGuardada>> =
        std::collections::HashMap::new();
    for r in partes_rows {
        partes_por_gasto
            .entry(r.get("gasto_id"))
            .or_default()
            .push(ParteGuardada {
                usuario_id: r.get("usuario_id"),
                nombre_usuario: r.get("nombre_usuario"),
                monto: crate::montos_db::formato_monto(&r.get::<String, _>("monto")),
                recibio_residuo: r.get("recibio_residuo"),
            });
    }
    let gastos = filas
        .into_iter()
        .map(|fila| {
            let id: Uuid = fila.get("id");
            GastoGuardado {
                id,
                pagado_por: fila.get("pagado_por"),
                concepto: fila.get("concepto"),
                monto: crate::montos_db::formato_monto(&fila.get::<String, _>("monto")),
                fecha: fila.get("fecha"),
                regla: fila.get("regla_division"),
                partes: partes_por_gasto.remove(&id).unwrap_or_default(),
            }
        })
        .collect();
    // Sacamos los balances sin reducir los montos a 2 decimales
    let filas = sqlx::query(
        "SELECT u.id, u.nombre_usuario, u.nombre_visible,
                COALESCE(p.pagado, 0)::text AS pagado,
                COALESCE(d.corresponde, 0)::text AS corresponde,
                (COALESCE(p.pagado, 0) - COALESCE(d.corresponde, 0))::text AS balance
         FROM grupo_miembros m
         JOIN usuarios u ON u.id = m.usuario_id
         LEFT JOIN (
             SELECT pagado_por, SUM(monto) AS pagado
             FROM gastos
             WHERE grupo_id = $1
             GROUP BY pagado_por
         ) p ON p.pagado_por = u.id
         LEFT JOIN (
             SELECT gp.usuario_id, SUM(gp.monto_parte) AS corresponde
             FROM gasto_participantes gp
             JOIN gastos g ON g.id = gp.gasto_id
             WHERE g.grupo_id = $1
             GROUP BY gp.usuario_id
         ) d ON d.usuario_id = u.id
         WHERE m.grupo_id = $1
           AND m.estado_invitacion = 'aceptada'
         ORDER BY u.nombre_usuario, u.id",
    )
    .bind(grupo)
    .fetch_all(&mut *tx)
    .await?;

    let balances = filas
        .into_iter()
        .map(|r| Balance {
            usuario_id: r.get("id"),
            nombre_usuario: r.get("nombre_usuario"),
            nombre_visible: r.get("nombre_visible"),
            pagado: crate::montos_db::formato_monto(&r.get::<String, _>("pagado")),
            corresponde: crate::montos_db::formato_monto(&r.get::<String, _>("corresponde")),
            balance: crate::montos_db::formato_monto(&r.get::<String, _>("balance")),
        })
        .collect();
    tx.commit().await?;
    Ok((gastos, balances))
}

