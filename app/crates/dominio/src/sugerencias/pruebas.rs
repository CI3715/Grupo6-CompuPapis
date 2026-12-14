use super::*;

fn momento(texto: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(texto)
        .unwrap()
        .with_timezone(&Utc)
}

fn ev(id: &str, fecha_reg: &str, dispositivo: &str, datos: serde_json::Value) -> EventoLibro {
    EventoLibro {
        id: id.into(),
        tipo: "MovimientoRegistrado".into(),
        momento_registro: momento(fecha_reg),
        dispositivo_origen: dispositivo.into(),
        datos_json: datos.to_string(),
    }
}

fn gasto(nota: Option<&str>, categoria: &str) -> serde_json::Value {
    serde_json::json!({
        "movimiento_id": "m", "tipo": "gasto", "fecha": "2026-01-01",
        "categoria": categoria, "nota": nota
    })
}

fn cat(id: &str, nombre: &str, padre_id: Option<&str>, archivada: bool) -> CategoriaJerarquica {
    CategoriaJerarquica {
        id: id.into(),
        nombre: nombre.into(),
        tipo: TipoMovimiento::Gasto,
        padre_id: padre_id.map(str::to_string),
        archivada,
        eliminada: false,
        duplicada: false,
    }
}

fn catalogo_ejemplo() -> Vec<CategoriaJerarquica> {
    vec![
        cat("c-alim", "Alimentación", None, false),
        cat("c-merc", "Mercado", Some("c-alim"), false),
        cat("c-rest", "Restaurantes", Some("c-alim"), false),
        cat("c-deliv", "Delivery", Some("c-alim"), false),
        cat("c-trans", "Transporte", None, false),
        cat("c-gas", "Gasolina", Some("c-trans"), false),
        cat("c-salud", "Salud", None, false),
        cat("c-otros", "Otros gastos", None, false),
    ]
}

fn entrada(
    id: &str,
    fecha_reg: &str,
    texto: &str,
    categoria: &str,
    categoria_id: Option<&str>,
) -> EntradaHistorial {
    EntradaHistorial {
        evento_id: id.into(),
        movimiento_id: format!("mov-{id}"),
        texto: texto.into(),
        categoria: categoria.into(),
        categoria_id: categoria_id.map(str::to_string),
        fecha: Some("2026-11-10".into()),
        momento_registro: momento(fecha_reg),
        dispositivo_origen: "pc".into(),
    }
}

#[test]
fn normaliza_minusculas_acentos_signos_y_espacios() {
    assert_eq!(
        normalizar_texto_compra("  Mercado del Sábado! "),
        "mercado del sabado"
    );
    assert_eq!(
        normalizar_texto_compra("¿Café---con   leche?"),
        "cafe con leche"
    );
    assert_eq!(normalizar_texto_compra("   !!!  "), "");
}

#[test]
fn tabla_completa_de_ejemplos_de_la_especificacion() {
    let catalogo = catalogo_ejemplo();
    let historial = vec![
        entrada(
            "e1",
            "2026-11-01T10:00:00Z",
            "Mercado del sábado",
            "Mercado",
            Some("c-merc"),
        ),
        entrada(
            "e2",
            "2026-11-02T10:00:00Z",
            "Gasolina bomba Las Mercedes",
            "Gasolina",
            Some("c-gas"),
        ),
        entrada(
            "e3",
            "2026-11-03T10:00:00Z",
            "Pizza con amigos",
            "Restaurantes",
            Some("c-rest"),
        ),
    ];

    let s1 = sugerir_categoria("MERCADO DEL SÁBADO", &historial, &catalogo).unwrap();
    assert_eq!(s1.ruta, "Alimentación › Mercado");
    assert_eq!(s1.origen, OrigenSugerencia::HistorialExacto);

    let s2 = sugerir_categoria("mercado", &historial, &catalogo).unwrap();
    assert_eq!(s2.ruta, "Alimentación › Mercado");
    assert_eq!(s2.origen, OrigenSugerencia::HistorialPalabras);

    let s3 = sugerir_categoria("gasolina", &historial, &catalogo).unwrap();
    assert_eq!(s3.ruta, "Transporte › Gasolina");
    assert_eq!(s3.origen, OrigenSugerencia::HistorialPalabras);

    let s4 = sugerir_categoria("farmacia", &historial, &catalogo).unwrap();
    assert_eq!(s4.ruta, "Salud");
    assert_eq!(s4.origen, OrigenSugerencia::DiccionarioFabrica);

    assert!(sugerir_categoria("regalo para ana", &historial, &catalogo).is_none());
}

