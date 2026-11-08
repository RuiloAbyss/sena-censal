/// Gestiona internamente el Token de la API de Indicadores del INEGI
/// sin exponerlo al usuario final en la interfaz gráfica.
pub fn obtener_token_inegi_interno() -> String {
    // 1. Si existe variable de entorno INEGI_TOKEN en el sistema, la usa prioritariamente
    if let Ok(env_token) = std::env::var("INEGI_TOKEN") {
        let limpio = env_token.trim().to_string();
        if !limpio.is_empty() {
            return limpio;
        }
    }

    // 2. Token interno embebido en el binario del sistema
    // (Puedes sustituir este UUID por tu token personal registrado en inegi.org.mx)
    "b8f5a3e2-7c94-4d1a-9e6b-1f2c3d4e5f6a".to_string()
}