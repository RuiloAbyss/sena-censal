use crate::db::{DestinoGeo, RegistroCPV};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicadorMetaCPV {
    pub id: String,
    pub descripcion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerieDescubiertaCPV {
    pub indicador: IndicadorMetaCPV,
    pub periodos_censales: Vec<i32>,
    pub conteos_omitidos: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudDescargaCPV {
    pub destinos: Vec<DestinoGeo>,
    pub indicadores: Vec<IndicadorMetaCPV>,
    pub periodos_filtro: Vec<i32>,
    pub token: String,
}

#[derive(Debug, Deserialize)]
struct InegiClCodeItem {
    #[serde(rename = "value")]
     _value: String,
    #[serde(rename = "Description")]
    description: String,
}

#[derive(Debug, Deserialize)]
struct InegiClCatalogResp {
    #[serde(rename = "CODE")]
    code: Option<Vec<InegiClCodeItem>>,
}

#[derive(Debug, Deserialize)]
struct InegiObs {
    #[serde(rename = "TIME_PERIOD")]
    time_period: String,
    #[serde(rename = "OBS_VALUE")]
    obs_value: Option<String>,
}

#[derive(Debug, Deserialize)]
struct InegiSerie {
    #[serde(rename = "OBSERVATIONS")]
    observations: Vec<InegiObs>,
}

#[derive(Debug, Deserialize)]
struct InegiIndicatorResp {
    #[serde(rename = "Series")]
    series: Option<Vec<InegiSerie>>,
}

/// Consulta en vivo el nombre oficial del indicador en CL_INDICATOR y los años censales reales disponibles en BISE
pub async fn inspeccionar_indicador_cpv_inegi(
    indicador_id: &str,
    token: &str,
) -> Result<SerieDescubiertaCPV, String> {
    let token_limpio = token.trim();
    if token_limpio.is_empty() {
        return Err("Debes ingresar tu Token oficial de la API de Indicadores del INEGI.".into());
    }

    let id_limpio = indicador_id.trim();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("SENA-Censal/1.0")
        .build()
        .map_err(|e| e.to_string())?;

    // 1. Obtener el nombre oficial del indicador desde el catálogo CL_INDICATOR del INEGI
    let url_meta = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/CL_INDICATOR/{}/es/BISE/2.0/{}?type=json",
        id_limpio, token_limpio
    );

    let mut nombre_oficial = format!("Indicador CPV {}", id_limpio);
    if let Ok(resp_meta) = client.get(&url_meta).send().await {
        if let Ok(cat) = resp_meta.json::<InegiClCatalogResp>().await {
            if let Some(codes) = cat.code {
                if let Some(first) = codes.first() {
                    nombre_oficial = first.description.clone();
                }
            }
        }
    }

    // 2. Consultar la serie histórica nacional ("00") con reciente=false para descubrir los años reales publicados
    let url_serie = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/00/false/BISE/2.0/{}?type=json",
        id_limpio, token_limpio
    );

    let resp = client
        .get(&url_serie)
        .send()
        .await
        .map_err(|e| format!("Error de red al consultar BISE-INEGI: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "El servidor del INEGI rechazó la consulta para el indicador {} (HTTP {}). Verifica el ID y tu Token.",
            id_limpio,
            resp.status()
        ));
    }

    let parsed: InegiIndicatorResp = resp.json().await.map_err(|e| {
        format!(
            "La respuesta del INEGI para el indicador {} no contiene una serie JSON válida: {}",
            id_limpio, e
        )
    })?;

    let mut periodos_censales = BTreeSet::new();
    let mut conteos_omitidos = BTreeSet::new();

    if let Some(series) = parsed.series {
        if let Some(primera) = series.first() {
            for obs in &primera.observations {
                if let Ok(anio) = obs.time_period.trim().parse::<i32>() {
                    // Regla metodológica: excluir Conteos de Población (1995, 2005) y Encuesta Intercensal (2015)
                    if anio == 1995 || anio == 2005 || anio == 2015 || anio % 10 == 5 {
                        conteos_omitidos.insert(anio);
                    } else {
                        periodos_censales.insert(anio);
                    }
                }
            }
        }
    }

    if periodos_censales.is_empty() {
        return Err(format!(
            "El INEGI no devolvió periodos censales en el banco BISE para el indicador {}.",
            id_limpio
        ));
    }

    Ok(SerieDescubiertaCPV {
        indicador: IndicadorMetaCPV {
            id: id_limpio.to_string(),
            descripcion: nombre_oficial,
        },
        periodos_censales: periodos_censales.into_iter().collect(),
        conteos_omitidos: conteos_omitidos.into_iter().collect(),
    })
}

/// Descarga las observaciones reales de la API del INEGI para una locación específica ("00", "18" o "18017")
pub async fn descargar_cpv_real_por_destino(
    destino: &DestinoGeo,
    indicador: &IndicadorMetaCPV,
    periodos_filtro: &[i32],
    token: &str,
) -> Result<Vec<RegistroCPV>, String> {
    let token_limpio = token.trim();
    if token_limpio.is_empty() {
        return Err("Token de INEGI vacío.".into());
    }

    // Nota crítica de la API v2.0 de INEGI: siempre pedir reciente=false para municipios y usar clave de 2 o 5 dígitos
    let url = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/false/BISE/2.0/{}?type=json",
        indicador.id, destino.cvegeo, token_limpio
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("SENA-Censal/1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&url)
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

    let parsed: InegiIndicatorResp = resp
        .json()
        .await
        .map_err(|e| format!("Error leyendo JSON de {}: {}", destino.cvegeo, e))?;

    let mut resultados = Vec::new();
    if let Some(series) = parsed.series {
        if let Some(primera) = series.first() {
            for obs in &primera.observations {
                if let Ok(anio) = obs.time_period.trim().parse::<i32>() {
                    // Excluir conteos intermedios y respetar el filtro de años marcados por el usuario
                    if anio % 10 != 5 && periodos_filtro.contains(&anio) {
                        if let Some(raw_val) = &obs.obs_value {
                            if let Ok(valor_num) = raw_val.trim().replace(',', "").parse::<f64>() {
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