#[test]
fn correccion_del_usuario_gana_sobre_diccionario_y_empate_favorece_reciente() {
    let catalogo = catalogo_ejemplo();
    let inicial = sugerir_categoria("farmacia", &[], &catalogo).unwrap();
    assert_eq!(inicial.ruta, "Salud");

    let historial = vec![entrada(
        "e1",
        "2026-11-01T10:00:00Z",
        "Farmacia del barrio",
        "Mercado",
        Some("c-merc"),
    )];
    let corregida = sugerir_categoria("farmacia", &historial, &catalogo).unwrap();
    assert_eq!(corregida.ruta, "Alimentación › Mercado");
    assert_eq!(corregida.origen, OrigenSugerencia::HistorialPalabras);

    let empate = vec![
        entrada(
            "e1",
            "2026-11-01T10:00:00Z",
            "Café",
            "Restaurantes",
            Some("c-rest"),
        ),
        entrada(
            "e2",
            "2026-11-02T10:00:00Z",
            "Café",
            "Mercado",
            Some("c-merc"),
        ),
    ];
    let ganadora = sugerir_categoria("cafe", &empate, &catalogo).unwrap();
    assert_eq!(ganadora.categoria_id, "c-merc");
}

#[test]
fn nunca_sugiere_categorias_archivadas_ni_subcategorias_de_padre_archivado() {
    let mut catalogo = catalogo_ejemplo();
    catalogo[3].archivada = true;
    let historial = vec![entrada(
        "e1",
        "2026-11-01T10:00:00Z",
        "Sushi express",
        "Delivery",
        Some("c-deliv"),
    )];
    let sug = sugerir_categoria("Sushi express", &historial, &catalogo).unwrap();
    assert_eq!(sug.categoria_id, "c-rest");

    catalogo[6].archivada = true;
    assert!(sugerir_categoria("farmacia", &[], &catalogo).is_none());
}

#[test]
fn solo_entran_gastos_manuales_con_nota_y_categoria_al_historial() {
    let t = "2026-01-01T00:00:00Z";
    let mut otro_tipo = ev("e7", t, "pc", gasto(Some("Pan"), "Alimentación"));
    otro_tipo.tipo = "CuentaCreada".into();
    let eventos = vec![
        ev("e1", t, "pc", gasto(Some("Pan"), "Alimentación")),
        ev(
            "e2",
            t,
            "pc",
            serde_json::json!({
                "movimiento_id": "m", "tipo": "ingreso", "fecha": "2026-01-01",
                "categoria": "Salario", "nota": "Quincena"
            }),
        ),
        ev("e3", t, "pc", gasto(None, "Alimentación")),
        ev("e4", t, "pc", gasto(Some("   "), "Alimentación")),
        ev(
            "e5",
            t,
            "pc",
            gasto(Some("[gasto-grupo] Viaje Hotel"), "Otros gastos"),
        ),
        ev("e6", t, "pc", gasto(Some("Pan"), "")),
        otro_tipo,
    ];
    let h = historial_desde_eventos(&eventos);
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].evento_id, "e1");
    assert_eq!(h[0].texto, "Pan");
}

#[test]
fn sugiere_categorias_y_subcategorias_personalizadas_por_nombre() {
    let mut catalogo = catalogo_ejemplo();
    catalogo.push(cat("c-masc", "Mascotas", None, false));
    catalogo.push(cat("c-cafe", "Café", Some("c-alim"), false));

    let s1 = sugerir_categoria("Mascotas", &[], &catalogo).unwrap();
    assert_eq!(s1.categoria_id, "c-masc");
    assert_eq!(s1.origen, OrigenSugerencia::CatalogoUsuario);

    let s2 = sugerir_categoria("Comida para mascotas", &[], &catalogo).unwrap();
    assert_eq!(s2.categoria_id, "c-masc");
    assert_eq!(s2.origen, OrigenSugerencia::CatalogoUsuario);

    let s3 = sugerir_categoria("Alimento de mascota", &[], &catalogo).unwrap();
    assert_eq!(s3.categoria_id, "c-masc");
    assert_eq!(s3.origen, OrigenSugerencia::CatalogoUsuario);

    let s4 = sugerir_categoria("Café con leche", &[], &catalogo).unwrap();
    assert_eq!(s4.categoria_id, "c-cafe");
    assert_eq!(s4.ruta, "Alimentación › Café");
    assert_eq!(s4.origen, OrigenSugerencia::CatalogoUsuario);

    let historial = vec![entrada(
        "e1",
        "2026-11-10T10:00:00Z",
        "Comida para mascotas",
        "Mercado",
        Some("c-merc"),
    )];
    let s5 = sugerir_categoria("Comida para mascotas", &historial, &catalogo).unwrap();
    assert_eq!(s5.categoria_id, "c-merc");
    assert_eq!(s5.origen, OrigenSugerencia::HistorialExacto);
}

#[test]
fn nunca_sugiere_otros_gastos_ni_categorias_personalizadas_archivadas_o_de_ingreso() {
    let mut catalogo = catalogo_ejemplo();
    catalogo.push(cat("c-gym", "Gimnasio", None, true));
    catalogo.push(CategoriaJerarquica {
        id: "c-bono".into(),
        nombre: "Bono".into(),
        tipo: TipoMovimiento::Ingreso,
        padre_id: None,
        archivada: false,
        eliminada: false,
        duplicada: false,
    });

    assert!(sugerir_categoria("otros gastos", &[], &catalogo).is_none());
    assert!(sugerir_categoria("mensualidad gimnasio", &[], &catalogo).is_none());
    assert!(sugerir_categoria("bono mensual", &[], &catalogo).is_none());
}
