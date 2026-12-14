use super::*;

struct FakeSincronizacion {
    eventos: Vec<(Uuid, EventoCambioDb)>,
}

impl RepositorioSincronizacion for FakeSincronizacion {
    async fn consultar_cambios_paginados(
        &self,
        usuario_id: Uuid,
        desde: i64,
    ) -> Result<PaginaCambiosDb, ()> {
        let filtrados: Vec<EventoCambioDb> = self
            .eventos
            .iter()
            .filter(|(uid, item)| *uid == usuario_id && item.evento.posicion > desde)
            .map(|(_, item)| item.clone())
            .collect();
        Ok(sincronizacion_db::armar_pagina_cambios(filtrados, desde))
    }
}

#[tokio::test]
async fn cambios_filtra_por_usuario_y_cursor_con_repositorio_falso() {
    let ana = Uuid::new_v4();
    let otro = Uuid::new_v4();
    let grupo = Uuid::new_v4();
    let evento = |usuario_id: Uuid, posicion: i64, concepto: &str| {
        (
            usuario_id,
            EventoCambioDb {
                evento: EventoUsuario {
                    id: Uuid::new_v4(),
                    posicion,
                    tipo: TIPO_EVENTO_GASTO_GRUPO.into(),
                    grupo_id: grupo,
                    gasto_id: Uuid::new_v4(),
                    concepto: concepto.into(),
                    fecha: NaiveDate::from_ymd_opt(2026, 10, 20).unwrap(),
                    moneda: "USD".into(),
                    monto_parte: "33.34".into(),
                    recibio_residuo: true,
                },
                grupo_nombre: "Viaje".into(),
            },
        )
    };
    let repo = FakeSincronizacion {
        eventos: vec![
            evento(ana, 1, "Hotel"),
            evento(otro, 2, "Ajeno"),
            evento(ana, 3, "Cena"),
        ],
    };

    let resp = obtener_cambios_con_puerto(&repo, ana, Some("1"))
        .await
        .unwrap();
    assert_eq!(resp.usuario_id, Some(ana));
    assert_eq!(resp.eventos.len(), 1);
    assert_eq!(resp.eventos[0].concepto, "Cena");
    assert_eq!(resp.nuevo_cursor, 3);
    assert!(!resp.hay_mas);

    assert!(matches!(
        obtener_cambios_con_puerto(&repo, ana, Some("-5")).await,
        Err(ErrorCambios::CursorInvalido(_))
    ));
}
