use std::path::PathBuf;

pub fn obtener_token_inegi(db_path: &PathBuf) -> Result<String, String> {
    if let Some(token_guardado) = crate::db::leer_config_db(db_path, "inegi_token") {
        let limpio = token_guardado.trim().to_string();
        if !limpio.is_empty() {
            return Ok(limpio);
        }
    }

    if let Ok(token_env) = std::env::var("INEGI_TOKEN") {
        let limpio = token_env.trim().to_string();
        if !limpio.is_empty() {
            return Ok(limpio);
        }
    }

    Err("No se encontró un Token del INEGI configurado. Agrégalo en la pestaña '3. Configuración'.".into())
}