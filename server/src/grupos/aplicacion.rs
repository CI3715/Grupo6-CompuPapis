//! Casos de uso de grupos independientes de HTTP y PostgreSQL.
use super::repositorio::{
    ErrorRepositorio, GrupoInfo, GrupoResumen, MiembroGrupo, RepositorioGrupos,
};
use crate::gastos_db::{Balance, GastoGuardado};
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum ErrorGrupo {
    DatosInvalidos,
    Oculto,
    SoloAdmin,
    SoloAmigos,
    ConflictoInvitacion,
    SinInvitacionPendiente,
    Interno,
}

pub struct ListadoGrupos {
    pub grupos: Vec<GrupoResumen>,
    pub invitaciones: Vec<GrupoResumen>,
}

pub struct DetalleGrupo {
    pub info: GrupoInfo,
    pub miembros: Vec<MiembroGrupo>,
    pub gastos: Vec<GastoGuardado>,
    pub balances: Vec<Balance>,
}

pub async fn crear_grupo<R: RepositorioGrupos>(
    repo: &R,
    id: Uuid,
    creador_id: Uuid,
    nombre: &str,
    descripcion: Option<&str>,
    moneda: &str,
    actividad: Option<&str>,
) -> Result<Uuid, ErrorGrupo> {
    let nombre_limpio = nombre.trim();
    if nombre_limpio.is_empty()
        || !(moneda.len() == 3
            || moneda == "USDT"
            || moneda == "USDC"
            || moneda == "TUSD"
            || moneda == "USDD"
            || moneda == "PYUSD"
            || moneda == "RLUSD"
            || moneda == "USDG"
            || moneda == "EURC"
            || moneda == "FDUSD")
        || !moneda.bytes().all(|x| x.is_ascii_uppercase())
    {
        return Err(ErrorGrupo::DatosInvalidos);
    }
    let actividad_limpia = actividad.map(str::trim).filter(|x| !x.is_empty());
    repo.crear_grupo(
        id,
        creador_id,
        nombre_limpio,
        descripcion,
        moneda,
        actividad_limpia,
    )
    .await
    .map_err(|_| ErrorGrupo::Interno)?;
    Ok(id)
}

pub async fn listar_grupos<R: RepositorioGrupos>(
    repo: &R,
    usuario_id: Uuid,
) -> Result<ListadoGrupos, ErrorGrupo> {
    let filas = repo
        .listar_por_usuario(usuario_id)
        .await
        .map_err(|_| ErrorGrupo::Interno)?;
    let mut grupos = Vec::new();
    let mut invitaciones = Vec::new();
    for item in filas {
        if item.estado_invitacion == "aceptada" {
            grupos.push(item);
        } else {
            invitaciones.push(item);
        }
    }
    Ok(ListadoGrupos {
        grupos,
        invitaciones,
    })
}

pub async fn invitar_miembro<R: RepositorioGrupos>(
    repo: &R,
    solicitante_id: Uuid,
    grupo_id: Uuid,
    invitado_id: Uuid,
) -> Result<(), ErrorGrupo> {
    let es_admin = repo
        .es_miembro_admin(grupo_id, solicitante_id)
        .await
        .map_err(|_| ErrorGrupo::Interno)?
        .ok_or(ErrorGrupo::Oculto)?;
    if !es_admin {
        return Err(ErrorGrupo::SoloAdmin);
    }
    if !repo
        .son_amigos(solicitante_id, invitado_id)
        .await
        .map_err(|_| ErrorGrupo::Interno)?
    {
        return Err(ErrorGrupo::SoloAmigos);
    }
    let creada = repo
        .invitar_miembro(grupo_id, invitado_id)
        .await
        .map_err(|_| ErrorGrupo::Interno)?;
    if !creada {
        return Err(ErrorGrupo::ConflictoInvitacion);
    }
    Ok(())
}

pub async fn responder_invitacion<R: RepositorioGrupos>(
    repo: &R,
    usuario_id: Uuid,
    grupo_id: Uuid,
    aceptar: bool,
) -> Result<&'static str, ErrorGrupo> {
    let estado = if aceptar { "aceptada" } else { "rechazada" };
    let actualizada = repo
        .responder_invitacion(grupo_id, usuario_id, estado)
        .await
        .map_err(|_| ErrorGrupo::Interno)?;
    if !actualizada {
        return Err(ErrorGrupo::SinInvitacionPendiente);
    }
    Ok(estado)
}

