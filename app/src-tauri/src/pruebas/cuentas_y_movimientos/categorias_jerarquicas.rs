use crate::domain::*;
use crate::{GeneradorUuid, RelojSistema};
use cuentas_claras_aplicacion::categorias::*;

fn crear<R: RepositorioEventos>(
    repo: &mut R,
    nombre: &str,
    tipo: &str,
    padre: Option<&str>,
) -> CategoriaJerarquica {
    crear_categoria_jerarquica(
        repo,
        nombre,
        tipo,
        padre,
        "dispositivo",
        &RelojSistema,
        &GeneradorUuid,
    )
    .unwrap()
}

#[test]
fn jerarquia_valida_tipos_niveles_y_nombres_con_acentos() {
    let mut repo = RepositorioEnMemoria::default();
    let raiz = crear(&mut repo, "Comidas", "gasto", None);
    let hija = crear(&mut repo, "Café", "gasto", Some(&raiz.id));
    assert!(
        crear_categoria_jerarquica(
            &mut repo,
            "CAFE",
            "gasto",
            Some(&raiz.id),
            "d",
            &RelojSistema,
            &GeneradorUuid
        )
        .is_err()
    );
    assert!(
        crear_categoria_jerarquica(
            &mut repo,
            "Otro",
            "gasto",
            Some(&hija.id),
            "d",
            &RelojSistema,
            &GeneradorUuid
        )
        .is_err()
    );
    assert!(
        crear_categoria_jerarquica(
            &mut repo,
            "Otro",
            "ingreso",
            Some(&raiz.id),
            "d",
            &RelojSistema,
            &GeneradorUuid
        )
        .is_err()
    );
    let otra = crear(&mut repo, "Otros", "gasto", None);
    crear(&mut repo, "Cafe", "gasto", Some(&otra.id));
    assert_eq!(
        listar_categorias_jerarquicas(&repo)
            .unwrap()
            .iter()
            .filter(|c| c.padre_id.as_deref() == Some(&raiz.id))
            .count(),
        1
    );
}

#[test]
fn duplicados_creados_en_dispositivos_distintos_se_conservan_y_senalan() {
    let mut a = RepositorioEnMemoria::default();
    let mut b = RepositorioEnMemoria::default();
    crear(&mut a, "Vacaciones", "gasto", None);
    crear(&mut b, "VACACIÓNES", "gasto", None);
    for evento in b.obtener_eventos().unwrap() {
        a.guardar_evento(&evento).unwrap();
    }
    let duplicadas: Vec<_> = listar_categorias_jerarquicas(&a)
        .unwrap()
        .into_iter()
        .filter(|c| c.duplicada)
        .collect();
    assert_eq!(duplicadas.len(), 2);
    archivar_categoria_jerarquica(
        &mut a,
        &duplicadas[0].id,
        "d",
        &RelojSistema,
        &GeneradorUuid,
    )
    .unwrap();
    assert!(
        listar_categorias_jerarquicas(&a)
            .unwrap()
            .iter()
            .all(|c| !c.duplicada)
    );
}

#[test]
fn categoria_vacia_se_elimina_sin_borrar_sus_eventos() {
    let mut repo = RepositorioEnMemoria::default();
    let padre = crear(&mut repo, "Trabajo", "gasto", None);
    let hija = crear(&mut repo, "Materiales", "gasto", Some(&padre.id));
    let antes = repo.obtener_eventos().unwrap();
    eliminar_categoria_jerarquica(&mut repo, &padre.id, "d", &RelojSistema, &GeneradorUuid)
        .unwrap();
    let despues = repo.obtener_eventos().unwrap();
    assert!(despues.starts_with(&antes));
    let categorias = listar_categorias_jerarquicas(&repo).unwrap();
    assert!(
        !categorias
            .iter()
            .any(|c| c.id == padre.id || c.id == hija.id)
    );
}

#[test]
fn ruta_plana_anterior_no_admite_duplicados_por_acento() {
    let mut repo = RepositorioEnMemoria::default();
    ejecutar_crear_categoria(&mut repo, "Óptica", "gasto", "d").unwrap();
    assert!(ejecutar_crear_categoria(&mut repo, "OPTICA", "gasto", "d").is_err());
}

#[test]
fn categoria_no_se_guarda_si_el_libro_tiene_eventos_incompatibles() {
    let mut repo = RepositorioEnMemoria::default();
    repo.guardar_evento(&EventoLibro {
        id: "incompatible".into(),
        tipo: "TipoDesconocido".into(),
        momento_registro: chrono::Utc::now(),
        dispositivo_origen: "d".into(),
        datos_json: "{}".into(),
    })
    .unwrap();
    let antes = repo.obtener_eventos().unwrap();
    assert!(
        crear_categoria_jerarquica(
            &mut repo,
            "Nueva",
            "gasto",
            None,
            "d",
            &RelojSistema,
            &GeneradorUuid
        )
        .is_err()
    );
    assert_eq!(repo.obtener_eventos().unwrap(), antes);
}

