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
    pub actividades: Vec<ItemCatalogoScian>,
    pub periodos_filtro: Vec<i32>,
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

fn insertar_con_ancestros(
    mapa: &mut BTreeMap<String, ItemCatalogoScian>,
    periodo: i32,
    codigo: String,
    descripcion: String,
    indicador_id: String,
) {
    if codigo == "31-33" || codigo == "48-49" || codigo.len() == 2 {
        let (niv, pad) = deducir_jerarquia_scian(&codigo);
        mapa.insert(
            codigo.clone(),
            ItemCatalogoScian {
                periodo,
                codigo_scian: codigo,
                codigo_padre: pad,
                descripcion_scian: descripcion,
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

    mapa.entry(raiz_2d.clone())
        .or_insert_with(|| ItemCatalogoScian {
            periodo,
            codigo_scian: raiz_2d,
            codigo_padre: String::new(),
            descripcion_scian: format!("Sector SCIAN {}", pref2),
            nivel: 2,
            indicador_id: indicador_id.clone(),
        });

    for lon in 3..=codigo.len() {
        let sub_cod = codigo[0..lon].to_string();
        let (niv, pad) = deducir_jerarquia_scian(&sub_cod);
        let es_hoja = lon == codigo.len();

        let entrada = mapa
            .entry(sub_cod.clone())
            .or_insert_with(|| ItemCatalogoScian {
                periodo,
                codigo_scian: sub_cod.clone(),
                codigo_padre: pad,
                descripcion_scian: if es_hoja {
                    descripcion.clone()
                } else {
                    format!("Subsector/Rama SCIAN {}", sub_cod)
                },
                nivel: niv,
                indicador_id: indicador_id.clone(),
            });

        if es_hoja && entrada.descripcion_scian.starts_with("Subsector/Rama SCIAN") {
            entrada.descripcion_scian = descripcion.clone();
        }
    }
}

/// Descarga las claves y series económicas de BISE (familia 530000xxxx de Censos Económicos) y DENUE
/// usando el Token configurado en SQLite.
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

    // 1. Escanear el bloque de indicadores de Censos Económicos en BISE (5300000001..5300000060)
    // utilizando exactamente la estructura de URL que compartiste:
    // https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/5300000018/es/00/false/BISE/2.0/{token}?type=json
    let ids_censos_economicos: Vec<String> = (1..=45)
        .map(|n| format!("530000{:04}", n))
        .collect();

    for ind_id in &ids_censos_economicos {
        let url_ind = format!(
            "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/00/false/BISE/2.0/{}?type=json",
            ind_id, token
        );

        if let Ok(resp) = client
            .get(&url_ind)
            .header("Accept", "application/json")
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(txt) = resp.text().await {
                    if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                        if let Some(series) = val.get("Series").and_then(|s| s.as_array()) {
                            if let Some(primera) = series.first() {
                                // Consultar el nombre oficial de este indicador 530000xxxx en CL_INDICATOR
                                let url_cl = format!(
                                    "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/CL_INDICATOR/{}/es/BISE/2.0/{}?type=json",
                                    ind_id, token
                                );
                                let mut nombre_indicador = format!("Indicador Económico BISE {}", ind_id);
                                if let Ok(r_cl) = client.get(&url_cl).send().await {
                                    if let Ok(t_cl) = r_cl.text().await {
                                        if let Ok(v_cl) = serde_json::from_str::<Value>(&t_cl) {
                                            if let Some(desc_oficial) = v_cl
                                                .get("CODE")
                                                .and_then(|c| c.as_array())
                                                .and_then(|a| a.first())
                                                .and_then(|f| f.get("Description"))
                                                .and_then(|d| d.as_str())
                                            {
                                                nombre_indicador = desc_oficial.trim().to_string();
                                            }
                                        }
                                    }
                                }

                                // Si el nombre contiene una clave SCIAN la extrae, si es un indicador global de CE lo registra con su ID
                                if let Some((cod, desc)) =
                                    extraer_scian_de_texto_inegi(&nombre_indicador)
                                {
                                    insertar_con_ancestros(
                                        &mut mapa_scian,
                                        periodo,
                                        cod,
                                        desc,
                                        ind_id.clone(),
                                    );
                                } else if primera.get("OBSERVATIONS").is_some() {
                                    let cod_ind = format!("CE-{}", &ind_id[6..]);
                                    mapa_scian.insert(
                                        cod_ind.clone(),
                                        ItemCatalogoScian {
                                            periodo,
                                            codigo_scian: cod_ind,
                                            codigo_padre: String::new(),
                                            descripcion_scian: nombre_indicador,
                                            nivel: 2,
                                            indicador_id: ind_id.clone(),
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

    // 2. Complementar con el barrido de actividades SCIAN (2 a 6 dígitos) en la API de INEGI usando el mismo Token
    for sector_pref in ["11", "21", "23", "31", "43", "46", "48", "51", "52", "54", "61", "62", "71", "72", "81"] {
        let url_denue = format!(
            "https://www.inegi.org.mx/app/api/denue/v1/consulta/BuscarAreaAct/00/0/0/0/0/{}/0/0/0/0/1/80/0/{}",
            sector_pref, token
        );

        if let Ok(resp) = client
            .get(&url_denue)
            .header("Accept", "application/json")
            .send()
            .await
        {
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
                    for registro in arr {
                        let texto_clase = registro
                            .get("Clase_actividad")
                            .or_else(|| registro.get("Actividad"))
                            .and_then(|c| c.as_str())
                            .unwrap_or("");

                        if let Some((cod, desc)) = extraer_scian_de_texto_inegi(texto_clase) {
                            insertar_con_ancestros(
                                &mut mapa_scian,
                                periodo,
                                cod,
                                desc,
                                "5300000018".to_string(),
                            );
                        }
                    }
                }
            }
        }
    }

    if mapa_scian.is_empty() {
        return Err(format!(
            "El servidor del INEGI no devolvió resultados para el periodo {}. Verifica que el Token guardado en '4. Configuración' sea válido.",
            periodo
        ));
    }

    Ok(mapa_scian.into_values().collect())
}

/// Descarga los datos económicos reales utilizando la URL `INDICATOR/{id}/es/{cvegeo}/false/BISE/2.0/{token}?type=json`
pub async fn descargar_saic_real_por_destino(
    db_path: &PathBuf,
    destino: &DestinoGeo,
    actividad: &ItemCatalogoScian,
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroSAIC>, String> {
    let token = obtener_token_inegi(db_path)?;

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| e.to_string())?;

    let mut salida = Vec::new();

    // 1. Consultar directamente el endpoint BISE 2.0 que compartiste (con false para obtener todos los periodos o true para el más reciente)
    let url_bise = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/false/BISE/2.0/{}?type=json",
        actividad.indicador_id, destino.cvegeo, token
    );

    if let Ok(resp) = client
        .get(&url_bise)
        .header("Accept", "application/json")
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(txt) = resp.text().await {
                if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                    if let Some(series) = val.get("Series").and_then(|s| s.as_array()) {
                        if let Some(primera) = series.first() {
                            if let Some(obs_arr) =
                                primera.get("OBSERVATIONS").and_then(|o| o.as_array())
                            {
                                for obs in obs_arr {
                                    let tp = obs
                                        .get("TIME_PERIOD")
                                        .and_then(|p| p.as_str())
                                        .unwrap_or("");
                                    if let Ok(anio_obs) = tp.trim().parse::<i32>() {
                                        // En BISE 530000xxxx, TIME_PERIOD viene con el año de referencia (ej. "2018" para el CE 2019, "2013" para CE 2014, "2023" para CE 2024)
                                        let coincide_periodo = periodos_filtro.contains(&anio_obs)
                                            || periodos_filtro.contains(&(anio_obs + 1));

                                        if coincide_periodo {
                                            let periodo_guardar =
                                                if periodos_filtro.contains(&anio_obs) {
                                                    anio_obs
                                                } else {
                                                    anio_obs + 1
                                                };

                                            let raw_val = obs
                                                .get("OBS_VALUE")
                                                .and_then(|v| v.as_str())
                                                .unwrap_or("0");
                                            let limpio = raw_val.trim().replace(',', "");
                                            let es_conf = limpio.is_empty()
                                                || limpio == "*"
                                                || limpio.eq_ignore_ascii_case("C");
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
                                                indicador_id: actividad.indicador_id.clone(),
                                                codigo_scian: actividad.codigo_scian.clone(),
                                                descripcion_scian: actividad
                                                    .descripcion_scian
                                                    .clone(),
                                                periodo: periodo_guardar,
                                                valor: valor_num,
                                                es_confidencial: es_conf,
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
    }

    // 2. Si es una clave SCIAN específica (ej. "311811") no cubierta por el indicador global BISE, cuantificar en DENUE
    if salida.is_empty() && !actividad.codigo_scian.starts_with("CE-") {
        let area_denue = if destino.cvegeo == "00" {
            "0"
        } else {
            &destino.cvegeo
        };
        let scian_limpio = actividad
            .codigo_scian
            .split('-')
            .next()
            .unwrap_or(&actividad.codigo_scian);

        let url_cuant = format!(
            "https://www.inegi.org.mx/app/api/denue/v1/consulta/Cuantificar/{}/{}/0/{}",
            scian_limpio, area_denue, token
        );

        if let Ok(resp) = client
            .get(&url_cuant)
            .header("Accept", "application/json")
            .send()
            .await
        {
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
                    let mut total_unidades = 0.0;
                    for item in arr {
                        if let Some(s) = item.get("Total").and_then(|t| t.as_str()) {
                            total_unidades +=
                                s.trim().replace(',', "").parse::<f64>().unwrap_or(0.0);
                        } else if let Some(n) = item.get("Total").and_then(|t| t.as_f64()) {
                            total_unidades += n;
                        }
                    }

                    for &per in periodos_filtro {
                        salida.push(RegistroSAIC {
                            cvegeo: destino.cvegeo.clone(),
                            cve_ent: destino.cve_ent.clone(),
                            cve_mun: destino.cve_mun.clone(),
                            nomgeo: destino.nomgeo.clone(),
                            indicador_id: actividad.indicador_id.clone(),
                            codigo_scian: actividad.codigo_scian.clone(),
                            descripcion_scian: actividad.descripcion_scian.clone(),
                            periodo: per,
                            valor: total_unidades,
                            es_confidencial: false,
                        });
                    }
                }
            }
        }
    }

    if salida.is_empty() {
        return Err(format!(
            "INEGI no devolvió observaciones para {} en {}",
            actividad.codigo_scian, destino.cvegeo
        ));
    }

    Ok(salida)
}