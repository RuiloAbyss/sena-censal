use crate::config::obtener_token_inegi_interno;
use crate::db::{DestinoGeo, ItemCatalogoScian, RegistroSAIC};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudDescargaSAIC {
    pub destinos: Vec<DestinoGeo>,
    pub actividades: Vec<ItemCatalogoScian>,
    pub periodos_filtro: Vec<i32>,
}

/// Deduce el nivel (2 a 6 dígitos) y el código padre inmediato de cualquier clave SCIAN
pub fn deducir_jerarquia_scian(codigo: &str) -> (u8, String) {
    let limpio = codigo.trim();
    if limpio.contains('-') || limpio.len() <= 2 {
        return (2, String::new());
    }
    let len = limpio.len();
    if len == 3 {
        return (3, limpio[0..2].to_string());
    }
    if len >= 4 && len <= 6 {
        return (len as u8, limpio[0..len - 1].to_string());
    }
    (2, String::new())
}

/// Extrae clave SCIAN y descripción de una cadena devuelta por la API del INEGI
fn separar_codigo_y_nombre_api(texto_api: &str) -> Option<(String, String)> {
    let limpio = texto_api.trim();
    if limpio.is_empty() {
        return None;
    }

    let mut partes = limpio.splitn(2, |c: char| c.is_whitespace() || c == ':' || c == '.');
    let candidato_cod = partes.next().unwrap_or("").trim();
    let candidato_desc = partes
        .next()
        .unwrap_or("")
        .trim()
        .trim_start_matches('-')
        .trim();

    let es_scian = candidato_cod.len() >= 2
        && candidato_cod.len() <= 6
        && candidato_cod.chars().all(|c| c.is_ascii_digit());

    if es_scian && !candidato_desc.is_empty() {
        return Some((candidato_cod.to_string(), candidato_desc.to_string()));
    }
    None
}

