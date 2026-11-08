use std::path::PathBuf;

/// Obtiene el Token de la API del INEGI almacenado en la tabla `sys_config` de SQLite.
/// No contiene ningún token hardcodeado.
pub fn obtener_token_inegi(db_path: &PathBuf) -> Result<String, String> {
    // 1. Leer desde la tabla sys_config en SQLite
    if let Some(token_guardado) = crate::db::leer_config_db(db_path, "inegi_token") {
        let limpio = token_guardado.trim().to_string();
        if !limpio.is_empty() {
            return Ok(limpio);
        }
    }

    // 2. Respaldo opcional por variable de entorno del sistema
    if let Ok(env_token) = std::env::var("INEGI_TOKEN") {
        let limpio = env_token.trim().to_string();
        if !limpio.is_empty() {
            let _ = crate::db::guardar_config_db(db_path, "inegi_token", &limpio);
            return Ok(limpio);
        }
    }

    Err("No se ha configurado el Token del INEGI. Ve a la pestaña '4. Configuración' en la barra lateral para ingresarlo y guardarlo.".into())
}