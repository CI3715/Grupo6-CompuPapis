//! Pruebas de persistencia PostgreSQL para gastos compartidos e idempotencia.

mod tests {
    use crate::division::Regla;
    use crate::gastos_db::*;
    use chrono::NaiveDate;
    use sqlx::{PgPool, Row};
    use uuid::Uuid;
    use serde::Deserialize;

    // Modelo temporal para comprobar independencia del orden de llaves JSON
    #[derive(Deserialize)]
    struct ParticipanteJsonPrueba {
        usuario_id: Uuid,
        valor: Option<String>,
    }

    // Solicitud temporal para deserializar cuerpos JSON con formatos distintos
    #[derive(Deserialize)]
    struct GastoJsonPrueba {
        concepto: String,
        monto: String,
        fecha: NaiveDate,
        pagado_por: Uuid,
        regla: Regla,
        participantes: Vec<ParticipanteJsonPrueba>,
    }

    // Convierte un JSON de gasto en GastoNuevo para pruebas unitarias
    fn gasto_desde_json(grupo_id: Uuid, json_crudo: &str) -> GastoNuevo {
        let q: GastoJsonPrueba =
            serde_json::from_str(json_crudo).expect("El JSON de prueba debe ser válido");
        GastoNuevo {
            grupo_id,
            pagado_por: q.pagado_por,
            concepto: q.concepto,
            monto: q.monto,
            fecha: q.fecha,
            regla: q.regla,
            participantes: q
                .participantes
                .into_iter()
                .map(|p| ParticipanteNuevo {
                    usuario_id: p.usuario_id,
                    valor: p.valor,
                })
                .collect(),
        }
    }

