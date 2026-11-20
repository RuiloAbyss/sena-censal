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

/// Extrae el valor numérico y la bandera de confidencialidad de una observación de BISE 2.0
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
    if limpio.contains('-') || limpio.len() <= 2 {
        return (2, String::new());
    }
    let len = limpio.len();
    if len == 3 {
        let pref2 = &limpio[0..2];
        let padre = match pref2 {
            "31" | "32" | "33" => "31-33".to_string(),
            "48" | "49" => "48-49".to_string(),
            _ => pref2.to_string(),
        };
        return (3, padre);
    }
    if len >= 4 && len <= 6 {
        return (len as u8, limpio[0..len - 1].to_string());
    }
    (2, String::new())
}

fn extraer_scian_de_texto_inegi(texto_api: &str) -> Option<(String, String)> {
    let limpio = texto_api.trim();
    if limpio.is_empty() {
        return None;
    }

    let tokens: Vec<&str> = limpio.split_whitespace().collect();
    for (idx, raw_tok) in tokens.iter().enumerate() {
        let tok = raw_tok.trim_matches(|c: char| {
            c == '(' || c == ')' || c == ':' || c == '.' || c == ',' || c == ';'
        });

        let es_rango_scian = tok == "31-33" || tok == "48-49";
        let es_numero_scian = tok.len() >= 2
            && tok.len() <= 6
            && tok.chars().all(|c| c.is_ascii_digit())
            && ![
                "1998", "1999", "2003", "2004", "2008", "2009", "2013", "2014", "2018", "2019",
                "2023", "2024",
            ]
            .contains(&tok);

        if es_rango_scian || es_numero_scian {
            if tok.starts_with('0') {
                continue;
            }
            let resto_derecha = tokens[idx + 1..].join(" ");
            let desc = if !resto_derecha.is_empty() {
                resto_derecha
                    .trim_start_matches(|c: char| c == '-' || c == ':' || c == ')')
                    .trim()
                    .to_string()
            } else {
                limpio.replace(tok, "").trim().to_string()
            };

            if desc.len() >= 3 {
                return Some((tok.to_string(), desc));
            }
        }
    }
    None
}

