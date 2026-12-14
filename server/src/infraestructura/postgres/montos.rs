pub(crate) fn formato_monto(texto: &str) -> String {
    let partes: Vec<&str> = texto.splitn(2, '.').collect();
    let mut dec = String::new();

    if partes.len() == 2 {
        dec = partes[1].to_string();
    }

    // Quitamos los ceros que sobran
    while dec.ends_with('0') {
        dec.pop();
    }

    // Antes trabajabamos con 2 decimales
    while dec.len() < 2 {
        dec.push('0');
    }

    format!("{}.{}", partes[0], dec)
}

pub(crate) fn normalizar_monto(texto: &str) -> String {
    let monto = texto.trim();
    let partes: Vec<&str> = monto.split('.').collect();

    if partes.len() > 2 || partes[0].is_empty() {
        return monto.to_string();
    }

    for c in partes[0].chars() {
        if !c.is_ascii_digit() {
            return monto.to_string();
        }
    }

    let mut dec = "";

    if partes.len() == 2 {
        dec = partes[1];

        // Ahora podemos tener hasta 8 decimales
        if dec.len() > 8 || dec.is_empty() {
            return monto.to_string();
        }

        for c in dec.chars() {
            if !c.is_ascii_digit() {
                return monto.to_string();
            }
        }
    }

    let mut entero = partes[0].trim_start_matches('0');

    if entero.is_empty() {
        entero = "0";
    }

    let resp = format!("{}.{}", entero, dec);

    formato_monto(&resp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conserva_los_montos_anteriores() {
        assert_eq!(normalizar_monto("100"), "100.00");
        assert_eq!(normalizar_monto("100.00"), "100.00");
        assert_eq!(normalizar_monto("00100.0"), "100.00");
    }

    #[test]
    fn conserva_los_decimales_del_monto() {
        assert_eq!(normalizar_monto("0.12345678"), "0.12345678");
        assert_eq!(normalizar_monto("0.12345000"), "0.12345");
        assert_eq!(formato_monto("-0.12345678"), "-0.12345678");
    }

    #[test]
    fn no_redondea_montos_invalidos() {
        assert_eq!(normalizar_monto("0.123456789"), "0.123456789");
        assert_eq!(normalizar_monto("10."), "10.");
        assert_eq!(normalizar_monto("texto"), "texto");
    }
}
