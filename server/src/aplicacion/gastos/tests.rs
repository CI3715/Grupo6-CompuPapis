use super::*;
use std::collections::HashMap;
use std::sync::Mutex;

#[derive(Default)]
struct EstadoFake {
    miembros: Vec<(Uuid, Uuid)>,
    claves: HashMap<String, (String, GastoGuardado)>,
}

#[derive(Default)]
struct FakeGastos(Mutex<EstadoFake>);

impl RepositorioGastos for FakeGastos {
    async fn es_miembro_aceptado(&self, grupo_id: Uuid, usuario_id: Uuid) -> Result<bool, ()> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .miembros
            .contains(&(grupo_id, usuario_id)))
    }

    async fn registrar_con_idempotencia(
        &self,
        _solicitante_id: Uuid,
        datos: GastoNuevo,
        clave_idempotencia: Option<&str>,
    ) -> Result<ResultadoRegistroGasto, ErrorGasto> {
        let mut st = self.0.lock().unwrap();
        let huella = format!("{}|{}", datos.concepto, datos.monto);
        if let Some(clave) = clave_idempotencia
            && let Some((anterior, guardado)) = st.claves.get(clave)
        {
            if anterior == &huella {
                return Ok(ResultadoRegistroGasto::Existente(GastoGuardado {
                    id: guardado.id,
                    pagado_por: guardado.pagado_por,
                    concepto: guardado.concepto.clone(),
                    monto: guardado.monto.clone(),
                    fecha: guardado.fecha.clone(),
                    regla: guardado.regla.clone(),
                    partes: Vec::new(),
                }));
            }
            return Ok(ResultadoRegistroGasto::ConflictoIdempotencia);
        }
        let creado = GastoGuardado {
            id: Uuid::new_v4(),
            pagado_por: datos.pagado_por,
            concepto: datos.concepto,
            monto: datos.monto,
            fecha: datos.fecha.to_string(),
            regla: Some("iguales".into()),
            partes: Vec::new(),
        };
        if let Some(clave) = clave_idempotencia {
            st.claves.insert(
                clave.into(),
                (
                    huella,
                    GastoGuardado {
                        id: creado.id,
                        pagado_por: creado.pagado_por,
                        concepto: creado.concepto.clone(),
                        monto: creado.monto.clone(),
                        fecha: creado.fecha.clone(),
                        regla: creado.regla.clone(),
                        partes: Vec::new(),
                    },
                ),
            );
        }
        Ok(ResultadoRegistroGasto::Creado(creado))
    }
}

#[tokio::test]
async fn gastos_idempotencia_y_acceso_con_repositorio_falso() {
    let repo = FakeGastos::default();
    let grupo = Uuid::new_v4();
    let ana = Uuid::new_v4();
    let ajeno = Uuid::new_v4();
    repo.0.lock().unwrap().miembros.push((grupo, ana));

    let nuevo = |concepto: &str| GastoNuevo {
        grupo_id: grupo,
        pagado_por: ana,
        concepto: concepto.into(),
        monto: "50.00".into(),
        fecha: NaiveDate::from_ymd_opt(2026, 10, 20).unwrap(),
        regla: Regla::Iguales,
        participantes: vec![ParticipanteNuevo {
            usuario_id: ana,
            valor: None,
        }],
    };

    let pre_ajeno = PrecondicionesGasto {
        usuario_id: ajeno,
        clave_idempotencia: None,
    };
    assert!(matches!(
        registrar_gasto_con_puerto(&repo, &pre_ajeno, nuevo("Cena")).await,
        Err(ErrorGasto::SinAcceso)
    ));

    let pre = PrecondicionesGasto {
        usuario_id: ana,
        clave_idempotencia: Some(ClaveIdempotencia::nueva("clave-1").unwrap()),
    };
    assert!(matches!(
        registrar_gasto_con_puerto(&repo, &pre, nuevo("Cena")).await,
        Ok(ResultadoRegistroGasto::Creado(_))
    ));
    assert!(matches!(
        registrar_gasto_con_puerto(&repo, &pre, nuevo("Cena")).await,
        Ok(ResultadoRegistroGasto::Existente(_))
    ));
    assert!(matches!(
        registrar_gasto_con_puerto(&repo, &pre, nuevo("Almuerzo")).await,
        Ok(ResultadoRegistroGasto::ConflictoIdempotencia)
    ));
}
