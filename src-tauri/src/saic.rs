use crate::config::obtener_token_inegi;
use crate::db::{DestinoGeo, ItemCatalogoScian, RegistroSAIC};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudDescargaSAIC {
    pub destinos: Vec<DestinoGeo>,
    #[serde(alias = "series", alias = "nodos_seleccionados")]
    pub actividades: Vec<ItemCatalogoScian>,
    pub periodos_filtro: Vec<i32>,
}

#[derive(Debug, Clone)]
struct ParIndicadoresBise3133 {
    id_unidades: String,
    id_personal: String,
    descripcion_sector: String,
}

static CACHE_PAR_31_33: OnceLock<Mutex<Option<ParIndicadoresBise3133>>> = OnceLock::new();

const ID_PO_31_33_DEFAULT: &str = "5300000018";

pub fn es_codigo_31_33(codigo: &str) -> bool {
    let c = codigo.trim();
    c == "31-33" || c.starts_with("31") || c.starts_with("32") || c.starts_with("33")
}

pub fn deducir_jerarquia_scian(codigo: &str) -> (u8, String) {
    let limpio = codigo.trim();
    if limpio == "31-33" || limpio.len() <= 2 {
        return (2, String::new());
    }
    let len = limpio.len();
    if len == 3 {
        return (3, "31-33".to_string());
    }
    if len >= 4 && len <= 6 {
        return (len as u8, limpio[0..len - 1].to_string());
    }
    (2, String::new())
}

fn normalizar_geo_bise(cvegeo: &str) -> &str {
    let limpio = cvegeo.trim();
    if limpio == "00" || limpio.is_empty() {
        "0"
    } else {
        limpio
    }
}

