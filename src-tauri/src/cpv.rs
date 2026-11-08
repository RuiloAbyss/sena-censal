use crate::config::obtener_token_inegi_interno;
use crate::db::{DestinoGeo, RegistroCPV};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicadorMetaCPV {
    pub id: String,
    pub descripcion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudDescargaCPV {
    pub destinos: Vec<DestinoGeo>,
    pub indicadores: Vec<IndicadorMetaCPV>,
    pub periodos_filtro: Vec<i32>,
}

/// Descarga las observaciones reales de la API del INEGI usando el token gestionado internamente
pub async fn descargar_cpv_real_por_destino(
    destino: &DestinoGeo,
    indicador: &IndicadorMetaCPV,
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroCPV>, String> {
    let token = obtener_token_inegi_interno();

    let url = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/false/BISE/2.0/{}?type=json",
        indicador.id, destino.cvegeo, token
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("Error de conexión en {}: {}", destino.cvegeo, e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "HTTP {} en locación {} para indicador {}",
            resp.status(),
            destino.cvegeo,
            indicador.id
        ));
    }

    let body = resp.text().await.map_err(|e| e.to_string())?;
    let parsed: Value = serde_json::from_str(&body)
        .map_err(|_| format!("Respuesta no válida del INEGI para {}", destino.cvegeo))?;

    let mut resultados = Vec::new();
    if let Some(series) = parsed.get("Series").and_then(|s| s.as_array()) {
        if let Some(primera) = series.first() {
            if let Some(observaciones) = primera.get("OBSERVATIONS").and_then(|o| o.as_array()) {
                for obs in observaciones {
                    let per_str = obs
                        .get("TIME_PERIOD")
                        .and_then(|p| p.as_str())
                        .unwrap_or("");
                    if let Ok(anio) = per_str.trim().parse::<i32>() {
                        // Excluir conteos intermedios (1995, 2005, 2015)
                        if anio % 10 != 5 && periodos_filtro.contains(&anio) {
                            let val_str = obs
                                .get("OBS_VALUE")
                                .and_then(|v| v.as_str())
                                .unwrap_or("0");
                            if let Ok(valor_num) = val_str.trim().replace(',', "").parse::<f64>() {
                                resultados.push(RegistroCPV {
                                    cvegeo: destino.cvegeo.clone(),
                                    cve_ent: destino.cve_ent.clone(),
                                    cve_mun: destino.cve_mun.clone(),
                                    nomgeo: destino.nomgeo.clone(),
                                    indicador_id: indicador.id.clone(),
                                    indicador_nombre: indicador.descripcion.clone(),
                                    periodo: anio,
                                    valor: valor_num,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(resultados)
}