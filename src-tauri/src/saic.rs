use crate::config::obtener_token_inegi;
use crate::db::{DestinoGeo, ItemCatalogoScian, RegistroSAIC};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudDescargaSAIC {
    pub destinos: Vec<DestinoGeo>,
    #[serde(alias = "series", alias = "nodos_seleccionados")]
    pub actividades: Vec<ItemCatalogoScian>,
    pub periodos_filtro: Vec<i32>,
}

/// Verifica si un código SCIAN pertenece al sector 31-33 (claves que inician con 31, 32, 33 o "31-33")
pub fn es_codigo_31_33(codigo: &str) -> bool {
    let c = codigo.trim();
    c == "31-33"
        || c.starts_with("31")
        || c.starts_with("32")
        || c.starts_with("33")
}

/// Normaliza la clave geográfica al formato esperado por BISE 2.0:
/// "00" -> "0" (Toda la República), "14" -> "14" (Estatal), "14120" -> "14120" (Municipal)
fn normalizar_geo_bise(cvegeo: &str) -> &str {
    let limpio = cvegeo.trim();
    if limpio == "00" || limpio.is_empty() {
        "0"
    } else {
        limpio
    }
}

/// Extrae valor numérico y bandera de confidencialidad de una observación BISE 2.0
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

fn extraer_scian_31_33_de_texto(texto_api: &str) -> Option<(String, String)> {
    let limpio = texto_api.trim();
    if limpio.is_empty() {
        return None;
    }

    let tokens: Vec<&str> = limpio.split_whitespace().collect();
    for (idx, raw_tok) in tokens.iter().enumerate() {
        let tok = raw_tok.trim_matches(|c: char| {
            c == '(' || c == ')' || c == ':' || c == '.' || c == ',' || c == ';'
        });

        let es_rango = tok == "31-33";
        let es_numero = tok.len() >= 2
            && tok.len() <= 6
            && tok.chars().all(|c| c.is_ascii_digit())
            && es_codigo_31_33(tok)
            && !["2004", "2009", "2014", "2019", "2024"].contains(&tok);

        if es_rango || es_numero {
            let resto_derecha = tokens[idx + 1..].join(" ");
            let desc = if !resto_derecha.is_empty() {
                resto_derecha
                    .trim_start_matches(|c: char| c == '-' || c == ':' || c == ')')
                    .trim()
                    .to_string()
            } else {
                limpio.replace(tok, "").trim().to_string()
            };

            if desc.len() >= 2 {
                return Some((tok.to_string(), desc));
            }
        }
    }
    None
}

fn insertar_ancestros_31_33(
    mapa: &mut BTreeMap<String, ItemCatalogoScian>,
    nombres_api: &mut BTreeMap<String, String>,
    periodo: i32,
    codigo: String,
    descripcion: String,
    indicador_id: String,
) {
    let cod_limpio = codigo.trim().to_string();
    if !es_codigo_31_33(&cod_limpio) {
        return;
    }

    let desc_limpia = descripcion.trim().to_string();
    if !desc_limpia.is_empty() {
        nombres_api.insert(cod_limpio.clone(), desc_limpia.clone());
    }

    let cod_normalizado = if cod_limpio == "31" || cod_limpio == "32" || cod_limpio == "33" {
        "31-33".to_string()
    } else {
        cod_limpio.clone()
    };

    if cod_normalizado == "31-33" {
        mapa.entry("31-33".to_string())
            .and_modify(|item| {
                if !desc_limpia.is_empty() {
                    item.descripcion_scian = desc_limpia.clone();
                }
                if !indicador_id.is_empty() {
                    item.indicador_id = indicador_id.clone();
                }
            })
            .or_insert_with(|| ItemCatalogoScian {
                periodo,
                codigo_scian: "31-33".to_string(),
                codigo_padre: String::new(),
                descripcion_scian: if desc_limpia.is_empty() {
                    "31-33".to_string()
                } else {
                    desc_limpia.clone()
                },
                nivel: 2,
                indicador_id: indicador_id.clone(),
            });
        return;
    }

    let nombre_raiz = nombres_api
        .get("31-33")
        .cloned()
        .unwrap_or_else(|| desc_limpia.clone());

    mapa.entry("31-33".to_string())
        .or_insert_with(|| ItemCatalogoScian {
            periodo,
            codigo_scian: "31-33".to_string(),
            codigo_padre: String::new(),
            descripcion_scian: nombre_raiz.clone(),
            nivel: 2,
            indicador_id: indicador_id.clone(),
        });

    for lon in 3..=cod_normalizado.len() {
        let sub_cod = cod_normalizado[0..lon].to_string();
        let (niv, pad) = deducir_jerarquia_scian(&sub_cod);
        let es_hoja = lon == cod_normalizado.len();

        let nombre_heredado = nombres_api
            .get(&sub_cod)
            .or_else(|| nombres_api.get(&pad))
            .cloned()
            .unwrap_or_else(|| nombre_raiz.clone());

        let nombre_nodo = if es_hoja && !desc_limpia.is_empty() {
            desc_limpia.clone()
        } else {
            nombre_heredado
        };

        let entrada = mapa
            .entry(sub_cod.clone())
            .or_insert_with(|| ItemCatalogoScian {
                periodo,
                codigo_scian: sub_cod.clone(),
                codigo_padre: pad,
                descripcion_scian: nombre_nodo.clone(),
                nivel: niv,
                indicador_id: indicador_id.clone(),
            });

        if es_hoja || nombres_api.contains_key(&sub_cod) {
            entrada.descripcion_scian = nombre_nodo;
            entrada.indicador_id = indicador_id.clone();
        }
    }
}