/// Inserta un código SCIAN y sus ancestros usando exclusivamente los nombres provenientes de la API del INEGI.
fn insertar_con_ancestros(
    mapa: &mut BTreeMap<String, ItemCatalogoScian>,
    nombres_oficiales_api: &mut BTreeMap<String, String>,
    periodo: i32,
    codigo: String,
    descripcion: String,
    indicador_id: String,
) {
    let desc_limpia = descripcion.trim().to_string();
    if !desc_limpia.is_empty() {
        nombres_oficiales_api.insert(codigo.clone(), desc_limpia.clone());
    }

    if codigo == "31-33" || codigo == "48-49" || codigo.len() == 2 || codigo.starts_with("CE-") {
        let (niv, pad) = deducir_jerarquia_scian(&codigo);
        mapa.insert(
            codigo.clone(),
            ItemCatalogoScian {
                periodo,
                codigo_scian: codigo,
                codigo_padre: pad,
                descripcion_scian: desc_limpia,
                nivel: niv,
                indicador_id,
            },
        );
        return;
    }

    let pref2 = &codigo[0..2];
    let raiz_2d = match pref2 {
        "31" | "32" | "33" => "31-33".to_string(),
        "48" | "49" => "48-49".to_string(),
        _ => pref2.to_string(),
    };

    let nombre_sector_api = nombres_oficiales_api
        .get(&raiz_2d)
        .or_else(|| nombres_oficiales_api.get(pref2))
        .cloned()
        .unwrap_or_else(|| desc_limpia.clone());

    mapa.entry(raiz_2d.clone())
        .or_insert_with(|| ItemCatalogoScian {
            periodo,
            codigo_scian: raiz_2d.clone(),
            codigo_padre: String::new(),
            descripcion_scian: nombre_sector_api.clone(),
            nivel: 2,
            indicador_id: indicador_id.clone(),
        });

    for lon in 3..=codigo.len() {
        let sub_cod = codigo[0..lon].to_string();
        let (niv, pad) = deducir_jerarquia_scian(&sub_cod);
        let es_hoja = lon == codigo.len();

        let nombre_heredado_padre = nombres_oficiales_api
            .get(&sub_cod)
            .or_else(|| nombres_oficiales_api.get(&pad))
            .cloned()
            .unwrap_or_else(|| nombre_sector_api.clone());

        let nombre_nodo = if es_hoja {
            desc_limpia.clone()
        } else {
            nombre_heredado_padre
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

        if es_hoja || nombres_oficiales_api.contains_key(&sub_cod) {
            entrada.descripcion_scian = nombre_nodo;
            entrada.indicador_id = indicador_id.clone();
        }
    }
}

/// Descarga el catálogo completo de actividades económicas SCIAN (2 a 6 dígitos) y sus nombres oficiales
/// directamente desde los clasificadores y endpoints de la API del INEGI (sin nombres hardcodeados).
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

    let mut mapa_scian: BTreeMap<String, ItemCatalogoScian> = BTreeMap::new();
    let mut nombres_oficiales_api: BTreeMap<String, String> = BTreeMap::new();

    // 1. Consultar clasificadores jerárquicos oficiales del INEGI (CL_TOPIC en BIE-BISE y BISE)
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

                                if let Some((cod, nom)) = extraer_scian_de_texto_inegi(desc) {
                                    insertar_con_ancestros(
                                        &mut mapa_scian,
                                        &mut nombres_oficiales_api,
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

    // 2. Consultar indicadores de Censos Económicos en BISE (familia 530000xxxx)
    for num in 1..=60 {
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
                            let desc_limpia = desc_oficial.trim().to_string();
                            if !desc_limpia.is_empty() {
                                if let Some((cod, nom)) = extraer_scian_de_texto_inegi(&desc_limpia)
                                {
                                    insertar_con_ancestros(
                                        &mut mapa_scian,
                                        &mut nombres_oficiales_api,
                                        periodo,
                                        cod,
                                        nom,
                                        ind_id.clone(),
                                    );
                                } else {
                                    let codigo_ce = format!("CE-{:02}", num);
                                    mapa_scian.insert(
                                        codigo_ce.clone(),
                                        ItemCatalogoScian {
                                            periodo,
                                            codigo_scian: codigo_ce,
                                            codigo_padre: String::new(),
                                            descripcion_scian: desc_limpia,
                                            nivel: 2,
                                            indicador_id: ind_id,
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 2b. Consultar indicadores complementarios de Personal Ocupado Total (ej. 6207128161) en BISE
    let ids_extra_bise = ["6207128161"];
    for ind_id in ids_extra_bise {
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
                            let desc_limpia = desc_oficial.trim().to_string();
                            if !desc_limpia.is_empty() {
                                let codigo_ce = format!("CE-{}", &ind_id[ind_id.len() - 4..]);
                                mapa_scian.insert(
                                    codigo_ce.clone(),
                                    ItemCatalogoScian {
                                        periodo,
                                        codigo_scian: codigo_ce,
                                        codigo_padre: String::new(),
                                        descripcion_scian: desc_limpia,
                                        nivel: 2,
                                        indicador_id: ind_id.to_string(),
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Barrido de clases desagregadas (3 a 6 dígitos) por sector usando comodín jerárquico
    let sectores_barrido = [
        "11", "21", "22", "23", "31", "32", "33", "43", "46", "48", "49", "51", "52", "53", "54",
        "55", "56", "61", "62", "71", "72", "81",
    ];

    for sector in sectores_barrido {
        let url_hijos = format!(
            "https://www.inegi.org.mx/app/api/denue/v1/consulta/BuscarAreaAct/{}/00/0/0/0/0/0/0/0/0/1/200/0/{}",
            sector, token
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
                                extraer_scian_de_texto_inegi(texto_clase)
                            {
                                insertar_con_ancestros(
                                    &mut mapa_scian,
                                    &mut nombres_oficiales_api,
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

    // 4. Segunda pasada de propagación de nombres oficiales de ancestros desde la API
    let claves_existentes: Vec<String> = mapa_scian.keys().cloned().collect();
    for clave in claves_existentes {
        if let Some(item) = mapa_scian.get_mut(&clave) {
            if !nombres_oficiales_api.contains_key(&clave) && !item.codigo_padre.is_empty() {
                if let Some(nombre_padre) = nombres_oficiales_api.get(&item.codigo_padre) {
                    item.descripcion_scian = nombre_padre.clone();
                }
            }
        }
    }

    if mapa_scian.is_empty() {
        return Err(format!(
            "No se pudieron obtener las actividades económicas para el periodo {}. Verifica el Token en 'Configuración'.",
            periodo
        ));
    }

    Ok(mapa_scian.into_values().collect())
}

/// Descarga en LOTE todas las actividades SCIAN seleccionadas para un destino geográfico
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

    let mut salida = Vec::new();
    let mut conteos_por_scian: BTreeMap<String, (f64, bool)> = BTreeMap::new();

    let area_denue = if destino.cvegeo == "00" {
        "00".to_string()
    } else {
        destino.cvegeo.clone()
    };

    // =========================================================================
    // PASO 1: CONSULTA MASIVA EN LOTE (TODAS LAS CLAVES JUNTAS SEPARADAS POR COMA)
    // =========================================================================
    let claves_limpias: Vec<String> = actividades
        .iter()
        .filter(|a| !a.codigo_scian.starts_with("CE-"))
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
                    if !txt.contains("No autorizado") && !txt.contains("token") {
                        let parsed_val: Option<Value> =
                            serde_json::from_str(&txt).ok().map(|v: Value| {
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

                                if !ae.is_empty() {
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
    }

    // =========================================================================
    // PASO 2: COMODÍN JERÁRQUICO (TIPO 3116/*) EN BuscarAreaAct POR PREFIJO PADRE
    // =========================================================================
    if conteos_por_scian.is_empty() {
        let mut prefijos_padres: Vec<String> = actividades
            .iter()
            .filter(|a| !a.codigo_scian.starts_with("CE-"))
            .map(|a| {
                let c = a.codigo_scian.split('-').next().unwrap_or(&a.codigo_scian);
                if c.len() >= 4 {
                    c[0..4].to_string()
                } else if c.len() == 3 {
                    c[0..3].to_string()
                } else {
                    c[0..2.min(c.len())].to_string()
                }
            })
            .collect();
        prefijos_padres.sort();
        prefijos_padres.dedup();

        let cve_ent = if destino.cve_ent == "00" {
            "00"
        } else {
            &destino.cve_ent
        };
        let cve_mun = if destino.cve_mun == "000" {
            "0"
        } else {
            &destino.cve_mun
        };

        for pref in prefijos_padres {
            let sec = &pref[0..2];
            let subsec = if pref.len() >= 3 { &pref[0..3] } else { "0" };
            let rama = if pref.len() >= 4 { &pref[0..4] } else { "0" };

            let url_wildcard = format!(
                "https://www.inegi.org.mx/app/api/denue/v1/consulta/BuscarAreaAct/{}/{}/0/0/0/{}/{}/{}/0/0/1/500/0/{}",
                cve_ent, cve_mun, sec, subsec, rama, token
            );

            if let Ok(resp) = client.get(&url_wildcard).send().await {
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

                                if let Some((cod_6d, _)) = extraer_scian_de_texto_inegi(texto_clase)
                                {
                                    for lon in 2..=cod_6d.len() {
                                        let sub = cod_6d[0..lon].to_string();
                                        let e = conteos_por_scian.entry(sub).or_insert((0.0, false));
                                        e.0 += 1.0;
                                    }
                                    if cod_6d.starts_with("31")
                                        || cod_6d.starts_with("32")
                                        || cod_6d.starts_with("33")
                                    {
                                        let e = conteos_por_scian
                                            .entry("31-33".to_string())
                                            .or_insert((0.0, false));
                                        e.0 += 1.0;
                                    }
                                    if cod_6d.starts_with("48") || cod_6d.starts_with("49") {
                                        let e = conteos_por_scian
                                            .entry("48-49".to_string())
                                            .or_insert((0.0, false));
                                        e.0 += 1.0;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // =========================================================================
    // PASO 3: CONSULTA AGRUPADA EN BANCO DE INDICADORES (BISE 2.0)
    // =========================================================================
    let mut cache_bise: BTreeMap<String, Vec<(i32, f64, bool)>> = BTreeMap::new();
    let mut indicadores_unicos: Vec<String> =
        actividades.iter().map(|a| a.indicador_id.clone()).collect();
    indicadores_unicos.sort();
    indicadores_unicos.dedup();

    let geo_bise = normalizar_geo_bise(&destino.cvegeo);

    for chunk_ids in indicadores_unicos.chunks(20) {
        let ids_csv = chunk_ids.join(",");
        let mut chunk_resuelto = false;

        // Intentar primero en bloque con /false/ (histórico) y si falla o viene vacío, con /true/ (último corte)
        for solo_reciente in ["false", "true"] {
            let url_bise = format!(
                "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
                ids_csv, geo_bise, solo_reciente, token
            );

            let resp = client
                .get(&url_bise)
                .send()
                .await
                .map_err(|e| format!("Error grave de red en {}: {}", geo_bise, e))?;

            if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
                return Err("Error grave HTTP 401/403: Token BISE inválido.".into());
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
                                        chunk_resuelto = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if chunk_resuelto {
                break;
            }
        }
    }

    // =========================================================================
    // PASO 4: CONSTRUIR LOS REGISTROS FINALES PARA CADA ACTIVIDAD DEL LOTE
    // =========================================================================
    for act in actividades {
        let clave_busq = act
            .codigo_scian
            .split('-')
            .next()
            .unwrap_or(&act.codigo_scian);

        for &per in periodos_filtro {
            if let Some(&(val_denue, conf_denue)) = conteos_por_scian
                .get(&act.codigo_scian)
                .or_else(|| conteos_por_scian.get(clave_busq))
            {
                salida.push(RegistroSAIC {
                    cvegeo: destino.cvegeo.clone(),
                    cve_ent: destino.cve_ent.clone(),
                    cve_mun: destino.cve_mun.clone(),
                    nomgeo: destino.nomgeo.clone(),
                    indicador_id: act.indicador_id.clone(),
                    codigo_scian: act.codigo_scian.clone(),
                    descripcion_scian: act.descripcion_scian.clone(),
                    periodo: per,
                    valor: if conf_denue { 0.0 } else { val_denue },
                    es_confidencial: conf_denue,
                });
                continue;
            }

            if let Some(serie_bise) = cache_bise.get(&act.indicador_id) {
                let obs_elegida = serie_bise
                    .iter()
                    .find(|(a, _, _)| *a == per || *a + 1 == per)
                    .or_else(|| serie_bise.first());

                if let Some(&(_, val_bise, conf_bise)) = obs_elegida {
                    salida.push(RegistroSAIC {
                        cvegeo: destino.cvegeo.clone(),
                        cve_ent: destino.cve_ent.clone(),
                        cve_mun: destino.cve_mun.clone(),
                        nomgeo: destino.nomgeo.clone(),
                        indicador_id: act.indicador_id.clone(),
                        codigo_scian: act.codigo_scian.clone(),
                        descripcion_scian: act.descripcion_scian.clone(),
                        periodo: per,
                        valor: val_bise,
                        es_confidencial: conf_bise,
                    });
                    continue;
                }
            }

            let es_reserva_real = act.nivel >= 6 && destino.cve_mun != "000";
            salida.push(RegistroSAIC {
                cvegeo: destino.cvegeo.clone(),
                cve_ent: destino.cve_ent.clone(),
                cve_mun: destino.cve_mun.clone(),
                nomgeo: destino.nomgeo.clone(),
                indicador_id: act.indicador_id.clone(),
                codigo_scian: act.codigo_scian.clone(),
                descripcion_scian: act.descripcion_scian.clone(),
                periodo: per,
                valor: 0.0,
                es_confidencial: es_reserva_real,
            });
        }
    }

    Ok(salida)
}