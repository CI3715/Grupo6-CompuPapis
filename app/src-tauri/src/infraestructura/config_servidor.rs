// config_servidor.rs: resuelve la URL base del servidor HTTP y define tiempos de espera de red

use std::time::Duration;

// Dirección local usada por defecto durante desarrollo y pruebas sin configuración externa
pub const URL_SERVIDOR_LOCAL_DEFECTO: &str = "http://127.0.0.1:8000";

// Tiempo máximo de espera al abrir la conexión HTTP con el servidor
pub const TIMEOUT_CONEXION_HTTP: Duration = Duration::from_secs(15);

// Tiempo máximo total permitido para completar una petición HTTP al servidor
pub const TIMEOUT_PETICION_HTTP: Duration = Duration::from_secs(45);

// Limpia y valida una URL candidata exigiendo esquema http o https sin barra final
fn normalizar_url_candidata(candidato: Option<&str>) -> Option<String> {
    let limpia = candidato?.trim().trim_end_matches('/');
    let resto = limpia
        .strip_prefix("https://")
        .or_else(|| limpia.strip_prefix("http://"))?;

    if resto.is_empty() {
        return None;
    }

    Some(limpia.to_string())
}

// Resuelve la URL base priorizando ejecución, compilación y finalmente el servidor local
pub fn resolver_url_servidor(
    entorno_ejecucion: Option<&str>,
    entorno_compilacion: Option<&str>,
) -> String {
    if let Some(url) = normalizar_url_candidata(entorno_ejecucion) {
        return url;
    }

    if let Some(url) = normalizar_url_candidata(entorno_compilacion) {
        return url;
    }

    URL_SERVIDOR_LOCAL_DEFECTO.to_string()
}

// Obtiene la URL del servidor combinando la variable en ejecución y la embebida al compilar
pub fn url_servidor_actual() -> String {
    let entorno_ejecucion = std::env::var("CUENTAS_CLARAS_API_URL").ok();
    let entorno_compilacion = option_env!("CUENTAS_CLARAS_API_URL");
    resolver_url_servidor(entorno_ejecucion.as_deref(), entorno_compilacion)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Verifica que la variable en ejecución tenga prioridad sobre la de compilación
    #[test]
    fn prioriza_variable_en_ejecucion_sobre_compilacion() {
        let url = resolver_url_servidor(
            Some("https://runtime.ejemplo.com"),
            Some("https://compile.ejemplo.com"),
        );
        assert_eq!(url, "https://runtime.ejemplo.com");
    }

    // Comprueba que se use la URL embebida al compilar cuando falta la de ejecución
    #[test]
    fn usa_variable_de_compilacion_si_falta_ejecucion() {
        let url = resolver_url_servidor(None, Some("https://api.cuentasclaras.example"));
        assert_eq!(url, "https://api.cuentasclaras.example");
    }

    // Comprueba que se use el servidor local por defecto cuando faltan ambas variables
    #[test]
    fn usa_fallback_local_si_ambas_faltan() {
        let url = resolver_url_servidor(None, None);
        assert_eq!(url, "http://127.0.0.1:8000");
    }

    // Verifica que se eliminen espacios externos y barras finales de la URL
    #[test]
    fn limpia_espacios_y_barras_finales() {
        let url = resolver_url_servidor(Some("  https://api.cuentasclaras.example///  "), None);
        assert_eq!(url, "https://api.cuentasclaras.example");
    }

    // Comprueba que valores vacíos o sin esquema válido se ignoren sin pánico
    #[test]
    fn ignora_valores_vacios_o_sin_esquema_valido() {
        assert_eq!(
            resolver_url_servidor(Some("   "), Some("https://api.cuentasclaras.example/")),
            "https://api.cuentasclaras.example"
        );
        assert_eq!(
            resolver_url_servidor(
                Some("api.cuentasclaras.example"),
                Some("ftp://servidor.local")
            ),
            "http://127.0.0.1:8000"
        );
        assert_eq!(
            resolver_url_servidor(Some("http://"), Some("https:///")),
            "http://127.0.0.1:8000"
        );
    }
}
