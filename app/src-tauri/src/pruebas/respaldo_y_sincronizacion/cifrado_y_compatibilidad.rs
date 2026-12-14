//! Pruebas de validación de frases y compatibilidad hacia atrás con respaldos JSON.

use crate::domain::ErrorDominio;
use crate::respaldo::cifrado::{ArchivoCifrado, InfoKdf, derivar_clave_argon2};
use crate::respaldo::*;
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};

#[cfg(test)]
mod tests {
    use super::*;

    /// Comprueba que el error de dominio señale el campo esperado con un mensaje claro y sin trazas técnicas.
    fn verificar_error_legible(error: &ErrorDominio, campo_esperado: &str) {
        assert_eq!(error.campo, campo_esperado);
        assert!(!error.mensaje.trim().is_empty());

        let mensaje_bajo = error.mensaje.to_lowercase();
        let marcas_tecnicas = [
            "panic",
            "backtrace",
            "stack",
            "unwrap",
            "::",
            "errorcifrado",
            "errordominio",
        ];
        for marca in marcas_tecnicas {
            assert!(
                !mensaje_bajo.contains(marca),
                "El mensaje no debe exponer detalles técnicos ({marca}): {}",
                error.mensaje
            );
        }
    }

    #[test]
    fn validar_frase_minima_rechaza_vacia() {
        let error = validar_frase_minima("").unwrap_err();
        verificar_error_legible(&error, "frase");
    }

    #[test]
    fn validar_frase_minima_rechaza_solo_espacios_y_blancos() {
        let casos = ["            ", "                ", "\t\n   \r\n     "];
        for frase in casos {
            let error = validar_frase_minima(frase).unwrap_err();
            verificar_error_legible(&error, "frase");
        }
    }

    #[test]
    fn validar_frase_minima_rechaza_relleno_con_espacios() {
        let casos = ["   abc123   ", "  12345678901  "];
        for frase in casos {
            let error = validar_frase_minima(frase).unwrap_err();
            verificar_error_legible(&error, "frase");
        }
    }

    #[test]
    fn validar_frase_minima_rechaza_once_caracteres_ascii_y_unicode() {
        let frase_ascii = "12345678901";
        assert_eq!(frase_ascii.chars().count(), 11);
        let error_ascii = validar_frase_minima(frase_ascii).unwrap_err();
        verificar_error_legible(&error_ascii, "frase");

        let frase_unicode = "áéíóúñ😀😀😀😀😀";
        assert_eq!(frase_unicode.chars().count(), 11);
        assert!(frase_unicode.len() > LONGITUD_MINIMA_FRASE);
        let error_unicode = validar_frase_minima(frase_unicode).unwrap_err();
        verificar_error_legible(&error_unicode, "frase");
    }

    #[test]
    fn validar_frase_minima_acepta_doce_caracteres_ascii_y_unicode() {
        let frase_ascii = "abcdefghijkl";
        assert_eq!(frase_ascii.chars().count(), 12);
        assert!(validar_frase_minima(frase_ascii).is_ok());

        let frase_unicode = "áéíóúñ😀12345";
        assert_eq!(frase_unicode.chars().count(), 12);
        assert!(validar_frase_minima(frase_unicode).is_ok());
    }

    #[test]
    fn validar_frase_doble_rechaza_frase_invalida_y_confirmacion_distinta() {
        // Frases inválidas incluso cuando la confirmación es idéntica deben fallar en "frase".
        for frase_invalida in ["", "            ", "   abc123   "] {
            let error = validar_frase_doble(frase_invalida, frase_invalida).unwrap_err();
            verificar_error_legible(&error, "frase");
        }

        // Confirmación distinta falla en "confirmacion".
        let err_distinta = validar_frase_doble("mi-frase-123", "mi-frase-124").unwrap_err();
        verificar_error_legible(&err_distinta, "confirmacion");

        // Diferencia sutil de espacio extra al inicio o al final falla en "confirmacion".
        let err_espacio_final = validar_frase_doble("mi-frase-123", "mi-frase-123 ").unwrap_err();
        verificar_error_legible(&err_espacio_final, "confirmacion");

        let err_espacio_inicio = validar_frase_doble("mi-frase-123", " mi-frase-123").unwrap_err();
        verificar_error_legible(&err_espacio_inicio, "confirmacion");

        // La comparación exacta respeta los espacios externos si ambos campos son idénticos.
        assert!(validar_frase_doble("  abcdefghijkl  ", "  abcdefghijkl  ").is_ok());
        let err_sin_espacios = validar_frase_doble("  abcdefghijkl  ", "abcdefghijkl").unwrap_err();
        verificar_error_legible(&err_sin_espacios, "confirmacion");

        // Coincidencia exacta válida en ASCII y Unicode.
        assert!(validar_frase_doble("abcdefghijkl", "abcdefghijkl").is_ok());
        assert!(validar_frase_doble("áéíóúñ😀12345", "áéíóúñ😀12345").is_ok());
    }
}

#[cfg(test)]
mod compatibilidad_json_anterior {
    use super::*;

    #[test]
    fn descifra_respaldo_json_publicado_por_version_anterior() {
        let frase = "una frase de prueba segura";
        let params = ParametrosKdf::para_pruebas();
        let sal = [7u8; TAMANO_SAL];
        let nonce = [9u8; TAMANO_NONCE];
        let sal_b64 = B64.encode(sal);
        let nonce_b64 = B64.encode(nonce);
        let aad = format!(
            "{}|v{}|{}|{}|{}|{}|{}|{}|{}",
            FORMATO_CIFRADO,
            VERSION_FORMATO_ACTUAL,
            ALGORITMO_KDF,
            params.memoria_kib,
            params.iteraciones,
            params.paralelismo,
            ALGORITMO_CIFRADO,
            sal_b64,
            nonce_b64
        );
        let clave = derivar_clave_argon2(frase, &sal, params).unwrap();
        let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, clave.as_ref()).unwrap());
        let mut datos = b"libro anterior".to_vec();
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(aad.as_bytes()),
            &mut datos,
        )
        .unwrap();
        let archivo = ArchivoCifrado {
            formato: FORMATO_CIFRADO.into(),
            version: VERSION_FORMATO_ACTUAL,
            kdf: InfoKdf {
                algoritmo: ALGORITMO_KDF.into(),
                memoria_kib: params.memoria_kib,
                iteraciones: params.iteraciones,
                paralelismo: params.paralelismo,
            },
            cifrado: ALGORITMO_CIFRADO.into(),
            sal: sal_b64,
            nonce: nonce_b64,
            datos: B64.encode(datos),
        };
        let bytes = serde_json::to_vec(&archivo).unwrap();
        assert!(es_archivo_cifrado(&bytes));
        assert_eq!(descifrar(&bytes, frase).unwrap(), b"libro anterior");
        assert!(descifrar(&bytes, "frase incorrecta").is_err());
    }
}
