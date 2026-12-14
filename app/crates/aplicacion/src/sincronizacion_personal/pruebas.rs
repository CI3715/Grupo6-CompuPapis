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