    // Verifica que reintentos equivalentes con distinto formato produzcan la misma huella
    #[test]
    fn huella_ignora_formato_json_orden_y_decimales_equivalentes() {
        let grupo = Uuid::from_u128(10);
        let ana = Uuid::from_u128(1);
        let beto = Uuid::from_u128(2);

        let json_a = format!(
            r#"{{
                "concepto": "Cena",
                "monto": "60.00",
                "fecha": "2026-11-22",
                "pagado_por": "{ana}",
                "regla": "porcentajes",
                "participantes": [
                    {{"usuario_id": "{ana}", "valor": "50.00"}},
                    {{"usuario_id": "{beto}", "valor": "50.00"}}
                ]
            }}"#
        );
        let json_b = format!(
            r#"{{"participantes":[{{"valor":"50","usuario_id":"{beto}"}},{{"usuario_id":"{ana}","valor":"50.0"}}],"regla":"porcentajes","pagado_por":"{ana}","fecha":"2026-11-22","monto":"60","concepto":"  Cena  "}}"#
        );

        let huella_a = calcular_huella_gasto(&gasto_desde_json(grupo, &json_a));
        let huella_b = calcular_huella_gasto(&gasto_desde_json(grupo, &json_b));

        assert_eq!(huella_a, huella_b);
        assert!(huella_a.coincide_con(huella_b.as_str()));
    }

    // Comprueba que cualquier cambio real en el gasto produzca una huella distinta
    #[test]
    fn huella_detecta_modificaciones_reales_para_conflicto_409() {
        let grupo = Uuid::from_u128(10);
        let otro_grupo = Uuid::from_u128(11);
        let ana = Uuid::from_u128(1);
        let beto = Uuid::from_u128(2);
        let carla = Uuid::from_u128(3);
        let fecha = NaiveDate::from_ymd_opt(2026, 11, 22).expect("Fecha válida");
        let otra_fecha = NaiveDate::from_ymd_opt(2026, 11, 23).expect("Fecha válida");

        let base = GastoNuevo {
            grupo_id: grupo,
            pagado_por: ana,
            concepto: "Hotel".into(),
            monto: "100.00".into(),
            fecha,
            regla: Regla::Porcentajes,
            participantes: vec![
                ParticipanteNuevo {
                    usuario_id: ana,
                    valor: Some("50.00".into()),
                },
                ParticipanteNuevo {
                    usuario_id: beto,
                    valor: Some("50.00".into()),
                },
            ],
        };
        let huella_base = calcular_huella_gasto(&base);

        let variantes = [
            GastoNuevo {
                grupo_id: otro_grupo,
                pagado_por: ana,
                concepto: "Hotel".into(),
                monto: "100.00".into(),
                fecha,
                regla: Regla::Porcentajes,
                participantes: vec![
                    ParticipanteNuevo {
                        usuario_id: ana,
                        valor: Some("50.00".into()),
                    },
                    ParticipanteNuevo {
                        usuario_id: beto,
                        valor: Some("50.00".into()),
                    },
                ],
            },
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: beto,
                concepto: "Hotel".into(),
                monto: "100.00".into(),
                fecha,
                regla: Regla::Porcentajes,
                participantes: vec![
                    ParticipanteNuevo {
                        usuario_id: ana,
                        valor: Some("50.00".into()),
                    },
                    ParticipanteNuevo {
                        usuario_id: beto,
                        valor: Some("50.00".into()),
                    },
                ],
            },
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Cena".into(),
                monto: "100.00".into(),
                fecha,
                regla: Regla::Porcentajes,
                participantes: vec![
                    ParticipanteNuevo {
                        usuario_id: ana,
                        valor: Some("50.00".into()),
                    },
                    ParticipanteNuevo {
                        usuario_id: beto,
                        valor: Some("50.00".into()),
                    },
                ],
            },
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Hotel".into(),
                monto: "100.01".into(),
                fecha,
                regla: Regla::Porcentajes,
                participantes: vec![
                    ParticipanteNuevo {
                        usuario_id: ana,
                        valor: Some("50.00".into()),
                    },
                    ParticipanteNuevo {
                        usuario_id: beto,
                        valor: Some("50.00".into()),
                    },
                ],
            },
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Hotel".into(),
                monto: "100.00".into(),
                fecha: otra_fecha,
                regla: Regla::Porcentajes,
                participantes: vec![
                    ParticipanteNuevo {
                        usuario_id: ana,
                        valor: Some("50.00".into()),
                    },
                    ParticipanteNuevo {
                        usuario_id: beto,
                        valor: Some("50.00".into()),
                    },
                ],
            },
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Hotel".into(),
                monto: "100.00".into(),
                fecha,
                regla: Regla::MontosFijos,
                participantes: vec![
                    ParticipanteNuevo {
                        usuario_id: ana,
                        valor: Some("50.00".into()),
                    },
                    ParticipanteNuevo {
                        usuario_id: beto,
                        valor: Some("50.00".into()),
                    },
                ],
            },
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Hotel".into(),
                monto: "100.00".into(),
                fecha,
                regla: Regla::Porcentajes,
                participantes: vec![
                    ParticipanteNuevo {
                        usuario_id: ana,
                        valor: Some("60.00".into()),
                    },
                    ParticipanteNuevo {
                        usuario_id: beto,
                        valor: Some("40.00".into()),
                    },
                ],
            },
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Hotel".into(),
                monto: "100.00".into(),
                fecha,
                regla: Regla::Porcentajes,
                participantes: vec![
                    ParticipanteNuevo {
                        usuario_id: ana,
                        valor: Some("50.00".into()),
                    },
                    ParticipanteNuevo {
                        usuario_id: carla,
                        valor: Some("50.00".into()),
                    },
                ],
            },
        ];

        for variante in &variantes {
            let huella_variante = calcular_huella_gasto(variante);
            assert_ne!(huella_base, huella_variante);
            assert!(!huella_base.coincide_con(huella_variante.as_str()));
        }
    }

    #[tokio::test]
    #[ignore = "requiere PostgreSQL aislado de pruebas"]
    async fn migracion_conserva_gastos_anteriores_sin_inventar_residuos() {
        let url = std::env::var("E5_TEST_DATABASE_URL").expect("Configura E5_TEST_DATABASE_URL");
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .unwrap();
        let esquema = format!("e6_{}", Uuid::new_v4().simple());
        sqlx::query(&format!("CREATE SCHEMA {esquema}"))
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(&format!("SET search_path TO {esquema}"))
            .execute(&pool)
            .await
            .unwrap();
        for sql in [
            include_str!("../../migrations/001_usuarios.sql"),
            include_str!("../../migrations/002_grupos.sql"),
            include_str!("../../migrations/003_gastos.sql"),
            include_str!("../../migrations/010_amistades.sql"),
        ] {
            sqlx::raw_sql(sql).execute(&pool).await.unwrap();
        }
        let usuario = Uuid::new_v4();
        let grupo = Uuid::new_v4();
        let gasto = Uuid::new_v4();
        sqlx::query("INSERT INTO usuarios(id,nombre_usuario,nombre_visible,correo,password_hash) VALUES($1,'ana','Ana','ana@example.com','hash')").bind(usuario).execute(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO grupos(id,nombre,moneda,creador_id) VALUES($1,'Anterior','USD',$2)",
        )
        .bind(grupo)
        .bind(usuario)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO gastos(id,grupo_id,pagado_por,concepto,monto) VALUES($1,$2,$3,'Anterior',12.34)").bind(gasto).bind(grupo).bind(usuario).execute(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO gasto_participantes(gasto_id,usuario_id,monto_parte) VALUES($1,$2,12.34)",
        )
        .bind(gasto)
        .bind(usuario)
        .execute(&pool)
        .await
        .unwrap();
        crate::db::ejecutar_migraciones(&pool).await.unwrap();
        let row=sqlx::query("SELECT g.monto::text AS monto,g.regla_division,p.monto_parte::text AS parte,p.recibio_residuo FROM gastos g JOIN gasto_participantes p ON p.gasto_id=g.id WHERE g.id=$1").bind(gasto).fetch_one(&pool).await.unwrap();
        assert_eq!(row.get::<String, _>("monto"), "12.34");
        assert_eq!(row.get::<String, _>("parte"), "12.34");
        assert_eq!(row.get::<Option<String>, _>("regla_division"), None);
        assert_eq!(row.get::<Option<bool>, _>("recibio_residuo"), None);
        crate::db::ejecutar_migraciones(&pool).await.unwrap();
        sqlx::query("SET search_path TO public")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(&format!("DROP SCHEMA {esquema} CASCADE"))
            .execute(&pool)
            .await
            .unwrap();
    }

    #[tokio::test]
    #[ignore = "requiere PostgreSQL aislado de pruebas"]
    async fn gastos_balances_aislamiento_y_rollback() {
        let url = std::env::var("E5_TEST_DATABASE_URL").expect("Configura E5_TEST_DATABASE_URL");
        let pool = crate::db::conectar_y_migrar(&url).await.unwrap();
        let ana = Uuid::new_v4();
        let beto = Uuid::new_v4();
        let carla = Uuid::new_v4();
        let ajeno = Uuid::new_v4();
        let grupo = Uuid::new_v4();
        let sufijo = Uuid::new_v4().simple().to_string();
        for (id, nombre) in [
            (ana, "ana"),
            (beto, "beto"),
            (carla, "carla"),
            (ajeno, "otro"),
        ] {
            let usuario = format!("{nombre}_{}", &sufijo[..8]);
            sqlx::query("INSERT INTO usuarios(id,nombre_usuario,nombre_visible,correo,password_hash) VALUES($1,$2,$3,$4,'hash')").bind(id).bind(&usuario).bind(nombre).bind(format!("{usuario}@example.com")).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO grupos(id,nombre,moneda,creador_id) VALUES($1,'Viaje','USD',$2)")
            .bind(grupo)
            .bind(ana)
            .execute(&pool)
            .await
            .unwrap();
        for id in [ana, beto, carla] {
            sqlx::query("INSERT INTO grupo_miembros(grupo_id,usuario_id,estado_invitacion) VALUES($1,$2,'aceptada')").bind(grupo).bind(id).execute(&pool).await.unwrap();
        }
        let fecha = NaiveDate::from_ymd_opt(2026, 10, 23).unwrap();
        let integrantes = |valores: [Option<&str>; 3]| {
            [ana, beto, carla]
                .into_iter()
                .zip(valores)
                .map(|(usuario_id, valor)| ParticipanteNuevo {
                    usuario_id,
                    valor: valor.map(str::to_string),
                })
                .collect()
        };
        let gasto = registrar(
            &pool,
            ana,
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Cena".into(),
                monto: "100.00".into(),
                fecha,
                regla: Regla::Iguales,
                participantes: integrantes([None, None, None]),
            },
        )
        .await
        .unwrap();
        assert_eq!(
            gasto
                .partes
                .iter()
                .map(|p| p.monto.as_str())
                .collect::<Vec<_>>(),
            vec!["33.34", "33.33", "33.33"]
        );
        assert_eq!(
            gasto
                .partes
                .iter()
                .map(|p| p.recibio_residuo)
                .collect::<Vec<_>>(),
            vec![Some(true), Some(false), Some(false)]
        );
        registrar(
            &pool,
            beto,
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: beto,
                concepto: "Transporte".into(),
                monto: "60.00".into(),
                fecha,
                regla: Regla::Porcentajes,
                participantes: integrantes([Some("50"), Some("25"), Some("25")]),
            },
        )
        .await
        .unwrap();
        let (gastos, balances) = consultar(&pool, carla, grupo).await.unwrap();
        assert_eq!(gastos.len(), 2);
        assert_eq!(
            balances
                .iter()
                .map(|b| b.balance.as_str())
                .collect::<Vec<_>>(),
            vec!["36.66", "11.67", "-48.33"]
        );
        assert!(matches!(
            consultar(&pool, ajeno, grupo).await,
            Err(ErrorGasto::SinAcceso)
        ));
        assert!(matches!(
            consultar(&pool, ajeno, Uuid::new_v4()).await,
            Err(ErrorGasto::SinAcceso)
        ));
        let err = registrar(
            &pool,
            ana,
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Malo".into(),
                monto: "10.00".into(),
                fecha,
                regla: Regla::Porcentajes,
                participantes: integrantes([Some("50"), Some("25"), Some("20")]),
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err,ErrorGasto::Invalido(ref m) if m.contains("faltan 5.00")));
        let (guardados, _) = consultar(&pool, ana, grupo).await.unwrap();
        assert_eq!(guardados.len(), 2);
        let error_ajeno = registrar(
            &pool,
            ajeno,
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Ajeno".into(),
                monto: "1.00".into(),
                fecha,
                regla: Regla::Iguales,
                participantes: integrantes([None, None, None]),
            },
        )
        .await;
        assert!(matches!(error_ajeno, Err(ErrorGasto::SinAcceso)));
        sqlx::query(
            "UPDATE gasto_participantes SET monto_parte=0 WHERE gasto_id=$1 AND usuario_id=$2",
        )
        .bind(gasto.id)
        .bind(ana)
        .execute(&pool)
        .await
        .unwrap();
        assert!(matches!(
            consultar(&pool, ana, grupo).await,
            Err(ErrorGasto::Invalido(_))
        ));
        sqlx::query(
            "UPDATE gasto_participantes SET monto_parte=33.34 WHERE gasto_id=$1 AND usuario_id=$2",
        )
        .bind(gasto.id)
        .bind(ana)
        .execute(&pool)
        .await
        .unwrap();
        pool.close().await;
        let pool = PgPool::connect(&url).await.unwrap();
        let (guardados, _) = consultar(&pool, ana, grupo).await.unwrap();
        assert_eq!(guardados.len(), 2);
        let guardado = guardados.iter().find(|g| g.id == gasto.id).unwrap();
        assert_eq!(guardado.fecha, "2026-10-23");
        assert_eq!(guardado.partes[0].recibio_residuo, Some(true));
        sqlx::query("DELETE FROM eventos_usuario WHERE grupo_id=$1")
            .bind(grupo)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM grupos WHERE id=$1")
            .bind(grupo)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM usuarios WHERE id=ANY($1)")
            .bind(&[ana, beto, carla, ajeno][..])
            .execute(&pool)
            .await
            .unwrap();
    }

    // Valida idempotencia, conflicto 409, rollback y concurrencia sobre claves_gastos
    #[tokio::test]
    #[ignore = "requiere PostgreSQL aislado de pruebas"]
    async fn idempotencia_atomica_conflicto_y_concurrencia() {
        let url = std::env::var("E5_TEST_DATABASE_URL").expect("Configura E5_TEST_DATABASE_URL");
        let pool = crate::db::conectar_y_migrar(&url).await.unwrap();
        let ana = Uuid::new_v4();
        let beto = Uuid::new_v4();
        let grupo = Uuid::new_v4();
        let sufijo = Uuid::new_v4().simple().to_string();

        for (id, nombre) in [(ana, "ana"), (beto, "beto")] {
            let usuario = format!("{nombre}_{}", &sufijo[..8]);
            sqlx::query("INSERT INTO usuarios(id,nombre_usuario,nombre_visible,correo,password_hash) VALUES($1,$2,$3,$4,'hash')")
                .bind(id)
                .bind(&usuario)
                .bind(nombre)
                .bind(format!("{usuario}@example.com"))
                .execute(&pool)
                .await
                .unwrap();
        }
        sqlx::query("INSERT INTO grupos(id,nombre,moneda,creador_id) VALUES($1,'Viaje','USD',$2)")
            .bind(grupo)
            .bind(ana)
            .execute(&pool)
            .await
            .unwrap();
        for id in [ana, beto] {
            sqlx::query("INSERT INTO grupo_miembros(grupo_id,usuario_id,estado_invitacion) VALUES($1,$2,'aceptada')")
                .bind(grupo)
                .bind(id)
                .execute(&pool)
                .await
                .unwrap();
        }

        let fecha = NaiveDate::from_ymd_opt(2026, 11, 22).unwrap();
        let clave_seq = format!("clave-seq-{}", Uuid::new_v4());

        let crear_datos = |monto: &str, invertir_participantes: bool| {
            let mut participantes = vec![
                ParticipanteNuevo {
                    usuario_id: ana,
                    valor: None,
                },
                ParticipanteNuevo {
                    usuario_id: beto,
                    valor: None,
                },
            ];
            if invertir_participantes {
                participantes.reverse();
            }
            GastoNuevo {
                grupo_id: grupo,
                pagado_por: ana,
                concepto: "Hotel".into(),
                monto: monto.into(),
                fecha,
                regla: Regla::Iguales,
                participantes,
            }
        };

        // Comprueba rollback de clave cuando el gasto falla validación de negocio
        let invalido =
            registrar_con_idempotencia(&pool, ana, crear_datos("0.00", false), Some(&clave_seq))
                .await;
        assert!(matches!(invalido, Err(ErrorGasto::Invalido(_))));

        // Primer intento válido crea el gasto y registra la clave
        let primero = match registrar_con_idempotencia(
            &pool,
            ana,
            crear_datos("100.00", false),
            Some(&clave_seq),
        )
        .await
        .unwrap()
        {
            ResultadoRegistroGasto::Creado(gasto) => gasto,
            otro => panic!("Se esperaba Creado y llegó {otro:?}"),
        };

        // Reintento equivalente recupera el mismo gasto sin duplicar registros
        let repetido = match registrar_con_idempotencia(
            &pool,
            ana,
            crear_datos("100", true),
            Some(&clave_seq),
        )
        .await
        .unwrap()
        {
            ResultadoRegistroGasto::Existente(gasto) => gasto,
            otro => panic!("Se esperaba Existente y llegó {otro:?}"),
        };
        assert_eq!(repetido.id, primero.id);
        assert_eq!(repetido.monto, "100.00");
        assert_eq!(repetido.partes.len(), 2);

        // Misma clave con monto distinto dispara conflicto de idempotencia
        let conflicto =
            registrar_con_idempotencia(&pool, ana, crear_datos("120.00", false), Some(&clave_seq))
                .await
                .unwrap();
        assert!(matches!(
            conflicto,
            ResultadoRegistroGasto::ConflictoIdempotencia
        ));

        // Dos reintentos concurrentes con la misma clave crean exactamente un gasto
        let clave_conc = format!("clave-conc-{}", Uuid::new_v4());
        let (res_a, res_b) = tokio::join!(
            registrar_con_idempotencia(&pool, ana, crear_datos("60.00", false), Some(&clave_conc)),
            registrar_con_idempotencia(&pool, ana, crear_datos("60.00", true), Some(&clave_conc)),
        );
        let (id_a, creado_a) = match res_a.unwrap() {
            ResultadoRegistroGasto::Creado(g) => (g.id, true),
            ResultadoRegistroGasto::Existente(g) => (g.id, false),
            ResultadoRegistroGasto::ConflictoIdempotencia => panic!("Conflicto inesperado"),
        };
        let (id_b, creado_b) = match res_b.unwrap() {
            ResultadoRegistroGasto::Creado(g) => (g.id, true),
            ResultadoRegistroGasto::Existente(g) => (g.id, false),
            ResultadoRegistroGasto::ConflictoIdempotencia => panic!("Conflicto inesperado"),
        };
        assert_eq!(id_a, id_b);
        assert_ne!(creado_a, creado_b);

        let total_gastos: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM gastos WHERE grupo_id = $1")
                .bind(grupo)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(total_gastos, 2);

        let total_eventos: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM eventos_usuario WHERE grupo_id = $1")
                .bind(grupo)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(total_eventos, 4);

        // Limpia primero tablas con referencias a gastos y grupos
        sqlx::query("DELETE FROM claves_gastos WHERE usuario_id = $1")
            .bind(ana)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM eventos_usuario WHERE grupo_id = $1")
            .bind(grupo)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM grupos WHERE id = $1")
            .bind(grupo)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM usuarios WHERE id = ANY($1)")
            .bind(&[ana, beto][..])
            .execute(&pool)
            .await
            .unwrap();
    }
}
