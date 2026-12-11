//! Contratos, DTOs y casos de uso de sincronización personal incremental en cuatro pasos
//! (RF-INT-03 a RF-INT-07, RNF-10), independientes de SQLite, disco, Git y llavero del SO.

use crate::fusion_eventos::{
    CONFLICTO_NO_RESOLUBLE, DETALLE_RESOLUCION, actualizar_estado_conflicto, servidor_del_conflicto,
};
use crate::respaldo::{
    CifradorRespaldo, RepositorioFusion, parsear_eventos_ndjson, serializar_eventos_ndjson,
    validar_frase_minima,
};
use crate::transporte_sincronizacion::{
    ReferenciaLote, ResultadoPublicacion, TransporteSincronizacion,
};
use cuentas_claras_dominio::{
    ErrorDominio, EventoLibro, EventoRechazado, GeneradorId, Reloj, RepositorioEventos,
    ResultadoFusion, estado_resoluciones_gastos, eventos_equivalentes,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

pub const CLAVE_CONFIG_SYNC: &str = "sync_personal_config";
pub const CLAVE_ULTIMA_SYNC: &str = "sync_personal_ultima";
pub const CLAVE_SECRETO_FRASE: &str = "frase_paso_sync";
pub const CLAVE_SECRETO_GIT_TOKEN: &str = "git_credencial_token";
pub const EXTENSION_LOTE: &str = ".ccsync";
pub const MAX_REINTENTOS_PUBLICACION: usize = 5;

/// Puerto hexagonal para guardar, leer y eliminar secretos del usuario.
pub trait AlmacenSecretos {
    /// Guarda o sobrescribe un secreto asociado a la clave indicada.
    fn guardar(&self, clave: &str, valor: &str) -> Result<(), ErrorDominio>;
    /// Lee un secreto existente o devuelve None si la clave no existe.
    fn leer(&self, clave: &str) -> Result<Option<String>, ErrorDominio>;
    /// Elimina un secreto y no falla si la clave ya está ausente.
    fn eliminar(&self, clave: &str) -> Result<(), ErrorDominio>;
}

/// Puerto de persistencia local para la configuración y el estado de sincronización personal.
pub trait RepositorioSincronizacionPersonal: RepositorioEventos + RepositorioFusion {
    fn recibir_lotes_sync(
        &mut self,
        entrantes: &[EventoLibro],
        destino: &str,
        lotes: &[String],
        ids: &[String],
    ) -> Result<ResultadoFusion, String>;

    fn listar_conflictos_sync(&self) -> Result<Vec<EventoRechazado>, String>;
    fn dispositivo_id(&self) -> Result<String, String>;
    fn guardar_config_local(&self, clave: &str, valor: &str) -> Result<(), String>;
    fn obtener_config_local(&self, clave: &str) -> Result<Option<String>, String>;
    fn eliminar_config_local(&self, clave: &str) -> Result<(), String>;
    fn lotes_leidos_destino(&self, destino_clave: &str) -> Result<HashSet<String>, String>;
    fn eventos_enviados_destino(&self, destino_clave: &str) -> Result<HashSet<String>, String>;

    fn confirmar_publicacion_sync(
        &self,
        destino: &str,
        lotes: &[String],
        ids: &[String],
        ultima: &str,
    ) -> Result<(), String>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TipoDestinoSync {
    Carpeta,
    Git,
}

/// Configuración pública del destino de sincronización personal.
/// NUNCA contiene la frase de paso ni contraseñas/tokens de Git (van en AlmacenSecretos).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigSyncPersonal {
    pub tipo: TipoDestinoSync,
    /// Ruta de carpeta compartida o URL del repositorio Git (sin credenciales).
    pub destino: String,
    /// Rama de Git (solo aplica si tipo == Git).
    pub rama: Option<String>,
    /// Usuario de Git opcional (el token/contraseña vive en el almacén de secretos del SO).
    pub usuario_git: Option<String>,
}

impl ConfigSyncPersonal {
    pub fn clave_destino(&self) -> String {
        let mut hasher = Sha256::new();
        let prefijo = match self.tipo {
            TipoDestinoSync::Carpeta => "carpeta",
            TipoDestinoSync::Git => "git",
        };
        hasher.update(prefijo.as_bytes());
        hasher.update(b":");
        hasher.update(self.destino.trim().as_bytes());
        hasher.update(b":");
        hasher.update(self.rama.as_deref().unwrap_or("main").trim().as_bytes());
        format!("{:x}", hasher.finalize())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EstadoConfigSyncPersonal {
    pub configurado: bool,
    pub dispositivo_id: String,
    pub tipo: Option<TipoDestinoSync>,
    pub destino: Option<String>,
    pub rama: Option<String>,
    pub usuario_git: Option<String>,
    pub tiene_frase: bool,
    pub tiene_credencial_git: bool,
    pub ultima_sincronizacion: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InformeSyncPersonal {
    pub enviados: usize,
    pub recibidos: usize,
    pub ya_existian: usize,
    pub rechazados: Vec<EventoRechazado>,
    #[serde(default)]
    pub conflictos_pendientes: Vec<EventoRechazado>,
    pub ultima_sincronizacion: String,
}
#[derive(Debug, Clone)]
pub struct ConflictoSync {
    pub rechazo: EventoRechazado,
    pub servidor_id: Option<String>,
}

pub fn conflictos_para_guardar(
    libro: &[EventoLibro],
    entrantes: &[EventoLibro],
    rechazados: &[EventoRechazado],
) -> Vec<ConflictoSync> {
    let mut conflictos = Vec::new();

    for r in rechazados {
        let mut servidor_id = None;

        if let Some(original) = libro.iter().find(|ev| ev.id == r.evento_id) {
            let mut variantes = entrantes.iter().filter(|ev| {
                ev.id == r.evento_id && ev.tipo == r.tipo && !eventos_equivalentes(original, ev)
            });

            if let Some(ev) = variantes.next() {
                servidor_id = servidor_del_conflicto(original, ev);

                if variantes.any(|ev| servidor_del_conflicto(original, ev) != servidor_id) {
                    servidor_id = None;
                }
            }
        }

        let mut rechazo = r.clone();
        rechazo.resuelto = false;
        // Guardamos el motivo original, no el resultado de una decision pasada
        if let Some((motivo, _)) = rechazo.motivo.split_once(DETALLE_RESOLUCION) {
            rechazo.motivo = motivo.to_string();
        }
        conflictos.push(ConflictoSync {
            rechazo,
            servidor_id,
        });
    }

    conflictos
}

pub fn conflictos_con_estado(
    conflictos: Vec<ConflictoSync>,
    eventos: &[EventoLibro],
) -> Result<Vec<EventoRechazado>, String> {
    let estados = if conflictos.iter().any(|c| c.servidor_id.is_some()) {
        estado_resoluciones_gastos(eventos).map_err(|e| e.mensaje)?
    } else {
        std::collections::HashMap::new()
    };

    let mut lista = Vec::new();

    for c in conflictos {
        let mut r = c.rechazo;

        let estado = c.servidor_id.as_ref().and_then(|id| estados.get(id));
        actualizar_estado_conflicto(&mut r, estado);

        if c.servidor_id.is_none()
            && r.tipo == "GastoDeGrupoAplicado"
            && !r.motivo.ends_with(CONFLICTO_NO_RESOLUBLE)
        {
            r.motivo.push_str(CONFLICTO_NO_RESOLUBLE);
        }
        lista.push(r);
    }

    lista.sort_by(|a, b| a.evento_id.cmp(&b.evento_id).then(a.tipo.cmp(&b.tipo)));

    Ok(lista)
}

pub fn consultar_conflictos_sync(
    repo: &impl RepositorioSincronizacionPersonal,
    solo_pendientes: bool,
) -> Result<Vec<EventoRechazado>, ErrorDominio> {
    let mut lista = repo.listar_conflictos_sync().map_err(|_| {
        ErrorDominio::nuevo("almacenamiento", "No se pudieron consultar los conflictos.")
    })?;

    if solo_pendientes {
        lista.retain(|c| !c.resuelto);
    }

    Ok(lista)
}

/// Rechaza URLs de Git que contengan credenciales incrustadas (`https://user:pass@...`).
pub fn validar_url_sin_credenciales(url: &str) -> Result<(), ErrorDominio> {
    if let Some(pos_esquema) = url.find("://") {
        let resto = &url[pos_esquema + 3..];
        let autoridad = resto.split('/').next().unwrap_or("");
        if autoridad.contains('@')
            && (!url.starts_with("ssh://")
                || autoridad.split('@').next().unwrap_or("").contains(':'))
        {
            return Err(ErrorDominio::nuevo(
                "destino",
                "No incluyas usuario ni contraseña en la URL del repositorio. Usa los campos de credenciales para guardarlos de forma segura en el sistema operativo.",
            ));
        }
    }
    Ok(())
}

/// Valida y guarda la configuración local y los secretos de sincronización.
pub fn guardar_configuracion_sync(
    repo: &impl RepositorioSincronizacionPersonal,
    secretos: &dyn AlmacenSecretos,
    config: &ConfigSyncPersonal,
    frase: Option<&str>,
    credencial_git: Option<&str>,
) -> Result<EstadoConfigSyncPersonal, ErrorDominio> {
    if config.destino.trim().is_empty() {
        return Err(ErrorDominio::nuevo(
            "destino",
            "Indica la ruta de la carpeta compartida o la dirección del repositorio Git.",
        ));
    }

    if config.tipo == TipoDestinoSync::Git {
        validar_url_sin_credenciales(&config.destino)?;
    } else if config
        .destino
        .trim()
        .to_ascii_lowercase()
        .starts_with("https://")
        || config
            .destino
            .trim()
            .to_ascii_lowercase()
            .starts_with("http://")
    {
        return Err(ErrorDominio::nuevo(
            "destino",
            "Indica una ruta local a la carpeta sincronizada; los enlaces web de Google Drive no son rutas de carpeta.",
        ));
    }

    // Validar y guardar frase de paso en el almacén de secretos del SO
    if let Some(f) = frase
        && !f.is_empty()
    {
        validar_frase_minima(f)?;
        secretos.guardar(CLAVE_SECRETO_FRASE, f)?;
    } else if secretos.leer(CLAVE_SECRETO_FRASE)?.is_none() {
        return Err(ErrorDominio::nuevo(
            "frase",
            "Ingresa una frase de paso de al menos 12 caracteres para cifrar la sincronización.",
        ));
    }

    if let Some(tok) = credencial_git {
        if tok.trim().is_empty() {
            secretos.eliminar(CLAVE_SECRETO_GIT_TOKEN)?;
        } else {
            secretos.guardar(CLAVE_SECRETO_GIT_TOKEN, tok)?;
        }
    }

    let limpia = ConfigSyncPersonal {
        tipo: config.tipo.clone(),
        destino: config.destino.trim().to_string(),
        rama: config
            .rama
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        usuario_git: config
            .usuario_git
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
    };

    let json = serde_json::to_string(&limpia)
        .map_err(|_| ErrorDominio::nuevo("general", "No se pudo guardar la configuración."))?;
    repo.guardar_config_local(CLAVE_CONFIG_SYNC, &json)
        .map_err(|_| {
            ErrorDominio::nuevo(
                "almacenamiento",
                "No se pudo guardar la configuración local de sincronización.",
            )
        })?;

    obtener_estado_config_sync(repo, secretos)
}

/// Lee la configuración pública de sincronización almacenada en SQLite.
pub fn obtener_configuracion_sync(
    repo: &impl RepositorioSincronizacionPersonal,
) -> Result<Option<ConfigSyncPersonal>, ErrorDominio> {
    let raw = repo.obtener_config_local(CLAVE_CONFIG_SYNC).map_err(|_| {
        ErrorDominio::nuevo(
            "almacenamiento",
            "No se pudo leer la configuración local de sincronización.",
        )
    })?;
    match raw {
        Some(texto) => {
            let cfg: ConfigSyncPersonal = serde_json::from_str(&texto).map_err(|_| {
                ErrorDominio::nuevo(
                    "almacenamiento",
                    "La configuración de sincronización guardada no es válida.",
                )
            })?;
            Ok(Some(cfg))
        }
        None => Ok(None),
    }
}

/// Consulta el estado de configuración y la presencia de secretos guardados.
pub fn obtener_estado_config_sync(
    repo: &impl RepositorioSincronizacionPersonal,
    secretos: &dyn AlmacenSecretos,
) -> Result<EstadoConfigSyncPersonal, ErrorDominio> {
    let dispositivo_id = repo.dispositivo_id().map_err(|_| {
        ErrorDominio::nuevo(
            "almacenamiento",
            "No se pudo leer la configuración local de sincronización.",
        )
    })?;
    let cfg = obtener_configuracion_sync(repo)?;
    let ultima = repo.obtener_config_local(CLAVE_ULTIMA_SYNC).map_err(|_| {
        ErrorDominio::nuevo(
            "almacenamiento",
            "No se pudo leer la configuración local de sincronización.",
        )
    })?;
    let tiene_frase = secretos
        .leer(CLAVE_SECRETO_FRASE)
        .map_err(|_| {
            ErrorDominio::nuevo(
                "secretos",
                "No se pudo consultar el almacén de secretos del sistema operativo. Verifica que el llavero esté desbloqueado.",
            )
        })?
        .is_some();
    let tiene_credencial_git = secretos
        .leer(CLAVE_SECRETO_GIT_TOKEN)
        .map_err(|_| {
            ErrorDominio::nuevo(
                "secretos",
                "No se pudo consultar el almacén de secretos del sistema operativo. Verifica que el llavero esté desbloqueado.",
            )
        })?
        .is_some();

    Ok(EstadoConfigSyncPersonal {
        configurado: cfg.is_some() && tiene_frase,
        dispositivo_id,
        tipo: cfg.as_ref().map(|c| c.tipo.clone()),
        destino: cfg.as_ref().map(|c| c.destino.clone()),
        rama: cfg.as_ref().and_then(|c| c.rama.clone()),
        usuario_git: cfg.as_ref().and_then(|c| c.usuario_git.clone()),
        tiene_frase,
        tiene_credencial_git,
        ultima_sincronizacion: ultima,
    })
}

/// Elimina los secretos del llavero y la configuración local de sincronización.
pub fn limpiar_configuracion_sync(
    repo: &impl RepositorioSincronizacionPersonal,
    secretos: &dyn AlmacenSecretos,
) -> Result<(), ErrorDominio> {
    secretos.eliminar(CLAVE_SECRETO_FRASE).map_err(|_| {
        ErrorDominio::nuevo(
            "secretos",
            "No se pudieron eliminar los secretos del sistema operativo. Verifica que el llavero esté desbloqueado.",
        )
    })?;
    secretos.eliminar(CLAVE_SECRETO_GIT_TOKEN).map_err(|_| {
        ErrorDominio::nuevo(
            "secretos",
            "No se pudieron eliminar los secretos del sistema operativo. Verifica que el llavero esté desbloqueado.",
        )
    })?;
    repo.eliminar_config_local(CLAVE_CONFIG_SYNC).map_err(|_| {
        ErrorDominio::nuevo(
            "almacenamiento",
            "No se pudo eliminar la configuración local de sincronización.",
        )
    })?;
    Ok(())
}

/// Sincroniza lotes cifrados en cuatro pasos usando el puerto de cifrado inyectado.
#[allow(clippy::too_many_arguments)]
pub fn ejecutar_sincronizacion_personal_con_puertos(
    repo: &mut impl RepositorioSincronizacionPersonal,
    transporte: &mut dyn TransporteSincronizacion,
    cifrador: &dyn CifradorRespaldo,
    destino_clave: &str,
    frase: &str,
    reloj: &impl Reloj,
    ids: &impl GeneradorId,
) -> Result<InformeSyncPersonal, ErrorDominio> {
    validar_frase_minima(frase)?;
    let mi_dispositivo = repo
        .dispositivo_id()
        .map_err(|e| ErrorDominio::nuevo("almacenamiento", &e))?;

    let mut total_recibidos = 0usize;
    let mut total_ya_existian = 0usize;
    let mut total_enviados = 0usize;
    let mut todos_rechazados: Vec<EventoRechazado> = Vec::new();
    let mut pendientes_publicados: Vec<String> = Vec::new();
    let mut lotes_por_publicar = HashSet::new();

    for intento in 0..MAX_REINTENTOS_PUBLICACION {
        // Paso 1: Traer
        transporte.preparar().map_err(|e| e.a_error_dominio())?;

        let lotes_disponibles = transporte.listar_lotes().map_err(|e| e.a_error_dominio())?;
        let leidos = repo
            .lotes_leidos_destino(destino_clave)
            .map_err(|e| ErrorDominio::nuevo("almacenamiento", &e))?;

        // Paso 2: Descifrar y recopilar todos los lotes nuevos antes de fusionar en conjunto.
        // Así las dependencias entre dispositivos (p. ej. CuentaCreada en laptop y Movimiento en teléfono)
        // siempre se proyectan juntas en orden determinista sin importar el orden de los lotes.
        let mut eventos_recibidos_lotes = Vec::new();
        let mut claves_lotes_nuevos = Vec::new();
        let mut ids_en_destino = Vec::new();

        for lote in lotes_disponibles {
            let clave_lote = lote.clave();
            if leidos.contains(&clave_lote) || lotes_por_publicar.contains(&clave_lote) {
                continue;
            }
            let bytes = transporte
                .leer_lote(&lote)
                .map_err(|e| e.a_error_dominio())?;
            let plano_bytes = cifrador.descifrar(&bytes, frase)?;
            let plano_texto = String::from_utf8(plano_bytes).map_err(|_| {
                ErrorDominio::nuevo("archivo", crate::respaldo::MENSAJE_FRASE_O_DANADO)
            })?;
            let (_enc, eventos) = parsear_eventos_ndjson(&plano_texto)?;
            // Puede que tengamos lotes propios que no se llegaron a publicar
            if lote.dispositivo_id == mi_dispositivo {
                for ev in &eventos {
                    pendientes_publicados.push(ev.id.clone());
                }

                lotes_por_publicar.insert(clave_lote);
            } else {
                for ev in &eventos {
                    ids_en_destino.push(ev.id.clone());
                }

                claves_lotes_nuevos.push(clave_lote);
            }

            eventos_recibidos_lotes.extend(eventos);
        }

        if !claves_lotes_nuevos.is_empty() || !eventos_recibidos_lotes.is_empty() {
            let res_fusion = repo
                .recibir_lotes_sync(
                    &eventos_recibidos_lotes,
                    destino_clave,
                    &claves_lotes_nuevos,
                    &ids_en_destino,
                )
                .map_err(|e| ErrorDominio::nuevo("sincronizacion", &e))?;

            total_recibidos += res_fusion.nuevos;
            total_ya_existian += res_fusion.ya_existian;
            todos_rechazados.extend(res_fusion.rechazados);
        }

        // Paso 3: Enviar eventos locales que el destino todavía no tiene (RNF-10)
        let ya_en_destino = repo
            .eventos_enviados_destino(destino_clave)
            .map_err(|e| ErrorDominio::nuevo("almacenamiento", &e))?;
        let ya_preparados: HashSet<&str> =
            pendientes_publicados.iter().map(String::as_str).collect();

        let locales = repo
            .obtener_eventos()
            .map_err(|e| ErrorDominio::nuevo("almacenamiento", &e))?;
        let faltantes: Vec<_> = locales
            .into_iter()
            .filter(|ev| !ya_en_destino.contains(&ev.id) && !ya_preparados.contains(ev.id.as_str()))
            .collect();

        if !faltantes.is_empty() {
            let ahora = reloj.ahora();
            let ndjson = serializar_eventos_ndjson(&faltantes, ahora)?;
            let cifrado = cifrador.cifrar(ndjson.as_bytes(), frase)?;
            let nombre_lote = format!(
                "{}-{}{EXTENSION_LOTE}",
                ahora.timestamp_millis(),
                ids.nuevo_id()
            );

            transporte
                .escribir_lote(&mi_dispositivo, &nombre_lote, &cifrado)
                .map_err(|e| e.a_error_dominio())?;

            let ref_lote = ReferenciaLote {
                dispositivo_id: mi_dispositivo.clone(),
                nombre_archivo: nombre_lote,
            };
            lotes_por_publicar.insert(ref_lote.clave());

            for ev in &faltantes {
                pendientes_publicados.push(ev.id.clone());
            }
            total_enviados += faltantes.len();
        }

        // Paso 4: Publicar
        let mensaje = format!(
            "Sincronización Cuentas Claras ({} eventos nuevos)",
            pendientes_publicados.len()
        );
        match transporte
            .publicar(&mensaje)
            .map_err(|e| e.a_error_dominio())?
        {
            ResultadoPublicacion::Publicado => {
                let conflictos = consultar_conflictos_sync(repo, false)?;

                for r in &mut todos_rechazados {
                    if let Some(c) = conflictos
                        .iter()
                        .find(|c| c.evento_id == r.evento_id && c.tipo == r.tipo)
                    {
                        r.resuelto = c.resuelto;
                        r.motivo = c.motivo.clone();
                    }
                }

                let conflictos_pendientes =
                    conflictos.into_iter().filter(|c| !c.resuelto).collect();
                let ahora_iso = reloj.ahora().to_rfc3339();
                let lotes: Vec<String> = lotes_por_publicar.into_iter().collect();

                repo.confirmar_publicacion_sync(
                    destino_clave,
                    &lotes,
                    &pendientes_publicados,
                    &ahora_iso,
                )
                .map_err(|e| ErrorDominio::nuevo("almacenamiento", &e))?;
                return Ok(InformeSyncPersonal {
                    enviados: total_enviados,
                    recibidos: total_recibidos,
                    ya_existian: total_ya_existian,
                    rechazados: todos_rechazados,
                    conflictos_pendientes,
                    ultima_sincronizacion: ahora_iso,
                });
            }
            ResultadoPublicacion::RemotoActualizado => {
                if intento + 1 == MAX_REINTENTOS_PUBLICACION {
                    return Err(ErrorDominio::nuevo(
                        "destino",
                        "El repositorio cambió varias veces durante la sincronización. Vuelve a intentarlo en unos segundos.",
                    ));
                }
                continue;
            }
        }
    }

    Err(ErrorDominio::nuevo(
        "destino",
        "No se pudo completar la publicación en el destino; se reintentará.",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fusion_eventos::preparar_fusion;
    use crate::respaldo::{ErrorCifrado, FORMATO_CIFRADO, LONGITUD_MINIMA_FRASE};
    use crate::transporte_sincronizacion::ErrorTransporte;
    use chrono::{DateTime, Utc};
    use cuentas_claras_dominio::{EventoLibro, ResultadoFusion};
    use std::cell::Cell;
    use std::collections::{BTreeMap, HashMap};
    use std::sync::{Arc, Mutex};

    struct RepoSyncMemoria {
        dispositivo: String,
        eventos: Vec<EventoLibro>,
        conflictos: Vec<ConflictoSync>,
        config: Mutex<HashMap<String, String>>,
        lotes_leidos: Mutex<HashMap<String, HashSet<String>>>,
        eventos_enviados: Mutex<HashMap<String, HashSet<String>>>,
    }

    impl RepoSyncMemoria {
        fn nuevo(dispositivo: &str) -> Self {
            Self {
                dispositivo: dispositivo.into(),
                eventos: Vec::new(),
                conflictos: Vec::new(),
                config: Mutex::new(HashMap::new()),
                lotes_leidos: Mutex::new(HashMap::new()),
                eventos_enviados: Mutex::new(HashMap::new()),
            }
        }
        fn guardar_marcas_sync(&self, destino: &str, lotes: &[String], ids: &[String]) {
            let mut leidos = self.lotes_leidos.lock().unwrap();
            let lista = leidos.entry(destino.to_string()).or_default();

            for lote in lotes {
                lista.insert(lote.clone());
            }

            let mut enviados = self.eventos_enviados.lock().unwrap();
            let lista = enviados.entry(destino.to_string()).or_default();

            for id in ids {
                lista.insert(id.clone());
            }
        }
    }

    impl RepositorioEventos for RepoSyncMemoria {
        fn guardar_evento(&mut self, evento: &EventoLibro) -> Result<(), String> {
            self.eventos.push(evento.clone());
            Ok(())
        }
        fn obtener_eventos(&self) -> Result<Vec<EventoLibro>, String> {
            Ok(self.eventos.clone())
        }
    }

    impl RepositorioFusion for RepoSyncMemoria {
        fn fusionar_eventos(
            &mut self,
            entrantes: &[EventoLibro],
        ) -> Result<ResultadoFusion, String> {
            let (nuevos, informe) =
                preparar_fusion(&self.eventos, entrantes).map_err(|e| e.mensaje)?;
            self.eventos.extend(nuevos);
            Ok(informe)
        }
    }

    impl RepositorioSincronizacionPersonal for RepoSyncMemoria {
        fn recibir_lotes_sync(
            &mut self,
            entrantes: &[EventoLibro],
            destino: &str,
            lotes: &[String],
            ids: &[String],
        ) -> Result<ResultadoFusion, String> {
            let res = self.fusionar_eventos(entrantes)?;
            let nuevos = conflictos_para_guardar(&self.eventos, entrantes, &res.rechazados);

            for c in nuevos {
                if let Some(anterior) = self.conflictos.iter_mut().find(|a| {
                    a.rechazo.evento_id == c.rechazo.evento_id && a.rechazo.tipo == c.rechazo.tipo
                }) {
                    if anterior.servidor_id != c.servidor_id {
                        anterior.servidor_id = None;
                    }
                } else {
                    self.conflictos.push(c);
                }
            }
            self.guardar_marcas_sync(destino, lotes, ids);
            Ok(res)
        }

        fn listar_conflictos_sync(&self) -> Result<Vec<EventoRechazado>, String> {
            conflictos_con_estado(self.conflictos.clone(), &self.eventos)
        }
        fn dispositivo_id(&self) -> Result<String, String> {
            Ok(self.dispositivo.clone())
        }
        fn guardar_config_local(&self, clave: &str, valor: &str) -> Result<(), String> {
            self.config
                .lock()
                .unwrap()
                .insert(clave.into(), valor.into());
            Ok(())
        }
        fn obtener_config_local(&self, clave: &str) -> Result<Option<String>, String> {
            Ok(self.config.lock().unwrap().get(clave).cloned())
        }
        fn eliminar_config_local(&self, clave: &str) -> Result<(), String> {
            self.config.lock().unwrap().remove(clave);
            Ok(())
        }
        fn lotes_leidos_destino(&self, destino_clave: &str) -> Result<HashSet<String>, String> {
            Ok(self
                .lotes_leidos
                .lock()
                .unwrap()
                .get(destino_clave)
                .cloned()
                .unwrap_or_default())
        }
        fn eventos_enviados_destino(&self, destino_clave: &str) -> Result<HashSet<String>, String> {
            Ok(self
                .eventos_enviados
                .lock()
                .unwrap()
                .get(destino_clave)
                .cloned()
                .unwrap_or_default())
        }
        fn confirmar_publicacion_sync(
            &self,
            destino: &str,
            lotes: &[String],
            ids: &[String],
            ultima: &str,
        ) -> Result<(), String> {
            self.guardar_marcas_sync(destino, lotes, ids);
            self.guardar_config_local(CLAVE_ULTIMA_SYNC, ultima)
        }
    }

    #[derive(Default)]
    struct SecretosMemoria(Mutex<HashMap<String, String>>);
    impl AlmacenSecretos for SecretosMemoria {
        fn guardar(&self, clave: &str, valor: &str) -> Result<(), ErrorDominio> {
            self.0.lock().unwrap().insert(clave.into(), valor.into());
            Ok(())
        }
        fn leer(&self, clave: &str) -> Result<Option<String>, ErrorDominio> {
            Ok(self.0.lock().unwrap().get(clave).cloned())
        }
        fn eliminar(&self, clave: &str) -> Result<(), ErrorDominio> {
            self.0.lock().unwrap().remove(clave);
            Ok(())
        }
    }

    #[derive(Clone, Default)]
    struct TransporteMemoriaPrueba {
        lotes: Arc<Mutex<BTreeMap<ReferenciaLote, Vec<u8>>>>,
    }
    impl TransporteSincronizacion for TransporteMemoriaPrueba {
        fn preparar(&mut self) -> Result<(), ErrorTransporte> {
            Ok(())
        }
        fn listar_lotes(&self) -> Result<Vec<ReferenciaLote>, ErrorTransporte> {
            Ok(self.lotes.lock().unwrap().keys().cloned().collect())
        }
        fn leer_lote(&self, lote: &ReferenciaLote) -> Result<Vec<u8>, ErrorTransporte> {
            self.lotes
                .lock()
                .unwrap()
                .get(lote)
                .cloned()
                .ok_or_else(|| ErrorTransporte::ErrorOperacion("Lote ausente".into()))
        }
        fn escribir_lote(
            &mut self,
            dispositivo_id: &str,
            nombre_archivo: &str,
            contenido: &[u8],
        ) -> Result<(), ErrorTransporte> {
            self.lotes.lock().unwrap().insert(
                ReferenciaLote {
                    dispositivo_id: dispositivo_id.into(),
                    nombre_archivo: nombre_archivo.into(),
                },
                contenido.to_vec(),
            );
            Ok(())
        }
        fn publicar(&mut self, _mensaje: &str) -> Result<ResultadoPublicacion, ErrorTransporte> {
            Ok(ResultadoPublicacion::Publicado)
        }
    }

    struct CifradorFalso;
    impl CifradorRespaldo for CifradorFalso {
        fn cifrar(&self, texto_plano: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
            if frase.chars().count() < LONGITUD_MINIMA_FRASE {
                return Err(ErrorCifrado::FraseCorta);
            }
            let mut salida = FORMATO_CIFRADO.as_bytes().to_vec();
            salida.push(b'|');
            salida.extend_from_slice(frase.as_bytes());
            salida.push(b'|');
            salida.extend_from_slice(texto_plano);
            Ok(salida)
        }
        fn descifrar(&self, contenido: &[u8], frase: &str) -> Result<Vec<u8>, ErrorCifrado> {
            let resto = contenido
                .strip_prefix(FORMATO_CIFRADO.as_bytes())
                .and_then(|b| b.strip_prefix(b"|"))
                .ok_or(ErrorCifrado::FormatoInvalido)?;
            let prefijo = format!("{frase}|");
            let plano = resto
                .strip_prefix(prefijo.as_bytes())
                .ok_or(ErrorCifrado::AutenticacionFallida)?;
            Ok(plano.to_vec())
        }
    }

    struct RelojFijo;
    impl Reloj for RelojFijo {
        fn ahora(&self) -> DateTime<Utc> {
            DateTime::parse_from_rfc3339("2026-11-01T10:00:00Z")
                .unwrap()
                .with_timezone(&Utc)
        }
    }

    #[derive(Default)]
    struct IdsSecuenciales(Cell<usize>);
    impl GeneradorId for IdsSecuenciales {
        fn nuevo_id(&self) -> String {
            let n = self.0.get() + 1;
            self.0.set(n);
            format!("lote-{n}")
        }
    }

    fn evento_cuenta(id: &str, dispositivo: &str, nombre: &str) -> EventoLibro {
        EventoLibro {
            id: id.into(),
            tipo: "CuentaCreada".into(),
            momento_registro: RelojFijo.ahora(),
            dispositivo_origen: dispositivo.into(),
            datos_json: format!(
                r#"{{"cuenta_id":"cta-{id}","nombre":"{nombre}","tipo":"efectivo","saldo_inicial":{{"cantidad":"50.00","moneda":"USD"}}}}"#
            ),
        }
    }

    #[test]
    fn carpeta_rechaza_enlace_web_antes_de_guardar_secretos() {
        let repo = RepoSyncMemoria::nuevo("laptop-1");
        let secretos = SecretosMemoria::default();
        let config = ConfigSyncPersonal {
            tipo: TipoDestinoSync::Carpeta,
            destino: "https://drive.google.com/drive/folders/123".into(),
            rama: None,
            usuario_git: None,
        };
        let error =
            guardar_configuracion_sync(&repo, &secretos, &config, Some("frase-segura-123"), None)
                .unwrap_err();
        assert_eq!(error.campo, "destino");
        assert!(
            !obtener_estado_config_sync(&repo, &secretos)
                .unwrap()
                .configurado
        );
    }

    #[test]
    fn configuracion_valida_url_guarda_consulta_y_limpia_en_memoria() {
        let repo = RepoSyncMemoria::nuevo("laptop-1");
        let secretos = SecretosMemoria::default();

        let url_mala = ConfigSyncPersonal {
            tipo: TipoDestinoSync::Git,
            destino: "https://user:token@github.com/u/repo.git".into(),
            rama: Some("main".into()),
            usuario_git: None,
        };
        assert_eq!(
            guardar_configuracion_sync(&repo, &secretos, &url_mala, Some("frase-segura-123"), None)
                .unwrap_err()
                .campo,
            "destino"
        );

        let cfg = ConfigSyncPersonal {
            tipo: TipoDestinoSync::Git,
            destino: "https://github.com/u/repo.git".into(),
            rama: Some("main".into()),
            usuario_git: Some("ana".into()),
        };
        let estado = guardar_configuracion_sync(
            &repo,
            &secretos,
            &cfg,
            Some("frase-segura-123"),
            Some("ghp_token"),
        )
        .unwrap();
        assert!(estado.configurado);
        assert!(estado.tiene_frase);
        assert!(estado.tiene_credencial_git);
        assert_eq!(estado.dispositivo_id, "laptop-1");

        limpiar_configuracion_sync(&repo, &secretos).unwrap();
        let limpio = obtener_estado_config_sync(&repo, &secretos).unwrap();
        assert!(!limpio.configurado);
        assert!(!limpio.tiene_frase);
    }

    #[test]
    fn sincronizacion_en_cuatro_pasos_converge_entre_dos_dispositivos_en_memoria() {
        let mut disp_a = RepoSyncMemoria::nuevo("laptop");
        let mut disp_b = RepoSyncMemoria::nuevo("telefono");
        disp_a
            .guardar_evento(&evento_cuenta(
                "00000000-0000-0000-0000-000000000010",
                "laptop",
                "Cartera",
            ))
            .unwrap();
        disp_b
            .guardar_evento(&evento_cuenta(
                "00000000-0000-0000-0000-000000000020",
                "telefono",
                "Banco",
            ))
            .unwrap();

        let mut transporte = TransporteMemoriaPrueba::default();
        let ids = IdsSecuenciales::default();
        let frase = "frase-sincronizacion-segura";

        let inf_a1 = ejecutar_sincronizacion_personal_con_puertos(
            &mut disp_a,
            &mut transporte,
            &CifradorFalso,
            "dest-1",
            frase,
            &RelojFijo,
            &ids,
        )
        .unwrap();
        assert_eq!(inf_a1.enviados, 1);
        assert_eq!(inf_a1.recibidos, 0);

        let inf_b1 = ejecutar_sincronizacion_personal_con_puertos(
            &mut disp_b,
            &mut transporte,
            &CifradorFalso,
            "dest-1",
            frase,
            &RelojFijo,
            &ids,
        )
        .unwrap();
        assert_eq!(inf_b1.recibidos, 1);
        assert_eq!(inf_b1.enviados, 1);

        let inf_a2 = ejecutar_sincronizacion_personal_con_puertos(
            &mut disp_a,
            &mut transporte,
            &CifradorFalso,
            "dest-1",
            frase,
            &RelojFijo,
            &ids,
        )
        .unwrap();
        assert_eq!(inf_a2.recibidos, 1);
        assert_eq!(inf_a2.enviados, 0);
        assert_eq!(disp_a.eventos.len(), 2);
        assert_eq!(disp_b.eventos.len(), 2);

        let inf_b2 = ejecutar_sincronizacion_personal_con_puertos(
            &mut disp_b,
            &mut transporte,
            &CifradorFalso,
            "dest-1",
            frase,
            &RelojFijo,
            &ids,
        )
        .unwrap();
        assert_eq!(inf_b2.recibidos, 0);
        assert_eq!(inf_b2.enviados, 0);
    }
}