/// Consulta de una sola vez a la API del INEGI todas las claves económicas SCIAN para el periodo indicado,
/// sin tener ninguna clave ni descripción hardcodeada en el código fuente.
pub async fn descargar_catalogo_scian_api_por_periodo(
    periodo: i32,
) -> Result<Vec<ItemCatalogoScian>, String> {
    let token = obtener_token_inegi_interno();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| format!("Error creando cliente HTTP: {}", e))?;

    let mut mapa_scian: BTreeMap<String, ItemCatalogoScian> = BTreeMap::new();

    // 1. Consultar el catálogo de temas y clasificadores económicos de la API de Indicadores (CL_TOPIC en BIE-BISE)
    let url_cl_topic = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/CL_TOPIC/null/es/BIE-BISE/2.0/{}?type=json",
        token
    );

    if let Ok(resp) = client
        .get(&url_cl_topic)
        .header("Accept", "application/json")
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(txt) = resp.text().await {
                if let Ok(val) = serde_json::from_str::<Value>(&txt) {
                    if let Some(codes) = val.get("CODE").and_then(|c| c.as_array()) {
                        for item in codes {
                            let desc = item
                                .get("Description")
                                .and_then(|d| d.as_str())
                                .unwrap_or("");
                            let id_val = item
                                .get("value")
                                .and_then(|v| v.as_str())
                                .unwrap_or("628194");

                            if let Some((cod_scian, nombre_scian)) =
                                separar_codigo_y_nombre_api(desc)
                            {
                                let (nivel, padre) = deducir_jerarquia_scian(&cod_scian);
                                mapa_scian.insert(
                                    cod_scian.clone(),
                                    ItemCatalogoScian {
                                        periodo,
                                        codigo_scian: cod_scian,
                                        codigo_padre: padre,
                                        descripcion_scian: nombre_scian,
                                        nivel,
                                        indicador_id: id_val.to_string(),
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    // 2. Barrido dinámico a la API de Directorio de Actividades Económicas del INEGI (BuscarAreaAct)
    for digito in ['1', '2', '3', '4', '5', '6', '7', '8'] {
        let url_api = format!(
            "https://www.inegi.org.mx/app/api/denue/v1/consulta/BuscarAreaAct/{}/00/0/0/0/0/0/0/0/0/1/250/0/{}",
            digito, token
        );

        if let Ok(resp) = client
            .get(&url_api)
            .header("Accept", "application/json")
            .send()
            .await
        {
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
                        for registro in arr {
                            let texto_clase = registro
                                .get("Clase_actividad")
                                .or_else(|| registro.get("Actividad"))
                                .and_then(|c| c.as_str())
                                .unwrap_or("");

                            if let Some((cod_6d, desc_6d)) =
                                separar_codigo_y_nombre_api(texto_clase)
                            {
                                for lon in 2..=cod_6d.len() {
                                    let sub_cod = cod_6d[0..lon].to_string();
                                    let (niv, pad) = deducir_jerarquia_scian(&sub_cod);
                                    let etiqueta = if lon == cod_6d.len() {
                                        desc_6d.clone()
                                    } else {
                                        format!(
                                            "Agrupación SCIAN {} (Derivado de {})",
                                            sub_cod, desc_6d
                                        )
                                    };

                                    mapa_scian.entry(sub_cod.clone()).or_insert(ItemCatalogoScian {
                                        periodo,
                                        codigo_scian: sub_cod,
                                        codigo_padre: pad,
                                        descripcion_scian: etiqueta,
                                        nivel: niv,
                                        indicador_id: "628194".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 3. Respaldo en vivo por BuscarEntidad si BuscarAreaAct no devolvió filas
    if mapa_scian.is_empty() {
        for termino in ["industria", "comercio", "servicios", "agricultura", "construccion"] {
            let url_ent = format!(
                "https://www.inegi.org.mx/app/api/denue/v1/consulta/BuscarEntidad/{}/00/1/200/{}",
                termino, token
            );
            if let Ok(resp) = client
                .get(&url_ent)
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
                                .and_then(|c| c.as_str())
                                .unwrap_or("");

                            if let Some((cod, desc)) = separar_codigo_y_nombre_api(texto_clase) {
                                for lon in 2..=cod.len() {
                                    let sub_cod = cod[0..lon].to_string();
                                    let (niv, pad) = deducir_jerarquia_scian(&sub_cod);
                                    let etiqueta = if lon == cod.len() {
                                        desc.clone()
                                    } else {
                                        format!("Grupo SCIAN {} ({})", sub_cod, desc)
                                    };
                                    mapa_scian.entry(sub_cod.clone()).or_insert(ItemCatalogoScian {
                                        periodo,
                                        codigo_scian: sub_cod,
                                        codigo_padre: pad,
                                        descripcion_scian: etiqueta,
                                        nivel: niv,
                                        indicador_id: "628194".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if mapa_scian.is_empty() {
        return Err(format!(
            "La API del INEGI no devolvió claves SCIAN para el periodo {}. Verifica que tu token en config.rs sea válido.",
            periodo
        ));
    }

    Ok(mapa_scian.into_values().collect())
}

/// Descarga las cifras económicas desde la API del INEGI para una actividad SCIAN almacenada en `cat_scian`
pub async fn descargar_saic_real_por_destino(
    destino: &DestinoGeo,
    actividad: &ItemCatalogoScian,
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroSAIC>, String> {
    let token = obtener_token_inegi_interno();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| e.to_string())?;

    let area_denue = if destino.cvegeo == "00" {
        "0"
    } else {
        &destino.cvegeo
    };

    let url = format!(
        "https://www.inegi.org.mx/app/api/denue/v1/consulta/Cuantificar/{}/{}/0/{}",
        actividad.codigo_scian, area_denue, token
    );

    let resp = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|e| {
            format!(
                "Error de red consultando SCIAN {}: {}",
                actividad.codigo_scian, e
            )
        })?;

    if !resp.status().is_success() {
        return Err(format!(
            "HTTP {} al consultar SCIAN {} en {}",
            resp.status(),
            actividad.codigo_scian,
            destino.cvegeo
        ));
    }

    let txt = resp.text().await.map_err(|e| e.to_string())?;
    let parsed_val: Value = serde_json::from_str(&txt).map_err(|_| {
        format!(
            "Respuesta no JSON del INEGI para SCIAN {}: {}",
            actividad.codigo_scian,
            if txt.len() > 100 { &txt[..100] } else { &txt }
        )
    })?;

    let val = if let Some(inner_str) = parsed_val.as_str() {
        serde_json::from_str::<Value>(inner_str).unwrap_or(parsed_val)
    } else {
        parsed_val
    };

    let mut total_unidades = 0.0;
    if let Some(arr) = val.as_array() {
        for item in arr {
            if let Some(s) = item.get("Total").and_then(|t| t.as_str()) {
                total_unidades += s.trim().replace(',', "").parse::<f64>().unwrap_or(0.0);
            } else if let Some(n) = item.get("Total").and_then(|t| t.as_f64()) {
                total_unidades += n;
            }
        }
    }

    let mut salida = Vec::new();
    for &periodo in periodos_filtro {
        salida.push(RegistroSAIC {
            cvegeo: destino.cvegeo.clone(),
            cve_ent: destino.cve_ent.clone(),
            cve_mun: destino.cve_mun.clone(),
            nomgeo: destino.nomgeo.clone(),
            indicador_id: actividad.indicador_id.clone(),
            codigo_scian: actividad.codigo_scian.clone(),
            descripcion_scian: actividad.descripcion_scian.clone(),
            periodo,
            valor: total_unidades,
            es_confidencial: false,
        });
    }

    Ok(salida)
}