pub async fn obtener_detalle<R: RepositorioGrupos>(
    repo: &R,
    usuario_id: Uuid,
    grupo_id: Uuid,
) -> Result<DetalleGrupo, ErrorGrupo> {
    repo.es_miembro_admin(grupo_id, usuario_id)
        .await
        .map_err(|_| ErrorGrupo::Interno)?
        .ok_or(ErrorGrupo::Oculto)?;
    let info = repo
        .obtener_info(grupo_id)
        .await
        .map_err(|_| ErrorGrupo::Interno)?
        .ok_or(ErrorGrupo::Oculto)?;
    let miembros = repo
        .listar_miembros_aceptados(grupo_id)
        .await
        .map_err(|_| ErrorGrupo::Interno)?;
    let (gastos, balances) = repo
        .consultar_gastos_y_balances(usuario_id, grupo_id)
        .await
        .map_err(|e| match e {
            ErrorRepositorio::SinAcceso => ErrorGrupo::Oculto,
            ErrorRepositorio::Almacenamiento => ErrorGrupo::Interno,
        })?;
    Ok(DetalleGrupo {
        info,
        miembros,
        gastos,
        balances,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct GrupoFake {
        id: Uuid,
        nombre: String,
        descripcion: Option<String>,
        moneda: String,
        actividad: Option<String>,
    }

    struct MembresiaFake {
        grupo_id: Uuid,
        usuario_id: Uuid,
        es_admin: bool,
        estado: String,
    }

    #[derive(Default)]
    struct EstadoFake {
        grupos: Vec<GrupoFake>,
        membresias: Vec<MembresiaFake>,
        amistades: Vec<(Uuid, Uuid)>,
    }

    #[derive(Default)]
    struct FakeGrupos(Mutex<EstadoFake>);

    impl FakeGrupos {
        fn hacer_amigos(&self, a: Uuid, b: Uuid) {
            self.0.lock().unwrap().amistades.push((a, b));
        }
    }

    impl RepositorioGrupos for FakeGrupos {
        async fn es_miembro_admin(
            &self,
            grupo_id: Uuid,
            usuario_id: Uuid,
        ) -> Result<Option<bool>, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .membresias
                .iter()
                .find(|m| {
                    m.grupo_id == grupo_id && m.usuario_id == usuario_id && m.estado == "aceptada"
                })
                .map(|m| m.es_admin))
        }

        async fn crear_grupo(
            &self,
            id: Uuid,
            creador_id: Uuid,
            nombre: &str,
            descripcion: Option<&str>,
            moneda: &str,
            actividad: Option<&str>,
        ) -> Result<(), ErrorRepositorio> {
            let mut st = self.0.lock().unwrap();
            st.grupos.push(GrupoFake {
                id,
                nombre: nombre.into(),
                descripcion: descripcion.map(Into::into),
                moneda: moneda.into(),
                actividad: actividad.map(Into::into),
            });
            st.membresias.push(MembresiaFake {
                grupo_id: id,
                usuario_id: creador_id,
                es_admin: true,
                estado: "aceptada".into(),
            });
            Ok(())
        }

        async fn listar_por_usuario(
            &self,
            usuario_id: Uuid,
        ) -> Result<Vec<GrupoResumen>, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .membresias
                .iter()
                .filter(|m| {
                    m.usuario_id == usuario_id
                        && (m.estado == "aceptada" || m.estado == "pendiente")
                })
                .filter_map(|m| {
                    let g = st.grupos.iter().find(|g| g.id == m.grupo_id)?;
                    Some(GrupoResumen {
                        id: g.id,
                        nombre: g.nombre.clone(),
                        descripcion: g.descripcion.clone(),
                        moneda: g.moneda.clone(),
                        actividad: g.actividad.clone(),
                        estado_invitacion: m.estado.clone(),
                        es_admin: m.es_admin,
                    })
                })
                .collect())
        }

        async fn son_amigos(&self, u1: Uuid, u2: Uuid) -> Result<bool, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .amistades
                .iter()
                .any(|&(a, b)| (a == u1 && b == u2) || (a == u2 && b == u1)))
        }

        async fn invitar_miembro(
            &self,
            grupo_id: Uuid,
            usuario_id: Uuid,
        ) -> Result<bool, ErrorRepositorio> {
            let mut st = self.0.lock().unwrap();
            if let Some(m) = st
                .membresias
                .iter_mut()
                .find(|m| m.grupo_id == grupo_id && m.usuario_id == usuario_id)
            {
                if m.estado == "rechazada" {
                    m.estado = "pendiente".into();
                    return Ok(true);
                }
                return Ok(false);
            }
            st.membresias.push(MembresiaFake {
                grupo_id,
                usuario_id,
                es_admin: false,
                estado: "pendiente".into(),
            });
            Ok(true)
        }

        async fn responder_invitacion(
            &self,
            grupo_id: Uuid,
            usuario_id: Uuid,
            estado: &str,
        ) -> Result<bool, ErrorRepositorio> {
            let mut st = self.0.lock().unwrap();
            let Some(m) = st.membresias.iter_mut().find(|m| {
                m.grupo_id == grupo_id && m.usuario_id == usuario_id && m.estado == "pendiente"
            }) else {
                return Ok(false);
            };
            m.estado = estado.into();
            Ok(true)
        }

        async fn obtener_info(
            &self,
            grupo_id: Uuid,
        ) -> Result<Option<GrupoInfo>, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .grupos
                .iter()
                .find(|g| g.id == grupo_id)
                .map(|g| GrupoInfo {
                    nombre: g.nombre.clone(),
                    descripcion: g.descripcion.clone(),
                    moneda: g.moneda.clone(),
                    actividad: g.actividad.clone(),
                }))
        }

        async fn listar_miembros_aceptados(
            &self,
            grupo_id: Uuid,
        ) -> Result<Vec<MiembroGrupo>, ErrorRepositorio> {
            let st = self.0.lock().unwrap();
            Ok(st
                .membresias
                .iter()
                .filter(|m| m.grupo_id == grupo_id && m.estado == "aceptada")
                .map(|m| MiembroGrupo {
                    id: m.usuario_id,
                    nombre_usuario: format!("u-{}", m.usuario_id),
                    nombre_visible: "Usuario".into(),
                    es_admin: m.es_admin,
                })
                .collect())
        }

        async fn consultar_gastos_y_balances(
            &self,
            _solicitante: Uuid,
            _grupo_id: Uuid,
        ) -> Result<(Vec<GastoGuardado>, Vec<Balance>), ErrorRepositorio> {
            Ok((Vec::new(), Vec::new()))
        }
    }

    #[tokio::test]
    async fn flujo_grupos_autorizacion_y_aislamiento_con_repositorio_falso() {
        let repo = FakeGrupos::default();
        let ana = Uuid::new_v4();
        let beto = Uuid::new_v4();
        let ajeno = Uuid::new_v4();
        repo.hacer_amigos(ana, beto);

        assert_eq!(
            crear_grupo(&repo, Uuid::new_v4(), ana, " ", None, "USD", None)
                .await
                .err(),
            Some(ErrorGrupo::DatosInvalidos)
        );
        assert_eq!(
            crear_grupo(&repo, Uuid::new_v4(), ana, "Viaje", None, "usd", None)
                .await
                .err(),
            Some(ErrorGrupo::DatosInvalidos)
        );

        let grupo_id = crear_grupo(
            &repo,
            Uuid::new_v4(),
            ana,
            "Viaje",
            None,
            "USD",
            Some("Marzo"),
        )
        .await
        .unwrap();

        assert_eq!(
            invitar_miembro(&repo, ana, grupo_id, ajeno).await.err(),
            Some(ErrorGrupo::SoloAmigos)
        );
        invitar_miembro(&repo, ana, grupo_id, beto).await.unwrap();
        assert_eq!(
            invitar_miembro(&repo, ana, grupo_id, beto).await.err(),
            Some(ErrorGrupo::ConflictoInvitacion)
        );

        // Aislamiento: ni invitado pendiente ni usuario ajeno ven el grupo
        assert_eq!(
            obtener_detalle(&repo, beto, grupo_id).await.err(),
            Some(ErrorGrupo::Oculto)
        );
        assert_eq!(
            obtener_detalle(&repo, ajeno, grupo_id).await.err(),
            Some(ErrorGrupo::Oculto)
        );
        assert_eq!(
            obtener_detalle(&repo, ajeno, Uuid::new_v4()).await.err(),
            Some(ErrorGrupo::Oculto)
        );

        assert_eq!(
            responder_invitacion(&repo, beto, grupo_id, true)
                .await
                .unwrap(),
            "aceptada"
        );
        assert_eq!(
            responder_invitacion(&repo, beto, grupo_id, false)
                .await
                .err(),
            Some(ErrorGrupo::SinInvitacionPendiente)
        );
        assert_eq!(
            invitar_miembro(&repo, beto, grupo_id, ajeno).await.err(),
            Some(ErrorGrupo::SoloAdmin)
        );

        let detalle = obtener_detalle(&repo, beto, grupo_id).await.unwrap();
        assert_eq!(detalle.info.nombre, "Viaje");
        assert_eq!(detalle.miembros.len(), 2);

        let listado = listar_grupos(&repo, beto).await.unwrap();
        assert_eq!(listado.grupos.len(), 1);
        assert!(listado.invitaciones.is_empty());
    }
}
