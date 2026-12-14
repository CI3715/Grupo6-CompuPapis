//! Casos de uso de búsqueda de usuarios y amistades independientes de HTTP y PostgreSQL
use super::repositorio::RepositorioSocial;
use crate::{
    amistades_db::{Amigo, SolicitudPendiente},
    usuarios_db::UsuarioBuscado,
};
use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum ErrorSocial {
    UsuarioNoEncontrado,
    AutoInvitacion,
    YaExisteSolicitudOAmistad,
    SolicitudNoEncontrada,
    SoloDestinatario,
    SolicitudYaRespondida,
    AmistadNoEncontrada,
    Interno,
}

pub struct ResumenAmistades {
    pub amigos: Vec<Amigo>,
    pub enviadas: Vec<SolicitudPendiente>,
    pub recibidas: Vec<SolicitudPendiente>,
}

pub async fn buscar_usuario<R: RepositorioSocial>(
    repo: &R,
    nombre: &str,
) -> Result<UsuarioBuscado, ErrorSocial> {
    repo.buscar_usuario_por_nombre(nombre)
        .await
        .map_err(|_| ErrorSocial::Interno)?
        .ok_or(ErrorSocial::UsuarioNoEncontrado)
}

pub async fn invitar_amistad<R: RepositorioSocial>(
    repo: &R,
    emisor_id: Uuid,
    nombre_destinatario: &str,
    solicitud_id: Uuid,
    ahora: DateTime<Utc>,
) -> Result<Uuid, ErrorSocial> {
    let destinatario = repo
        .buscar_usuario_por_nombre(nombre_destinatario)
        .await
        .map_err(|_| ErrorSocial::Interno)?
        .ok_or(ErrorSocial::UsuarioNoEncontrado)?
        .id;
    if emisor_id == destinatario {
        return Err(ErrorSocial::AutoInvitacion);
    }
    let creada = repo
        .guardar_solicitud(solicitud_id, emisor_id, destinatario, ahora)
        .await
        .map_err(|_| ErrorSocial::Interno)?;
    if !creada {
        return Err(ErrorSocial::YaExisteSolicitudOAmistad);
    }
    Ok(solicitud_id)
}

pub async fn responder_invitacion<R: RepositorioSocial>(
    repo: &R,
    usuario_id: Uuid,
    solicitud_id: Uuid,
    aceptar: bool,
    amistad_id: Uuid,
    ahora: DateTime<Utc>,
) -> Result<&'static str, ErrorSocial> {
    let solicitud = repo
        .obtener_solicitud(solicitud_id)
        .await
        .map_err(|_| ErrorSocial::Interno)?
        .ok_or(ErrorSocial::SolicitudNoEncontrada)?;
    if solicitud.destinatario_id != usuario_id {
        return Err(ErrorSocial::SoloDestinatario);
    }
    if solicitud.estado != "pendiente" {
        return Err(ErrorSocial::SolicitudYaRespondida);
    }
    let ok = if aceptar {
        repo.aceptar_solicitud(solicitud_id, usuario_id, amistad_id, ahora)
            .await
    } else {
        repo.rechazar_solicitud(solicitud_id, usuario_id, ahora)
            .await
    }
    .map_err(|_| ErrorSocial::Interno)?;
    if !ok {
        return Err(ErrorSocial::SolicitudYaRespondida);
    }
    Ok(if aceptar { "aceptada" } else { "rechazada" })
}

pub async fn listar_amistades<R: RepositorioSocial>(
    repo: &R,
    usuario_id: Uuid,
) -> Result<ResumenAmistades, ErrorSocial> {
    let amigos = repo
        .listar_amigos(usuario_id)
        .await
        .map_err(|_| ErrorSocial::Interno)?;
    let enviadas = repo
        .solicitudes_enviadas(usuario_id)
        .await
        .map_err(|_| ErrorSocial::Interno)?;
    let recibidas = repo
        .solicitudes_recibidas(usuario_id)
        .await
        .map_err(|_| ErrorSocial::Interno)?;
    Ok(ResumenAmistades {
        amigos,
        enviadas,
        recibidas,
    })
}

