//! Pruebas del adaptador SQLite (inmutabilidad, Entrega 7/9, categorías de grupo e historial).

use crate::domain::{EventoLibro, RepositorioEventos};
use crate::sqlite_repo::{EventoCambioRecibido, RepositorioSqlite};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, params};
use std::path::PathBuf;

mod pruebas {
    use super::*;
    use crate::domain::ejecutar_crear_cuenta;

    #[test]
    fn probar_inmutabilidad_eventos() {
        // Creamos una BD de prueba
        let ruta = std::env::temp_dir().join(format!("prueba_{}.db", uuid::Uuid::new_v4()));

        let mut repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();

        // Creamos una cuenta y guardamos su evento
        ejecutar_crear_cuenta(&mut repo, "Cartera", "efectivo", "VES", "100.00", "prueba").unwrap();

        let conn = Connection::open(&ruta).unwrap();

        // Vemos si se puede cambiar el evento
        let cambiar = conn.execute(
            "UPDATE eventos_libro SET tipo = 'Otro' WHERE tipo = 'CuentaCreada'",
            [],
        );
        assert!(cambiar.is_err());

        // Vemos si se puede borrar el evento
        let borrar = conn.execute("DELETE FROM eventos_libro WHERE tipo = 'CuentaCreada'", []);
        assert!(borrar.is_err());

        // Vemos si el evento sigue guardado
        let eventos = repo.obtener_eventos().unwrap();
        assert_eq!(eventos.len(), 1);
        assert_eq!(eventos[0].tipo, "CuentaCreada");

        // Borramos la BD de prueba
        drop(conn);
        drop(repo);
        std::fs::remove_file(ruta).unwrap();
    }

    #[test]
    fn persistencia_eventos_entrega9() {
        let ruta = std::env::temp_dir().join(format!("prueba_e9_{}.db", uuid::Uuid::new_v4()));

        let mut repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();

        let categoria = EventoLibro {
            id: "evento-1".into(),
            tipo: "CategoriaJerarquicaCreada".into(),
            momento_registro: Utc::now(),
            dispositivo_origen: "prueba".into(),
            datos_json: serde_json::json!({
                "categoria_id": "cat-1",
                "nombre": "Compras",
                "tipo": "gasto",
                "padre_id": null
            })
            .to_string(),
        };

        repo.guardar_evento_local(&categoria).unwrap();
        repo.guardar_evento(&categoria).unwrap();

        // Probamos un id de categoria repetido
        let mut repetido = categoria.clone();
        repetido.id = "evento-2".into();

        assert!(repo.guardar_evento_local(&repetido).is_err());

        // Intentamos cambiar el evento
        let mut cambiado = categoria.clone();
        cambiado.datos_json = "{}".into();

        assert!(repo.guardar_evento(&cambiado).is_err());

        assert_eq!(repo.obtener_eventos().unwrap(), vec![categoria.clone()]);

        drop(repo);

        // Vemos si se conservaron los datos
        let repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();

        assert_eq!(repo.obtener_eventos().unwrap(), vec![categoria]);

        drop(repo);
        std::fs::remove_file(ruta).unwrap();
    }
}

mod tests_entrega7 {
    use crate::sqlite_repo::RepositorioSqlite;
    use crate::sqlite_repo::entrega7_local::*;
    use std::path::PathBuf;
    use crate::domain::ejecutar_crear_cuenta;

    fn crear_repo_temporal() -> (RepositorioSqlite, PathBuf) {
        let ruta = std::env::temp_dir().join(format!("e7_prueba_{}.db", uuid::Uuid::new_v4()));
        let repo = RepositorioSqlite::inicializar(ruta.clone()).unwrap();
        (repo, ruta)
    }

