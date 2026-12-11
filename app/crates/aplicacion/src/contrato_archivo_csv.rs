use super::ArchivoResumenGrupo;

pub fn comprobar_archivo(
    archivo: &impl ArchivoResumenGrupo,
    leer: impl FnOnce() -> String,
) {
    let texto = "\u{feff}\"concepto\";\"monto\"\r\n\"Comida\";\"10.00\"\r\n";

    // Guardamos el archivo por primera vez
    archivo.guardar(texto).unwrap();

    // Intentamos guardarlo otra vez para ver que no se reemplace
    assert!(archivo.guardar("otro contenido").is_err());

    // Comprobamos que se mantuvo lo que guardamos al principio
    assert_eq!(leer(), texto);
}