fn normalizar_texto(texto: &str) -> String {
    texto
        .to_lowercase()
        .replace('á', "a")
        .replace('é', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ú', "u")
        .replace('ñ', "n")
}

fn parsear_anio_bise(obs: &Value) -> Option<i32> {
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

fn parsear_valor_bise(obs: &Value) -> (f64, bool) {
    let exc_val = obs
        .get("OBS_EXCEPTION")
        .and_then(|e| e.as_str())
        .unwrap_or("");
    if let Some(n) = obs.get("OBS_VALUE").and_then(|v| v.as_f64()) {
        return (n, false);
    }
    let raw_val = obs.get("OBS_VALUE").and_then(|v| v.as_str()).unwrap_or("");
    let limpio = raw_val.trim().replace(',', "");
    let es_conf = limpio == "*"
        || limpio.eq_ignore_ascii_case("C")
        || limpio.eq_ignore_ascii_case("N/D")
        || (!exc_val.is_empty() && limpio.is_empty());

    if es_conf {
        (0.0, true)
    } else {
        (limpio.parse::<f64>().unwrap_or(0.0), false)
    }
}

async fn consultar_descripcion_cl_indicator(
    client: &reqwest::Client,
    ind_id: &str,
    token: &str,
) -> Option<String> {
    let url_cl = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/CL_INDICATOR/{}/es/BISE/2.0/{}?type=json",
        ind_id, token
    );

    let resp = client.get(&url_cl).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }

    let txt = resp.text().await.ok()?;
    let val: Value = serde_json::from_str(&txt).ok()?;
    val.get("CODE")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|f| {
            f.get("Description")
                .or_else(|| f.get("DESCRIPTION"))
                .or_else(|| f.get("description"))
        })
        .and_then(|d| d.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn limpiar_nombre_sector(desc_oficial: &str) -> String {
    if let Some(idx) = desc_oficial.find("Sector") {
        return desc_oficial[idx..].trim().to_string();
    }
    if let Some(idx) = desc_oficial.find("31-33") {
        return desc_oficial[idx..].trim().to_string();
    }
    desc_oficial.trim().to_string()
}

/// Descubre automáticamente en BISE 2.0 el par oficial de indicadores absolutos para el sector 31-33:
/// - Unidades Económicas (buscado dinámicamente en la serie 530000xxxx)
/// - Personal Ocupado Total (5300000018)
async fn obtener_par_bise_31_33(
    client: &reqwest::Client,
    token: &str,
) -> ParIndicadoresBise3133 {
    let cache = CACHE_PAR_31_33.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = cache.lock() {
        if let Some(par) = guard.as_ref() {
            return par.clone();
        }
    }

    let mut id_personal = ID_PO_31_33_DEFAULT.to_string();
    let mut id_unidades = String::new();
    let mut descripcion_sector = "Sector 31-33. Industrias manufactureras".to_string();

    // 1. Verificar descripción oficial del indicador de Personal Ocupado (5300000018)
    if let Some(desc_po) = consultar_descripcion_cl_indicator(client, ID_PO_31_33_DEFAULT, token).await {
        descripcion_sector = limpiar_nombre_sector(&desc_po);
    }

    // 2. Buscar dinámicamente el indicador oficial de Unidades Económicas del Sector 31-33 en BISE
    for num in 1..=80 {
        let ind_id = format!("530000{:04}", num);
        if ind_id == ID_PO_31_33_DEFAULT {
            continue;
        }

        if let Some(desc_raw) = consultar_descripcion_cl_indicator(client, &ind_id, token).await {
            let norm = normalizar_texto(&desc_raw);
            let es_31_33 = norm.contains("31-33") || norm.contains("manufactureras");
            if !es_31_33 {
                continue;
            }

            let es_relativo = norm.contains("porcentaje")
                || norm.contains("participacion")
                || norm.contains("variacion")
                || norm.contains("promedio")
                || norm.contains("tasa");

            if !es_relativo && norm.contains("unidades economicas") && id_unidades.is_empty() {
                id_unidades = ind_id;
                descripcion_sector = limpiar_nombre_sector(&desc_raw);
                break;
            }

            if !es_relativo
                && norm.contains("personal ocupado")
                && !norm.contains("remunerado")
                && !norm.contains("mujeres")
                && !norm.contains("hombres")
                && id_personal.is_empty()
            {
                id_personal = ind_id;
            }
        }
    }

    let par = ParIndicadoresBise3133 {
        id_unidades,
        id_personal,
        descripcion_sector,
    };

    if !par.id_unidades.is_empty() {
        if let Ok(mut guard) = cache.lock() {
            *guard = Some(par.clone());
        }
    }

    par
}

fn extraer_observaciones_bise(
    body: &str,
    cache_bise: &mut BTreeMap<String, Vec<(i32, f64, bool)>>,
) -> usize {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return 0;
    };

    let mut series_cargadas = 0;
    if let Some(series_arr) = val.get("Series").and_then(|s| s.as_array()) {
        for serie in series_arr {
            let ind_id = serie
                .get("INDICADOR")
                .or_else(|| serie.get("INDICATOR"))
                .and_then(|i| {
                    i.as_str()
                        .map(|s| s.to_string())
                        .or_else(|| i.as_i64().map(|n| n.to_string()))
                })
                .unwrap_or_default()
                .trim()
                .to_string();

            if ind_id.is_empty() {
                continue;
            }

            if let Some(obs_arr) = serie.get("OBSERVATIONS").and_then(|o| o.as_array()) {
                let mut serie_obs = Vec::new();
                for obs in obs_arr {
                    if let Some(anio) = parsear_anio_bise(obs) {
                        let (valor_num, es_conf) = parsear_valor_bise(obs);
                        serie_obs.push((anio, valor_num, es_conf));
                    }
                }
                if !serie_obs.is_empty() {
                    cache_bise.insert(ind_id, serie_obs);
                    series_cargadas += 1;
                }
            }
        }
    }
    series_cargadas
}

/// Descarga el catálogo SAIC limitado al Sector 31-33 directamente desde BISE 2.0 (sin DENUE)
pub async fn descargar_catalogo_scian_api_por_periodo(
    db_path: &PathBuf,
    periodo: i32,
) -> Result<Vec<ItemCatalogoScian>, String> {
    let token = obtener_token_inegi(db_path)?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| format!("Error creando cliente HTTP: {}", e))?;

    let par = obtener_par_bise_31_33(&client, &token).await;

    let indicador_compuesto = if par.id_unidades.is_empty() {
        par.id_personal.clone()
    } else {
        format!("{},{}", par.id_unidades, par.id_personal)
    };

    Ok(vec![ItemCatalogoScian {
        periodo,
        codigo_scian: "31-33".to_string(),
        codigo_padre: String::new(),
        descripcion_scian: par.descripcion_sector,
        nivel: 2,
        indicador_id: indicador_compuesto,
    }])
}