    #[test]
    fn sincronizacion_idempotente_y_reinicio_cursor_no_duplica() {
        let (mut repo, ruta) = crear_repo_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo USD", "efectivo", "USD", "200.00", "t")
                .unwrap();

        repo.asignar_cuenta_grupo("grp-1", cuenta.id(), "USD", "t")
            .unwrap();

        let lote = vec![ParteGastoGrupo {
            evento_servidor_id: "ev-1".to_string(),
            cursor: 1,
            grupo_id: "grp-1".to_string(),
            grupo_nombre: "Viaje a Mérida".to_string(),
            gasto_id: "gst-1".to_string(),
            concepto: "Hotel".to_string(),
            fecha: "2026-11-22".to_string(),
            moneda: "USD".to_string(),
            monto_parte: "33.33".to_string(),
            incluye_redondeo: true,
        }];

        let r1 = repo.aplicar_lote_eventos_grupo(&lote, 1, "t").unwrap();
        assert_eq!(r1.aplicados, 1);

        let r2 = repo.aplicar_lote_eventos_grupo(&lote, 1, "t").unwrap();
        assert_eq!(r2.aplicados, 0);
        assert_eq!(r2.omitidos_duplicados, 1);

        // Reiniciar cursor a 0 y aplicar de nuevo
        repo.establecer_cursor_grupo(0).unwrap();
        let r3 = repo.aplicar_lote_eventos_grupo(&lote, 1, "t").unwrap();
        assert_eq!(r3.aplicados, 0);
        assert_eq!(r3.omitidos_duplicados, 1);

        let detalle = repo.obtener_detalle_cuenta_entrega7(cuenta.id()).unwrap();
        assert_eq!(detalle.saldo_actual, "166.67");
        assert_eq!(detalle.movimientos.len(), 1);

        drop(repo);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn partes_sin_cuenta_quedan_pendientes_y_se_aplican_al_elegir_cuenta() {
        let (mut repo, ruta) = crear_repo_temporal();
        let lote = vec![ParteGastoGrupo {
            evento_servidor_id: "ev-pend-1".to_string(),
            cursor: 5,
            grupo_id: "grp-2".to_string(),
            grupo_nombre: "Cena".to_string(),
            gasto_id: "gst-9".to_string(),
            concepto: "Pizza".to_string(),
            fecha: "2026-11-22".to_string(),
            moneda: "USD".to_string(),
            monto_parte: "15.00".to_string(),
            incluye_redondeo: false,
        }];

        let res = repo.aplicar_lote_eventos_grupo(&lote, 5, "t").unwrap();
        assert_eq!(res.pendientes_sin_cuenta, 1);
        assert_eq!(repo.listar_partes_pendientes().unwrap().len(), 1);

        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Banco USD", "banco", "USD", "100.00", "t")
                .unwrap();
        let aplicados = repo
            .asignar_cuenta_grupo("grp-2", cuenta.id(), "USD", "t")
            .unwrap();
        assert_eq!(aplicados, 1);
        assert_eq!(repo.listar_partes_pendientes().unwrap().len(), 0);

        let detalle = repo.obtener_detalle_cuenta_entrega7(cuenta.id()).unwrap();
        assert_eq!(detalle.saldo_actual, "85.00");

        drop(repo);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn cola_offline_mantiene_clave_idempotencia_y_no_bloquea_por_rechazo() {
        let (repo, ruta) = crear_repo_temporal();
        let item1 = repo
            .encolar_gasto_grupo_offline("idem-1", "grp-1", r#"{"monto":"60.00"}"#)
            .unwrap();
        let item1_dup = repo
            .encolar_gasto_grupo_offline("idem-1", "grp-1", r#"{"monto":"60.00"}"#)
            .unwrap();
        assert_eq!(item1.id, item1_dup.id);

        let _item2 = repo
            .encolar_gasto_grupo_offline("idem-2", "grp-1", r#"{"monto":"20.00"}"#)
            .unwrap();

        repo.marcar_gasto_cola_rechazado("idem-1", "Porcentajes no cuadran")
            .unwrap();
        let pendientes = repo.listar_gastos_pendientes_cola().unwrap();
        assert_eq!(pendientes.len(), 1);
        assert_eq!(pendientes[0].idempotency_key, "idem-2");

        repo.marcar_gasto_cola_enviado("idem-2").unwrap();
        assert!(repo.listar_gastos_pendientes_cola().unwrap().is_empty());

        drop(repo);
        let _ = std::fs::remove_file(ruta);
    }
}

mod pruebas_categoria_grupo {
    use super::*;
    use crate::domain::ejecutar_crear_categoria;

    fn bd_temporal() -> (RepositorioSqlite, PathBuf) {
        let ruta = std::env::temp_dir().join(format!("cat_grupo_{}.sqlite", uuid::Uuid::new_v4()));
        (RepositorioSqlite::inicializar(ruta.clone()).unwrap(), ruta)
    }

    #[test]
    fn sin_seleccion_se_usa_otros_gastos() {
        let (repo, ruta) = bd_temporal();
        let repo = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        assert_eq!(repo.obtener_categoria_grupo("grupo").unwrap(), None);
        assert_eq!(
            repo.categoria_efectiva_grupo("grupo").unwrap(),
            "Otros gastos"
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn elegir_guarda_el_nombre_oficial_y_cambiar_reemplaza() {
        let (repo, ruta) = bd_temporal();
        let repo = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        repo.elegir_categoria_grupo("grupo", "  transporte ")
            .unwrap();
        assert_eq!(
            repo.categoria_efectiva_grupo("grupo").unwrap(),
            "Transporte"
        );
        repo.elegir_categoria_grupo("grupo", "Salud").unwrap();
        assert_eq!(
            repo.obtener_categoria_grupo("grupo").unwrap().as_deref(),
            Some("Salud")
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn rechaza_categorias_inexistentes_de_ingreso_o_vacias() {
        let (repo, ruta) = bd_temporal();
        let repo = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        assert!(repo.elegir_categoria_grupo("grupo", "No existe").is_err());
        assert!(repo.elegir_categoria_grupo("grupo", "Salario").is_err()); // ingreso
        assert!(repo.elegir_categoria_grupo("grupo", "   ").is_err());
        assert!(repo.elegir_categoria_grupo("  ", "Salud").is_err());
        assert_eq!(
            repo.categoria_efectiva_grupo("grupo").unwrap(),
            "Otros gastos"
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn acepta_categorias_personalizadas_de_gasto() {
        let (mut repo, ruta) = bd_temporal();
        ejecutar_crear_categoria(&mut repo, "Mascotas", "gasto", "test").unwrap();
        let repo = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        repo.elegir_categoria_grupo("grupo", "mascotas").unwrap();
        assert_eq!(repo.categoria_efectiva_grupo("grupo").unwrap(), "Mascotas");
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn usuarios_distintos_no_comparten_la_categoria_del_grupo() {
        let (repo, ruta) = bd_temporal();
        let ana = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        let beto = repo
            .para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap();
        ana.elegir_categoria_grupo("grupo", "Transporte").unwrap();
        assert_eq!(ana.categoria_efectiva_grupo("grupo").unwrap(), "Transporte");
        assert_eq!(beto.obtener_categoria_grupo("grupo").unwrap(), None);
        assert_eq!(
            beto.categoria_efectiva_grupo("grupo").unwrap(),
            "Otros gastos"
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn la_eleccion_sin_usuario_se_conserva_y_se_vincula_sin_perderse() {
        let (repo, ruta) = bd_temporal();
        repo.elegir_categoria_grupo("grupo", "Salud").unwrap();
        let usuario = uuid::Uuid::new_v4().to_string();
        let err = repo.para_usuario(&usuario).err().unwrap();
        assert!(err.contains("sin usuario identificado"));
        repo.vincular_datos_anteriores(&usuario).unwrap();
        assert_eq!(repo.obtener_categoria_grupo("grupo").unwrap(), None);
        let propio = repo.para_usuario(&usuario).unwrap();
        assert_eq!(
            propio.obtener_categoria_grupo("grupo").unwrap().as_deref(),
            Some("Salud")
        );
        let _ = std::fs::remove_file(ruta);
    }
}

#[cfg(test)]
mod pruebas_categoria_partes {
    use super::*;
    use crate::domain::{
        DatosGastoDeGrupoAplicado, ejecutar_crear_cuenta, ejecutar_obtener_detalle_cuenta,
    };

    fn bd_temporal() -> (RepositorioSqlite, PathBuf) {
        let ruta = std::env::temp_dir().join(format!("cat_partes_{}.sqlite", uuid::Uuid::new_v4()));
        (RepositorioSqlite::inicializar(ruta.clone()).unwrap(), ruta)
    }

    fn usuario(repo: &RepositorioSqlite) -> RepositorioSqlite {
        repo.para_usuario(&uuid::Uuid::new_v4().to_string())
            .unwrap()
    }

    fn parte(id: &str, grupo: &str, cursor: i64) -> EventoCambioRecibido {
        EventoCambioRecibido {
            id: id.into(),
            cursor,
            tipo: "gasto_grupo".into(),
            grupo_id: grupo.into(),
            grupo_nombre: "Viaje".into(),
            gasto_id: format!("gasto-{id}"),
            concepto: "Hotel".into(),
            fecha: "2026-11-20".into(),
            moneda: "USD".into(),
            monto_parte: "10.00".into(),
            incluye_centimos_redondeo: false,
        }
    }

    /// (id del gasto del servidor, categoría guardada) en el orden en que se aplicaron.
    fn categorias_aplicadas(repo: &RepositorioSqlite) -> Vec<(String, Option<String>)> {
        repo.obtener_eventos()
            .unwrap()
            .into_iter()
            .filter(|e| e.tipo == "GastoDeGrupoAplicado")
            .map(|e| {
                let d: DatosGastoDeGrupoAplicado = serde_json::from_str(&e.datos_json).unwrap();
                (d.evento_servidor_id, d.categoria)
            })
            .collect()
    }

    fn par(id: &str, categoria: &str) -> (String, Option<String>) {
        (id.to_string(), Some(categoria.to_string()))
    }

    #[test]
    fn sin_seleccion_la_parte_lleva_otros_gastos() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        u.elegir_cuenta_grupo("g", cuenta.id()).unwrap();
        assert_eq!(
            u.aplicar_lote_cambios(1, vec![parte("p1", "g", 1)])
                .unwrap(),
            1
        );
        assert_eq!(categorias_aplicadas(&u), vec![par("p1", "Otros gastos")]);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn cambiar_la_categoria_solo_afecta_a_las_partes_futuras() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        u.elegir_cuenta_grupo("g", cuenta.id()).unwrap();

        u.elegir_categoria_grupo("g", "Transporte").unwrap();
        u.aplicar_lote_cambios(1, vec![parte("p1", "g", 1)])
            .unwrap();

        u.elegir_categoria_grupo("g", "Salud").unwrap();
        u.aplicar_lote_cambios(2, vec![parte("p2", "g", 2)])
            .unwrap();

        assert_eq!(
            categorias_aplicadas(&u),
            vec![par("p1", "Transporte"), par("p2", "Salud")]
        );

        // Descargar de nuevo todo desde el cursor 0 no reclasifica ni duplica nada.
        let aplicados = u
            .aplicar_lote_cambios(2, vec![parte("p1", "g", 1), parte("p2", "g", 2)])
            .unwrap();
        assert_eq!(aplicados, 0);
        assert_eq!(
            categorias_aplicadas(&u),
            vec![par("p1", "Transporte"), par("p2", "Salud")]
        );
        let detalle = ejecutar_obtener_detalle_cuenta(&u, cuenta.id()).unwrap();
        assert_eq!(detalle.saldo_actual, "80.00");
        assert_eq!(detalle.movimientos.len(), 2);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn las_partes_pendientes_toman_la_categoria_vigente_al_elegir_cuenta() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        assert_eq!(
            u.aplicar_lote_cambios(1, vec![parte("p1", "g", 1)])
                .unwrap(),
            0
        );
        assert!(categorias_aplicadas(&u).is_empty());

        u.elegir_categoria_grupo("g", "Salud").unwrap();
        assert_eq!(u.elegir_cuenta_grupo("g", cuenta.id()).unwrap(), 1);
        assert_eq!(categorias_aplicadas(&u), vec![par("p1", "Salud")]);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn una_categoria_que_ya_no_esta_disponible_cae_en_otros_gastos() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        u.elegir_cuenta_grupo("g", cuenta.id()).unwrap();
        // Simula una categoría elegida que ya no existe o está archivada.
        u.abrir()
            .unwrap()
            .execute(
                &u.sql(
                    "INSERT INTO categorias_grupos (grupo_id, categoria) VALUES ('g', 'Archivada')",
                ),
                [],
            )
            .unwrap();
        u.aplicar_lote_cambios(1, vec![parte("p1", "g", 1)])
            .unwrap();
        assert_eq!(categorias_aplicadas(&u), vec![par("p1", "Otros gastos")]);
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn cada_grupo_del_lote_usa_su_propia_categoria() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut u = usuario(&repo);
        u.elegir_cuenta_grupo("g1", cuenta.id()).unwrap();
        u.elegir_cuenta_grupo("g2", cuenta.id()).unwrap();
        u.elegir_categoria_grupo("g1", "Transporte").unwrap();
        u.aplicar_lote_cambios(2, vec![parte("p1", "g1", 1), parte("p2", "g2", 2)])
            .unwrap();
        assert_eq!(
            categorias_aplicadas(&u),
            vec![par("p1", "Transporte"), par("p2", "Otros gastos")]
        );
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn la_categoria_de_un_usuario_no_afecta_a_otro_en_el_mismo_dispositivo() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "100.00", "test")
                .unwrap();
        let mut ana = usuario(&repo);
        let mut beto = usuario(&repo);
        ana.elegir_cuenta_grupo("g", cuenta.id()).unwrap();
        beto.elegir_cuenta_grupo("g", cuenta.id()).unwrap();
        ana.elegir_categoria_grupo("g", "Transporte").unwrap();

        ana.aplicar_lote_cambios(1, vec![parte("pa", "g", 1)])
            .unwrap();
        beto.aplicar_lote_cambios(1, vec![parte("pb", "g", 1)])
            .unwrap();

        assert_eq!(
            categorias_aplicadas(&ana),
            vec![par("pa", "Transporte"), par("pb", "Otros gastos")]
        );
        let _ = std::fs::remove_file(ruta);
    }
}

#[cfg(test)]
mod pruebas_historial_sugerencias {
    use super::*;
    use crate::domain::{
        HistorialSugerencias, RegistrarMovimiento, ejecutar_crear_cuenta,
        ejecutar_registrar_movimiento, historial_desde_eventos,
    };

    fn bd_temporal() -> (RepositorioSqlite, PathBuf) {
        let ruta = std::env::temp_dir().join(format!("historial_{}.sqlite", uuid::Uuid::new_v4()));
        (RepositorioSqlite::inicializar(ruta.clone()).unwrap(), ruta)
    }

    fn registrar(
        repo: &mut RepositorioSqlite,
        cuenta: &str,
        tipo: &str,
        categoria: &str,
        nota: Option<&str>,
    ) {
        ejecutar_registrar_movimiento(
            repo,
            RegistrarMovimiento {
                cuenta_id: cuenta,
                tipo_str: tipo,
                monto_str: "1.00",
                fecha_str: "2025-06-01",
                categoria_str: categoria,
                nota_opt: nota.map(str::to_string),
                dispositivo_id: "pc",
            },
        )
        .unwrap();
    }

    #[test]
    fn historial_vacio_en_un_libro_nuevo() {
        let (repo, ruta) = bd_temporal();
        assert!(repo.historial_para_sugerencias().unwrap().is_empty());
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn devuelve_gastos_manuales_en_orden_y_coincide_con_el_dominio() {
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "1000.00", "pc")
                .unwrap();
        let id = cuenta.id().to_string();
        registrar(&mut repo, &id, "gasto", "Alimentación", Some("Mercado"));
        registrar(&mut repo, &id, "ingreso", "Salario", Some("Quincena"));
        registrar(&mut repo, &id, "gasto", "Transporte", None);
        registrar(&mut repo, &id, "gasto", "Transporte", Some("Taxi"));
        registrar(
            &mut repo,
            &id,
            "gasto",
            "Alimentación",
            Some("Mercado del sábado"),
        );

        // Parte de grupo: no entra al historial.
        repo.elegir_cuenta_grupo("g", &id).unwrap();
        repo.aplicar_lote_cambios(
            1,
            vec![EventoCambioRecibido {
                id: "p1".into(),
                cursor: 1,
                tipo: "gasto_grupo".into(),
                grupo_id: "g".into(),
                grupo_nombre: "Viaje".into(),
                gasto_id: "gasto-1".into(),
                concepto: "Hotel".into(),
                fecha: "2026-11-20".into(),
                moneda: "USD".into(),
                monto_parte: "10.00".into(),
                incluye_centimos_redondeo: false,
            }],
        )
        .unwrap();

        let h = repo.historial_para_sugerencias().unwrap();
        let textos: Vec<&str> = h.iter().map(|e| e.texto.as_str()).collect();
        assert_eq!(textos, ["Mercado", "Taxi", "Mercado del sábado"]);
        assert_eq!(h[1].categoria, "Transporte");
        assert_eq!(h, historial_desde_eventos(&repo.obtener_eventos().unwrap()));
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn conserva_entradas_de_categorias_que_ya_no_estan_en_el_catalogo() {
        // Simula una categoría archivada: el historial la devuelve y el motor la filtra.
        let (mut repo, ruta) = bd_temporal();
        let cuenta =
            ejecutar_crear_cuenta(&mut repo, "Efectivo", "efectivo", "USD", "1000.00", "pc")
                .unwrap();
        let datos = serde_json::json!({
            "movimiento_id": "m-vieja", "cuenta_id": cuenta.id(), "tipo": "gasto",
            "monto": {"cantidad": "1.00", "moneda": "USD"}, "fecha": "2025-06-01",
            "categoria": "Categoría vieja", "nota": "Gimnasio"
        });
        repo.guardar_evento(&EventoLibro {
            id: "ev-vieja".into(),
            tipo: "MovimientoRegistrado".into(),
            momento_registro: Utc::now(),
            dispositivo_origen: "pc".into(),
            datos_json: datos.to_string(),
        })
        .unwrap();
        let h = repo.historial_para_sugerencias().unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].categoria, "Categoría vieja");
        let _ = std::fs::remove_file(ruta);
    }

    /// Ejecutar con:
    /// cargo test --release --manifest-path app/src-tauri/Cargo.toml rendimiento_historial -- --ignored --nocapture
    #[test]
    #[ignore]
    fn rendimiento_historial_con_50000_movimientos() {
        const TEXTOS: [&str; 8] = [
            "Mercado del sábado",
            "Gasolina",
            "Pizza con amigos",
            "Delivery de sushi",
            "Taxi al aeropuerto",
            "Farmacia",
            "Suscripción de música",
            "Café con leche",
        ];
        const CATEGORIAS: [&str; 4] = ["Alimentación", "Transporte", "Salud", "Entretenimiento"];
        let (repo, ruta) = bd_temporal();
        let base = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let mut conn = Connection::open(&ruta).unwrap();
        let tx = conn.transaction().unwrap();
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO eventos_libro (id, tipo, momento_registro, dispositivo_origen, datos_json)
                     VALUES (?1, 'MovimientoRegistrado', ?2, 'perf', ?3)",
                )
                .unwrap();
            for i in 0..50_000usize {
                let momento = (base + chrono::Duration::seconds(i as i64)).to_rfc3339();
                let datos = serde_json::json!({
                    "movimiento_id": format!("m{i}"), "cuenta_id": "c", "tipo": "gasto",
                    "fecha": "2026-01-01", "categoria": CATEGORIAS[i % 4],
                    "nota": format!("{} {}", TEXTOS[i % 8], i % 97)
                });
                stmt.execute(params![format!("ev{i:05}"), momento, datos.to_string()])
                    .unwrap();
            }
        }
        tx.commit().unwrap();

        let inicio = std::time::Instant::now();
        let h = repo.historial_para_sugerencias().unwrap();
        let duracion = inicio.elapsed();

        assert_eq!(h.len(), 50_000);
        println!("Consulta del historial con 50.000 movimientos: {duracion:?}");
        drop(conn);
        let _ = std::fs::remove_file(ruta);
    }
}