/// Descarga el catálogo SCIAN limitado exclusivamente al sector 31-33 y sus subniveles (31x, 32x, 33x)
pub async fn descargar_catalogo_scian_api_por_periodo(
    db_path: &PathBuf,
    periodo: i32,
) -> Result<Vec<ItemCatalogoScian>, String> {
    let token = obtener_token_inegi(db_path)?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| format!("Error creando cliente HTTP: {}", e))?;

    let mut mapa_scian: BTreeMap<String, ItemCatalogoScian> = BTreeMap::new();
    let mut nombres_api: BTreeMap<String, String> = BTreeMap::new();

    // 1. Consultar clasificadores oficiales (CL_TOPIC) filtrando únicamente 31-33 / 31x / 32x / 33x
    for banco in ["BIE-BISE", "BISE"] {
        let url_cl_topic = format!(
            "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/CL_TOPIC/null/es/{}/2.0/{}?type=json",
            banco, token
        );

        if let Ok(resp) = client.get(&url_cl_topic).send().await {
            if resp.status().is_success() {
                if let Ok(txt) = resp.text().await {
                    if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                        if let Some(codes) = val.get("CODE").and_then(|c| c.as_array()) {
                            for item in codes {
                                let desc = item
                                    .get("Description")
                                    .and_then(|d| d.as_str())
                                    .unwrap_or("");
                                if let Some((cod, nom)) = extraer_scian_31_33_de_texto(desc) {
                                    insertar_ancestros_31_33(
                                        &mut mapa_scian,
                                        &mut nombres_api,
                                        periodo,
                                        cod,
                                        nom,
                                        "5300000018".to_string(),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Consultar indicadores BISE del sector 31-33 (5300000018 y series relacionadas)
    for num in 1..=35 {
        let ind_id = format!("530000{:04}", num);
        let url_cl = format!(
            "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/CL_INDICATOR/{}/es/BISE/2.0/{}?type=json",
            ind_id, token
        );

        if let Ok(resp) = client.get(&url_cl).send().await {
            if resp.status().is_success() {
                if let Ok(txt) = resp.text().await {
                    if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                        if let Some(desc_oficial) = val
                            .get("CODE")
                            .and_then(|c| c.as_array())
                            .and_then(|a| a.first())
                            .and_then(|f| f.get("Description"))
                            .and_then(|d| d.as_str())
                        {
                            if let Some((cod, nom)) = extraer_scian_31_33_de_texto(desc_oficial) {
                                insertar_ancestros_31_33(
                                    &mut mapa_scian,
                                    &mut nombres_api,
                                    periodo,
                                    cod,
                                    nom,
                                    ind_id,
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Consultar clases desagregadas exclusivamente de los segmentos 31, 32 y 33 en DENUE
    for sec in ["31", "32", "33"] {
        let url_hijos = format!(
            "https://www.inegi.org.mx/app/api/denue/v1/consulta/BuscarAreaAct/{}/00/0/0/0/0/0/0/0/0/1/200/0/{}",
            sec, token
        );

        if let Ok(resp) = client.get(&url_hijos).send().await {
            if resp.status().is_success() {
                if let Ok(txt) = resp.text().await {
                    let parsed_val: Option<Value> =
                        serde_json::from_str(&txt).ok().map(|v: Value| {
                            if let Some(inner_str) = v.as_str() {
                                serde_json::from_str(inner_str).unwrap_or(v)
                            } else {
                                v
                            }
                        });

                    if let Some(arr) = parsed_val.and_then(|v| v.as_array().cloned()) {
                        for reg in arr {
                            let texto_clase = reg
                                .get("Clase_actividad")
                                .or_else(|| reg.get("Actividad"))
                                .and_then(|c| c.as_str())
                                .unwrap_or("");

                            if let Some((cod_hijo, desc_hijo)) =
                                extraer_scian_31_33_de_texto(texto_clase)
                            {
                                insertar_ancestros_31_33(
                                    &mut mapa_scian,
                                    &mut nombres_api,
                                    periodo,
                                    cod_hijo,
                                    desc_hijo,
                                    "5300000018".to_string(),
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // Asegurar al menos el nodo raíz 31-33
    if !mapa_scian.contains_key("31-33") {
        let desc_31_33 = nombres_api
            .get("31-33")
            .cloned()
            .unwrap_or_else(|| "31-33".to_string());
        mapa_scian.insert(
            "31-33".to_string(),
            ItemCatalogoScian {
                periodo,
                codigo_scian: "31-33".to_string(),
                codigo_padre: String::new(),
                descripcion_scian: desc_31_33,
                nivel: 2,
                indicador_id: "5300000018".to_string(),
            },
        );
    }

    Ok(mapa_scian.into_values().collect())
}

/// Descarga en LOTE exclusivamente las actividades del sector 31-33 para un destino geográfico
pub async fn descargar_lote_saic_por_destino(
    db_path: &PathBuf,
    destino: &DestinoGeo,
    actividades: &[ItemCatalogoScian],
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroSAIC>, String> {
    let token = obtener_token_inegi(db_path)?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| format!("Error inicializando cliente HTTP: {}", e))?;

    let acts_31_33: Vec<&ItemCatalogoScian> = actividades
        .iter()
        .filter(|a| es_codigo_31_33(&a.codigo_scian))
        .collect();

    if acts_31_33.is_empty() {
        return Ok(Vec::new());
    }

    let mut salida = Vec::new();
    let mut conteos_por_scian: BTreeMap<String, (f64, bool)> = BTreeMap::new();

    let area_denue = if destino.cvegeo == "00" {
        "00".to_string()
    } else {
        destino.cvegeo.clone()
    };

    // 1. Unidades Económicas en lote (DENUE Cuantificar) solo para claves 31-33
    let claves_limpias: Vec<String> = acts_31_33
        .iter()
        .map(|a| {
            a.codigo_scian
                .split('-')
                .next()
                .unwrap_or(&a.codigo_scian)
                .to_string()
        })
        .collect();

    for chunk_claves in claves_limpias.chunks(25) {
        let csv_claves = chunk_claves.join(",");
        let url_lote = format!(
            "https://www.inegi.org.mx/app/api/denue/v1/consulta/Cuantificar/{}/{}/0/{}",
            csv_claves, area_denue, token
        );

        if let Ok(resp) = client.get(&url_lote).send().await {
            if resp.status().is_success() {
                if let Ok(txt) = resp.text().await {
                    let parsed_val: Option<Value> = serde_json::from_str(&txt).ok().map(|v: Value| {
                        if let Some(inner_str) = v.as_str() {
                            serde_json::from_str(inner_str).unwrap_or(v)
                        } else {
                            v
                        }
                    });

                    if let Some(arr) = parsed_val.and_then(|v| v.as_array().cloned()) {
                        for item in arr {
                            let ae = item
                                .get("AE")
                                .or_else(|| item.get("Actividad"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim();

                            if !ae.is_empty() && es_codigo_31_33(ae) {
                                let raw_tot = item
                                    .get("Total")
                                    .and_then(|t| {
                                        t.as_str()
                                            .map(|s| s.to_string())
                                            .or_else(|| t.as_f64().map(|n| n.to_string()))
                                    })
                                    .unwrap_or_default();
                                let limpio = raw_tot.trim().replace(',', "");
                                let es_reservado = limpio == "*"
                                    || limpio.eq_ignore_ascii_case("C")
                                    || limpio.eq_ignore_ascii_case("N/D");
                                let num = limpio.parse::<f64>().unwrap_or(0.0);

                                let entry = conteos_por_scian
                                    .entry(ae.to_string())
                                    .or_insert((0.0, false));
                                entry.0 += num;
                                if es_reservado {
                                    entry.1 = true;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Consulta en BISE 2.0 agrupada por indicador único (normalizando 00 -> 0)
    let mut cache_bise: BTreeMap<String, Vec<(i32, f64, bool)>> = BTreeMap::new();
    let mut indicadores_unicos: Vec<String> = acts_31_33
        .iter()
        .map(|a| {
            if a.indicador_id.trim().is_empty() {
                "5300000018".to_string()
            } else {
                a.indicador_id.trim().to_string()
            }
        })
        .collect();
    indicadores_unicos.sort();
    indicadores_unicos.dedup();

    let geo_bise = normalizar_geo_bise(&destino.cvegeo);

    for chunk_ids in indicadores_unicos.chunks(20) {
        let ids_csv = chunk_ids.join(",");
        let mut resuelto = false;

        for solo_reciente in ["false", "true"] {
            let url_bise = format!(
                "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
                ids_csv, geo_bise, solo_reciente, token
            );

            let resp = client
                .get(&url_bise)
                .send()
                .await
                .map_err(|e| format!("Error de red en {}: {}", geo_bise, e))?;

            if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
                return Err("Token BISE inválido o no autorizado (HTTP 401/403).".into());
            }

            if resp.status().is_success() {
                if let Ok(txt) = resp.text().await {
                    if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                        if let Some(series_arr) = val.get("Series").and_then(|s| s.as_array()) {
                            for serie in series_arr {
                                let ind_id = serie
                                    .get("INDICADOR")
                                    .or_else(|| serie.get("INDICATOR"))
                                    .and_then(|i| i.as_str())
                                    .unwrap_or("")
                                    .trim()
                                    .to_string();

                                if ind_id.is_empty() {
                                    continue;
                                }

                                if let Some(obs_arr) =
                                    serie.get("OBSERVATIONS").and_then(|o| o.as_array())
                                {
                                    let mut serie_obs = Vec::new();
                                    for obs in obs_arr {
                                        let tp = obs
                                            .get("TIME_PERIOD")
                                            .and_then(|p| p.as_str())
                                            .unwrap_or("");
                                        let anio_str = tp.trim().split('/').next().unwrap_or("");
                                        if let Ok(anio) = anio_str.parse::<i32>() {
                                            let (valor_num, es_conf) = parsear_valor_bise(obs);
                                            serie_obs.push((anio, valor_num, es_conf));
                                        }
                                    }
                                    if !serie_obs.is_empty() {
                                        cache_bise.insert(ind_id, serie_obs);
                                        resuelto = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if resuelto {
                break;
            }
        }
    }

    // 3. Combinar Unidades Económicas + Personal Ocupado en paralelo para las claves 31-33
    for act in acts_31_33 {
        let clave_busq = act
            .codigo_scian
            .split('-')
            .next()
            .unwrap_or(&act.codigo_scian);
        let ind_key = if act.indicador_id.trim().is_empty() {
            "5300000018"
        } else {
            act.indicador_id.trim()
        };

        for &per in periodos_filtro {
            let (ue_val, ue_conf) = conteos_por_scian
                .get(&act.codigo_scian)
                .or_else(|| conteos_por_scian.get(clave_busq))
                .copied()
                .unwrap_or((0.0, false));

            let (po_val, po_conf) = if let Some(serie_bise) = cache_bise.get(ind_key) {
                serie_bise
                    .iter()
                    .find(|(a, _, _)| *a == per || *a + 1 == per)
                    .or_else(|| serie_bise.first())
                    .map(|&(_, v, c)| (v, c))
                    .unwrap_or((0.0, false))
            } else {
                (0.0, false)
            };

            let unidades_economicas = if ue_conf { 0.0 } else { ue_val };
            let personal_ocupado = if po_conf { 0.0 } else { po_val };
            let valor_principal = if personal_ocupado > 0.0 {
                personal_ocupado
            } else {
                unidades_economicas
            };

            let es_confidencial = ue_conf
                || po_conf
                || (unidades_economicas == 0.0
                    && personal_ocupado == 0.0
                    && act.nivel >= 6
                    && destino.cve_mun != "000");

            salida.push(RegistroSAIC {
                cvegeo: destino.cvegeo.clone(),
                cve_ent: destino.cve_ent.clone(),
                cve_mun: destino.cve_mun.clone(),
                nomgeo: destino.nomgeo.clone(),
                indicador_id: ind_key.to_string(),
                codigo_scian: act.codigo_scian.clone(),
                descripcion_scian: act.descripcion_scian.clone(),
                periodo: per,
                valor: valor_principal,
                unidades_economicas,
                personal_ocupado,
                es_confidencial,
            });
        }
    }

    Ok(salida)
}