/// Descarga Unidades Económicas y Personal Ocupado Total del Sector 31-33 directamente desde BISE 2.0
pub async fn descargar_lote_saic_por_destino(
    db_path: &PathBuf,
    destino: &DestinoGeo,
    actividades: &[ItemCatalogoScian],
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroSAIC>, String> {
    let token = obtener_token_inegi(db_path)?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| format!("Error inicializando cliente HTTP: {}", e))?;

    let par = obtener_par_bise_31_33(&client, &token).await;
    let geo_bise = normalizar_geo_bise(&destino.cvegeo);

    let mut ids_requeridos = Vec::new();
    if !par.id_unidades.is_empty() {
        ids_requeridos.push(par.id_unidades.clone());
    }
    if !par.id_personal.is_empty() {
        ids_requeridos.push(par.id_personal.clone());
    }

    let mut cache_bise: BTreeMap<String, Vec<(i32, f64, bool)>> = BTreeMap::new();

    // 1. Intento agrupado en una sola petición (primero serie histórica /false/, luego último corte /true/)
    if !ids_requeridos.is_empty() {
        let ids_csv = ids_requeridos.join(",");
        for solo_reciente in ["false", "true"] {
            let url_lote = format!(
                "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
                ids_csv, geo_bise, solo_reciente, token
            );

            let resp = client
                .get(&url_lote)
                .send()
                .await
                .map_err(|e| format!("Error de conexión BISE en {}: {}", geo_bise, e))?;

            if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
                return Err("Token BISE inválido o no autorizado (HTTP 401/403).".into());
            }
            if resp.status().is_server_error() {
                return Err(format!(
                    "Error del servidor INEGI (HTTP {}) en {}",
                    resp.status(),
                    geo_bise
                ));
            }

            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    extraer_observaciones_bise(&body, &mut cache_bise);
                    if ids_requeridos.iter().all(|id| cache_bise.contains_key(id)) {
                        break;
                    }
                }
            }
        }
    }

    // 2. Respaldo individual por indicador si alguno faltó (ej. HTTP 406 en lote municipal)
    for ind_id in &ids_requeridos {
        if cache_bise.contains_key(ind_id) {
            continue;
        }
        for solo_reciente in ["false", "true"] {
            let url_ind = format!(
                "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
                ind_id, geo_bise, solo_reciente, token
            );

            if let Ok(resp) = client.get(&url_ind).send().await {
                if resp.status().is_success() {
                    if let Ok(body) = resp.text().await {
                        if extraer_observaciones_bise(&body, &mut cache_bise) > 0 {
                            break;
                        }
                    }
                }
            }
        }
    }

    // 3. Construir registros combinados de Unidades Económicas + Personal Ocupado para 31-33
    let acts_objetivo: Vec<ItemCatalogoScian> = {
        let filtradas: Vec<ItemCatalogoScian> = actividades
            .iter()
            .filter(|a| es_codigo_31_33(&a.codigo_scian))
            .cloned()
            .collect();
        if filtradas.is_empty() {
            vec![ItemCatalogoScian {
                periodo: *periodos_filtro.last().unwrap_or(&2024),
                codigo_scian: "31-33".to_string(),
                codigo_padre: String::new(),
                descripcion_scian: par.descripcion_sector.clone(),
                nivel: 2,
                indicador_id: ids_requeridos.join(","),
            }]
        } else {
            filtradas
        }
    };

    let indicador_guardado = ids_requeridos.join(",");
    let mut salida = Vec::new();

    for act in &acts_objetivo {
        let desc_final = if act.descripcion_scian.trim().is_empty()
            || act.descripcion_scian.trim() == "31-33"
        {
            par.descripcion_sector.clone()
        } else {
            act.descripcion_scian.clone()
        };

        for &per in periodos_filtro {
            let (ue_val, ue_conf) = if !par.id_unidades.is_empty() {
                cache_bise
                    .get(&par.id_unidades)
                    .and_then(|serie| {
                        serie
                            .iter()
                            .find(|(a, _, _)| *a == per || *a + 1 == per)
                            .map(|&(_, v, c)| (v, c))
                    })
                    .unwrap_or((0.0, false))
            } else {
                (0.0, false)
            };

            let (po_val, po_conf) = cache_bise
                .get(&par.id_personal)
                .and_then(|serie| {
                    serie
                        .iter()
                        .find(|(a, _, _)| *a == per || *a + 1 == per)
                        .map(|&(_, v, c)| (v, c))
                })
                .unwrap_or((0.0, false));

            let unidades_economicas = if ue_conf { 0.0 } else { ue_val };
            let personal_ocupado = if po_conf { 0.0 } else { po_val };
            let valor_principal = if personal_ocupado > 0.0 {
                personal_ocupado
            } else {
                unidades_economicas
            };

            salida.push(RegistroSAIC {
                cvegeo: destino.cvegeo.clone(),
                cve_ent: destino.cve_ent.clone(),
                cve_mun: destino.cve_mun.clone(),
                nomgeo: destino.nomgeo.clone(),
                indicador_id: indicador_guardado.clone(),
                codigo_scian: act.codigo_scian.clone(),
                descripcion_scian: desc_final.clone(),
                periodo: per,
                valor: valor_principal,
                unidades_economicas,
                personal_ocupado,
                es_confidencial: ue_conf || po_conf,
            });
        }
    }

    Ok(salida)
}