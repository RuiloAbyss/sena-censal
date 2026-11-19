use crate::config::obtener_token_inegi;
use crate::db::{DestinoGeo, RegistroCPV};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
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

const LISTA_IDS_RANGOS_EDAD_4: &[&str] = &[
    "1002000058", "1002000061", "1002000067", "1002000070", "1002000073",
    "1002000076", "1002000079", "1002000082", "1002000085", "1002000088",
    "1002000091", "1002000094", "1002000097", "1002000100", "1002000103",
    "1002000106", "1002000109", "1002000112", "1002000115", "1002000118",
];

static CACHE_NOMBRES_RANGOS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn normalizar_geo_bise(cvegeo: &str) -> &str {
    let limpio = cvegeo.trim();
    if limpio == "00" || limpio.is_empty() {
        "0"
    } else {
        limpio
    }
}

fn parsear_valor_obs(obs: &Value) -> Option<f64> {
    let v = obs.get("OBS_VALUE")?;
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if let Some(s) = v.as_str() {
        return s.trim().replace(',', "").parse::<f64>().ok();
    }
    None
}

fn parsear_anio_obs(obs: &Value) -> Option<i32> {
    let tp = obs.get("TIME_PERIOD")?;
    if let Some(n) = tp.as_i64() {
        return Some(n as i32);
    }
    if let Some(s) = tp.as_str() {
        let parte_anio = s.trim().split('/').next().unwrap_or("");
        return parte_anio.parse::<i32>().ok();
    }
    None
}

/// Obtiene los nombres oficiales de los 20 indicadores consultando CL_INDICATOR individualmente
/// y los guarda en caché en memoria para no repetir peticiones por cada municipio.
async fn obtener_nombres_rangos_bise(
    client: &reqwest::Client,
    token: &str,
) -> HashMap<String, String> {
    let cache = CACHE_NOMBRES_RANGOS.get_or_init(|| Mutex::new(HashMap::new()));

    if let Ok(guard) = cache.lock() {
        if guard.len() >= LISTA_IDS_RANGOS_EDAD_4.len() {
            return guard.clone();
        }
    }

    let mut mapa = HashMap::new();

    for &ind_id in LISTA_IDS_RANGOS_EDAD_4 {
        let url_cl = format!(
            "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/CL_INDICATOR/{}/es/BISE/2.0/{}?type=json",
            ind_id, token
        );

        if let Ok(resp) = client.get(&url_cl).send().await {
            if resp.status().is_success() {
                if let Ok(txt) = resp.text().await {
                    if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                        if let Some(desc) = val
                            .get("CODE")
                            .and_then(|c| c.as_array())
                            .and_then(|a| a.first())
                            .and_then(|f| {
                                f.get("Description")
                                    .or_else(|| f.get("DESCRIPTION"))
                                    .or_else(|| f.get("description"))
                            })
                            .and_then(|d| d.as_str())
                        {
                            let limpia = desc.trim().to_string();
                            if !limpia.is_empty() {
                                mapa.insert(ind_id.to_string(), limpia);
                            }
                        }
                    }
                }
            }
        }
    }

    if !mapa.is_empty() {
        if let Ok(mut guard) = cache.lock() {
            *guard = mapa.clone();
        }
    }

    mapa
}

