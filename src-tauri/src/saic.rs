use crate::config::obtener_token_inegi_interno;
use crate::db::{DestinoGeo, RegistroSAIC};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicadorScianMeta {
    pub indicador_id: String,
    pub codigo_scian: String,
    pub descripcion_scian: String,
    pub banco: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudDescargaSAIC {
    pub destinos: Vec<DestinoGeo>,
    pub series: Vec<IndicadorScianMeta>,
    pub periodos_filtro: Vec<i32>,
}

/// Descarga las series económicas usando el token gestionado internamente
pub async fn descargar_saic_real_por_destino(
    destino: &DestinoGeo,
    meta: &IndicadorScianMeta,
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroSAIC>, String> {
    let token = obtener_token_inegi_interno();

    let url = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/false/{}/2.0/{}?type=json",
        meta.indicador_id, destino.cvegeo, meta.banco, token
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
            "HTTP {} en locación {} para SCIAN {}",
            resp.status(),
            destino.cvegeo,
            meta.codigo_scian
        ));
    }

    let body = resp.text().await.map_err(|e| e.to_string())?;
    let parsed: Value = serde_json::from_str(&body)
        .map_err(|_| format!("Respuesta JSON no válida en {}", destino.cvegeo))?;

    let mut salida = Vec::new();
    if let Some(series) = parsed.get("Series").and_then(|s| s.as_array()) {
        if let Some(primera) = series.first() {
            if let Some(observaciones) = primera.get("OBSERVATIONS").and_then(|o| o.as_array()) {
                for obs in observaciones {
                    let per_str = obs
                        .get("TIME_PERIOD")
                        .and_then(|p| p.as_str())
                        .unwrap_or("");
                    let anio_str = per_str.trim().split('/').next().unwrap_or("");
                    if let Ok(anio) = anio_str.parse::<i32>() {
                        if periodos_filtro.contains(&anio) {
                            let raw_val = obs
                                .get("OBS_VALUE")
                                .and_then(|v| v.as_str())
                                .unwrap_or("");
                            let limpio = raw_val.trim().replace(',', "");
                            let es_conf = limpio.is_empty()
                                || limpio == "*"
                                || limpio.eq_ignore_ascii_case("C")
                                || limpio.eq_ignore_ascii_case("N/D");

                            let valor_num = if es_conf {
                                0.0
                            } else {
                                limpio.parse::<f64>().unwrap_or(0.0)
                            };

                            salida.push(RegistroSAIC {
                                cvegeo: destino.cvegeo.clone(),
                                cve_ent: destino.cve_ent.clone(),
                                cve_mun: destino.cve_mun.clone(),
                                nomgeo: destino.nomgeo.clone(),
                                indicador_id: meta.indicador_id.clone(),
                                codigo_scian: meta.codigo_scian.clone(),
                                descripcion_scian: meta.descripcion_scian.clone(),
                                periodo: anio,
                                valor: valor_num,
                                es_confidencial: es_conf,
                            });
                        }
                    }
                }
            }
        }
    }

    Ok(salida)
}