#[test]
fn importar_movimiento_con_categoria_inexistente_o_tipo_incompatible_no_modifica_libro() {
    let mut origen = RepositorioEnMemoria::default();
    let cuenta =
        ejecutar_crear_cuenta(&mut origen, "Caja", "efectivo", "USD", "30.00", "d").unwrap();
    let fecha = chrono::Local::now().date_naive().to_string();
    ejecutar_registrar_movimiento(
        &mut origen,
        RegistrarMovimiento {
            cuenta_id: cuenta.id(),
            tipo_str: "gasto",
            monto_str: "2.00",
            fecha_str: &fecha,
            categoria_str: "Alimentación",
            nota_opt: None,
            dispositivo_id: "d",
        },
    )
    .unwrap();
    let eventos = origen.obtener_eventos().unwrap();
    let ingresos = listar_categorias_jerarquicas(&origen)
        .unwrap()
        .into_iter()
        .find(|c| c.tipo == TipoMovimiento::Ingreso)
        .unwrap();
    for categoria_id in ["id-inexistente".to_string(), ingresos.id] {
        let mut alterados = eventos.clone();
        let movimiento = alterados
            .iter_mut()
            .find(|e| e.tipo == "MovimientoRegistrado")
            .unwrap();
        let mut datos: serde_json::Value = serde_json::from_str(&movimiento.datos_json).unwrap();
        datos["categoria_id"] = categoria_id.into();
        movimiento.datos_json = datos.to_string();
        assert!(validar_proyeccion_eventos(&alterados).is_err());
        assert_eq!(origen.obtener_eventos().unwrap(), eventos);
    }
}

#[test]
fn desarchivar_categoria_restaura_activas_y_valida_padre_y_duplicados() {
    use cuentas_claras_aplicacion::categorias::desarchivar_categoria_jerarquica;

    let mut repo = RepositorioEnMemoria::default();
    let padre = crear_categoria_jerarquica(
        &mut repo,
        "Viajes",
        "gasto",
        None,
        "d",
        &RelojSistema,
        &GeneradorUuid,
    )
    .unwrap();
    let hija = crear_categoria_jerarquica(
        &mut repo,
        "Vuelos",
        "gasto",
        Some(padre.id.as_str()),
        "d",
        &RelojSistema,
        &GeneradorUuid,
    )
    .unwrap();

    let archivada = crear(
        &mut repo,
        "Archivada antes que su padre",
        "gasto",
        Some(&padre.id),
    );
    archivar_categoria_jerarquica(&mut repo, &archivada.id, "d", &RelojSistema, &GeneradorUuid)
        .unwrap();

    archivar_categoria_jerarquica(&mut repo, &padre.id, "d", &RelojSistema, &GeneradorUuid)
        .unwrap();

    // No se puede desarchivar la subcategoría mientras el padre siga archivado
    assert!(
        desarchivar_categoria_jerarquica(&mut repo, &hija.id, "d", &RelojSistema, &GeneradorUuid)
            .is_err()
    );

    // Al desarchivar el padre, vuelven a estar activos padre e hija
    desarchivar_categoria_jerarquica(&mut repo, &padre.id, "d", &RelojSistema, &GeneradorUuid)
        .unwrap();
    let activas = listar_categorias_jerarquicas(&repo).unwrap();
    assert!(activas.iter().any(|c| c.id == padre.id && !c.archivada));
    assert!(activas.iter().any(|c| c.id == hija.id && !c.archivada));
    assert!(activas.iter().any(|c| c.id == archivada.id && c.archivada));

    // Archivar y desarchivar solo una subcategoría con padre activo funciona
    archivar_categoria_jerarquica(&mut repo, &hija.id, "d", &RelojSistema, &GeneradorUuid).unwrap();
    let tras_archivar_hija = listar_categorias_jerarquicas(&repo).unwrap();
    assert!(
        tras_archivar_hija
            .iter()
            .any(|c| c.id == hija.id && c.archivada)
    );

    desarchivar_categoria_jerarquica(&mut repo, &hija.id, "d", &RelojSistema, &GeneradorUuid)
        .unwrap();
    let tras_desarchivar_hija = listar_categorias_jerarquicas(&repo).unwrap();
    assert!(
        tras_desarchivar_hija
            .iter()
            .any(|c| c.id == hija.id && !c.archivada)
    );

    // No permite desarchivar una categoría que ya está activa
    assert!(
        desarchivar_categoria_jerarquica(&mut repo, &hija.id, "d", &RelojSistema, &GeneradorUuid)
            .is_err()
    );
}