/// Parsea el JSON de BISE 2.0 usando el nombre oficial de cada rango de edad
fn extraer_series_rangos(
    body: &str,
    destino: &DestinoGeo,
    periodos_filtro: &[i32],
    nombres_oficiales: &HashMap<String, String>,
) -> Vec<RegistroCPV> {
    let mut resultados = Vec::new();
    let Ok(parsed) = serde_json::from_str::<Value>(body) else {
        return resultados;
    };

    if let Some(series_arr) = parsed.get("Series").and_then(|s| s.as_array()) {
        for serie in series_arr {
            let ind_id = serie
                .get("INDICADOR")
                .or_else(|| serie.get("INDICATOR"))
                .and_then(|i| i.as_str())
                .unwrap_or("")
                .trim();

            if ind_id.is_empty() {
                continue;
            }

            // Usar directamente la descripción oficial del INEGI (ej. "Población total de 0 a 4 años")
            let nombre_rango = nombres_oficiales
                .get(ind_id)
                .cloned()
                .unwrap_or_else(|| format!("Rango de edad ({})", ind_id));

            if let Some(observaciones) = serie.get("OBSERVATIONS").and_then(|o| o.as_array()) {
                for obs in observaciones {
                    if let Some(anio) = parsear_anio_obs(obs) {
                        if anio % 10 != 5 && periodos_filtro.contains(&anio) {
                            if let Some(valor_num) = parsear_valor_obs(obs) {
                                resultados.push(RegistroCPV {
                                    cvegeo: destino.cvegeo.clone(),
                                    cve_ent: destino.cve_ent.clone(),
                                    cve_mun: destino.cve_mun.clone(),
                                    nomgeo: destino.nomgeo.clone(),
                                    indicador_id: format!("RANGOS_EDAD_4:{}", ind_id),
                                    indicador_nombre: nombre_rango.clone(),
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

    resultados
}

pub async fn descargar_cpv_real_por_destino(
    db_path: &PathBuf,
    destino: &DestinoGeo,
    indicador: &IndicadorMetaCPV,
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroCPV>, String> {
    let token = obtener_token_inegi(db_path)?;
    let geo_bise = normalizar_geo_bise(&destino.cvegeo);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| e.to_string())?;

    // === MODO ESPECIAL: "Población total en rango de 4 años" ===
    if indicador.id == "RANGOS_EDAD_4" {
        let nombres_oficiales = obtener_nombres_rangos_bise(&client, &token).await;
        let ids_csv = LISTA_IDS_RANGOS_EDAD_4.join(",");

        for solo_reciente in ["false", "true"] {
            let url_lote = format!(
                "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
                ids_csv, geo_bise, solo_reciente, token
            );

            let resp = client
                .get(&url_lote)
                .send()
                .await
                .map_err(|e| format!("Error de conexión en {} (rangos de edad): {}", geo_bise, e))?;

            if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
                return Err("Token BISE inválido o no autorizado (HTTP 401/403).".into());
            }
            if resp.status().is_server_error() {
                return Err(format!("Error del servidor INEGI (HTTP {}) en {}", resp.status(), geo_bise));
            }

            if resp.status().is_success() {
                let body = resp.text().await.map_err(|e| e.to_string())?;
                let extraidos = extraer_series_rangos(&body, destino, periodos_filtro, &nombres_oficiales);
                if !extraidos.is_empty() {
                    return Ok(extraidos);
                }
            }
        }

        let mut resultados_fallback = Vec::new();
        for &ind_id in LISTA_IDS_RANGOS_EDAD_4 {
            for solo_reciente in ["false", "true"] {
                let url_ind = format!(
                    "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
                    ind_id, geo_bise, solo_reciente, token
                );

                if let Ok(r_ind) = client.get(&url_ind).send().await {
                    if r_ind.status().is_success() {
                        if let Ok(body_ind) = r_ind.text().await {
                            let mut extraidos = extraer_series_rangos(
                                &body_ind,
                                destino,
                                periodos_filtro,
                                &nombres_oficiales,
                            );
                            if !extraidos.is_empty() {
                                resultados_fallback.append(&mut extraidos);
                                break;
                            }
                        }
                    }
                }
            }
        }

        return Ok(resultados_fallback);
    }

    // === MODO ESTÁNDAR: Indicador individual CPV ===
    let mut resultados = Vec::new();
    for solo_reciente in ["false", "true"] {
        let url = format!(
            "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
            indicador.id, geo_bise, solo_reciente, token
        );

        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Error de conexión en {}: {}", geo_bise, e))?;

        if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
            return Err("Token BISE inválido o no autorizado (HTTP 401/403).".into());
        }
        if resp.status().is_server_error() {
            return Err(format!("Error del servidor INEGI (HTTP {}) en {}", resp.status(), geo_bise));
        }

        if resp.status().is_success() {
            let body = resp.text().await.map_err(|e| e.to_string())?;
            if let Ok(parsed) = serde_json::from_str::<Value>(&body) {
                if let Some(series) = parsed.get("Series").and_then(|s| s.as_array()) {
                    if let Some(primera) = series.first() {
                        if let Some(observaciones) = primera.get("OBSERVATIONS").and_then(|o| o.as_array()) {
                            for obs in observaciones {
                                if let Some(anio) = parsear_anio_obs(obs) {
                                    if anio % 10 != 5 && periodos_filtro.contains(&anio) {
                                        if let Some(valor_num) = parsear_valor_obs(obs) {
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
            }
        }

        if !resultados.is_empty() {
            break;
        }
    }

    Ok(resultados)
}