pub async fn eliminar_amistad<R: RepositorioSocial>(
    repo: &R,
    amistad_id: Uuid,
    usuario_id: Uuid,
) -> Result<(), ErrorSocial> {
    let eliminada = repo
        .eliminar_amistad(amistad_id, usuario_id)
        .await
        .map_err(|_| ErrorSocial::Interno)?;
    if !eliminada {
        return Err(ErrorSocial::AmistadNoEncontrada);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::social::repositorio::{ErrorRepositorio, EstadoSolicitud};
    use std::sync::Mutex;

    struct UsuarioFake {
        id: Uuid,
        nombre_usuario: String,
        nombre_visible: String,
    }

    struct SolicitudFake {
        id: Uuid,
        emisor_id: Uuid,
        destinatario_id: Uuid,
        estado: String,
        creada_en: DateTime<Utc>,
    }

    struct AmistadFake {
        id: Uuid,
        u1: Uuid,
        u2: Uuid,
    }

    #[derive(Default)]
    struct EstadoFake {
        usuarios: Vec<UsuarioFake>,
        solicitudes: Vec<SolicitudFake>,
        amistades: Vec<AmistadFake>,
    }

    #[derive(Default)]
    struct FakeSocial(Mutex<EstadoFake>);

    impl FakeSocial {
        fn agregar_usuario(&self, nombre: &str, visible: &str) -> Uuid {
            let id = Uuid::new_v4();
            self.0.lock().unwrap().usuarios.push(UsuarioFake {
                id,
                nombre_usuario: nombre.into(),
                nombre_visible: visible.into(),
            });
            id
        }
    }

    impl RepositorioSocial for FakeSocial {
        async fn buscar_usuario_por_nombre(
            &self,
            nombre: &str,
        ) -> Result<Option<UsuarioBuscado>, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .usuarios
                .iter()
                .find(|u| u.nombre_usuario == nombre)
                .map(|u| UsuarioBuscado {
                    id: u.id,
                    nombre_usuario: u.nombre_usuario.clone(),
                    nombre_visible: u.nombre_visible.clone(),
                }))
        }

        async fn guardar_solicitud(
            &self,
            id: Uuid,
            emisor: Uuid,
            destinatario: Uuid,
            ahora: DateTime<Utc>,
        ) -> Result<bool, ErrorRepositorio> {
            let mut st = self.0.lock().unwrap();
            let ya_amigos = st.amistades.iter().any(|a| {
                (a.u1 == emisor && a.u2 == destinatario) || (a.u1 == destinatario && a.u2 == emisor)
            });
            let pendiente = st.solicitudes.iter().any(|s| {
                s.estado == "pendiente"
                    && ((s.emisor_id == emisor && s.destinatario_id == destinatario)
                        || (s.emisor_id == destinatario && s.destinatario_id == emisor))
            });
            if ya_amigos || pendiente {
                return Ok(false);
            }
            st.solicitudes.push(SolicitudFake {
                id,
                emisor_id: emisor,
                destinatario_id: destinatario,
                estado: "pendiente".into(),
                creada_en: ahora,
            });
            Ok(true)
        }

        async fn obtener_solicitud(
            &self,
            id: Uuid,
        ) -> Result<Option<EstadoSolicitud>, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .solicitudes
                .iter()
                .find(|s| s.id == id)
                .map(|s| EstadoSolicitud {
                    destinatario_id: s.destinatario_id,
                    estado: s.estado.clone(),
                }))
        }

        async fn aceptar_solicitud(
            &self,
            solicitud_id: Uuid,
            destinatario: Uuid,
            amistad_id: Uuid,
            _ahora: DateTime<Utc>,
        ) -> Result<bool, ErrorRepositorio> {
            let mut st = self.0.lock().unwrap();
            let Some(sol) = st
                .solicitudes
                .iter_mut()
                .find(|s| s.id == solicitud_id && s.destinatario_id == destinatario)
            else {
                return Ok(false);
            };
            if sol.estado != "pendiente" {
                return Ok(false);
            }
            sol.estado = "aceptada".into();
            let emisor = sol.emisor_id;
            st.amistades.push(AmistadFake {
                id: amistad_id,
                u1: emisor,
                u2: destinatario,
            });
            Ok(true)
        }

        async fn rechazar_solicitud(
            &self,
            solicitud_id: Uuid,
            destinatario: Uuid,
            _ahora: DateTime<Utc>,
        ) -> Result<bool, ErrorRepositorio> {
            let mut st = self.0.lock().unwrap();
            let Some(sol) = st
                .solicitudes
                .iter_mut()
                .find(|s| s.id == solicitud_id && s.destinatario_id == destinatario)
            else {
                return Ok(false);
            };
            if sol.estado != "pendiente" {
                return Ok(false);
            }
            sol.estado = "rechazada".into();
            Ok(true)
        }

        async fn listar_amigos(&self, usuario_id: Uuid) -> Result<Vec<Amigo>, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .amistades
                .iter()
                .filter_map(|a| {
                    let otro_id = if a.u1 == usuario_id {
                        a.u2
                    } else if a.u2 == usuario_id {
                        a.u1
                    } else {
                        return None;
                    };
                    let u = st.usuarios.iter().find(|u| u.id == otro_id)?;
                    Some(Amigo {
                        amistad_id: a.id,
                        id: u.id,
                        nombre_usuario: u.nombre_usuario.clone(),
                        nombre_visible: u.nombre_visible.clone(),
                    })
                })
                .collect())
        }

        async fn solicitudes_enviadas(
            &self,
            usuario_id: Uuid,
        ) -> Result<Vec<SolicitudPendiente>, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .solicitudes
                .iter()
                .filter(|s| s.emisor_id == usuario_id && s.estado == "pendiente")
                .filter_map(|s| {
                    let u = st.usuarios.iter().find(|u| u.id == s.destinatario_id)?;
                    Some(SolicitudPendiente {
                        id: s.id,
                        emisor_id: s.emisor_id,
                        destinatario_id: s.destinatario_id,
                        creada_en: s.creada_en,
                        nombre_usuario: u.nombre_usuario.clone(),
                        nombre_visible: u.nombre_visible.clone(),
                    })
                })
                .collect())
        }

        async fn solicitudes_recibidas(
            &self,
            usuario_id: Uuid,
        ) -> Result<Vec<SolicitudPendiente>, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .solicitudes
                .iter()
                .filter(|s| s.destinatario_id == usuario_id && s.estado == "pendiente")
                .filter_map(|s| {
                    let u = st.usuarios.iter().find(|u| u.id == s.emisor_id)?;
                    Some(SolicitudPendiente {
                        id: s.id,
                        emisor_id: s.emisor_id,
                        destinatario_id: s.destinatario_id,
                        creada_en: s.creada_en,
                        nombre_usuario: u.nombre_usuario.clone(),
                        nombre_visible: u.nombre_visible.clone(),
                    })
                })
                .collect())
        }

        async fn eliminar_amistad(
            &self,
            amistad_id: Uuid,
            usuario_id: Uuid,
        ) -> Result<bool, ErrorRepositorio> {
            let mut st = self.0.lock().unwrap();
            let antes = st.amistades.len();
            st.amistades
                .retain(|a| !(a.id == amistad_id && (a.u1 == usuario_id || a.u2 == usuario_id)));
            Ok(st.amistades.len() < antes)
        }
    }

    #[tokio::test]
    async fn flujo_completo_de_amistad_con_repositorio_falso() {
        let repo = FakeSocial::default();
        let ana = repo.agregar_usuario("ana", "Ana");
        let beto = repo.agregar_usuario("beto", "Beto");
        let carla = repo.agregar_usuario("carla", "Carla");
        let ahora = Utc::now();

        assert_eq!(buscar_usuario(&repo, "beto").await.unwrap().id, beto);
        assert_eq!(
            buscar_usuario(&repo, "be").await.err(),
            Some(ErrorSocial::UsuarioNoEncontrado)
        );
        assert_eq!(
            invitar_amistad(&repo, ana, "ana", Uuid::new_v4(), ahora)
                .await
                .err(),
            Some(ErrorSocial::AutoInvitacion)
        );

        let sol_id = invitar_amistad(&repo, ana, "beto", Uuid::new_v4(), ahora)
            .await
            .unwrap();
        assert_eq!(
            invitar_amistad(&repo, beto, "ana", Uuid::new_v4(), ahora)
                .await
                .err(),
            Some(ErrorSocial::YaExisteSolicitudOAmistad)
        );
        assert_eq!(
            responder_invitacion(&repo, carla, sol_id, true, Uuid::new_v4(), ahora)
                .await
                .err(),
            Some(ErrorSocial::SoloDestinatario)
        );

        let amistad_id = Uuid::new_v4();
        let estado = responder_invitacion(&repo, beto, sol_id, true, amistad_id, ahora)
            .await
            .unwrap();
        assert_eq!(estado, "aceptada");
        assert_eq!(
            responder_invitacion(&repo, beto, sol_id, false, Uuid::new_v4(), ahora)
                .await
                .err(),
            Some(ErrorSocial::SolicitudYaRespondida)
        );

        let resumen = listar_amistades(&repo, ana).await.unwrap();
        assert_eq!(resumen.amigos.len(), 1);
        assert_eq!(resumen.amigos[0].nombre_usuario, "beto");

        eliminar_amistad(&repo, amistad_id, ana).await.unwrap();
        assert_eq!(
            eliminar_amistad(&repo, amistad_id, ana).await.err(),
            Some(ErrorSocial::AmistadNoEncontrada)
        );
    }
}
