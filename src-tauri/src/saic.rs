use crate::db::{DestinoGeo, RegistroSAIC};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicadorScianMeta {
    pub indicador_id: String,
    pub codigo_scian: String,
    pub descripcion_scian: String,
    pub banco: String, // "BIE-BISE" o "BISE"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerieDescubiertaSAIC {
    pub meta: IndicadorScianMeta,
    pub periodos_disponibles: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudDescargaSAIC {
    pub destinos: Vec<DestinoGeo>,
    pub series: Vec<IndicadorScianMeta>,
    pub periodos_filtro: Vec<i32>,
    pub token: String,
}

#[derive(Debug, Deserialize)]
struct InegiClCodeItem {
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

/// Consulta directamente en la API del INEGI (BIE-BISE o BISE) los metadatos y periodos reales de un indicador económico/SCIAN
pub async fn inspeccionar_indicador_saic_inegi(
    indicador_id: &str,
    codigo_scian: &str,
    banco: &str,
    token: &str,
) -> Result<SerieDescubiertaSAIC, String> {
    let token_limpio = token.trim();
    if token_limpio.is_empty() {
        return Err("Ingresa un Token válido de la API del INEGI.".into());
    }

    let id_limpio = indicador_id.trim();
    let scian_limpio = codigo_scian.trim();
    let banco_limpio = if banco.trim().is_empty() {
        "BIE-BISE"
    } else {
        banco.trim()
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("SENA-Censal/1.0")
        .build()
        .map_err(|e| e.to_string())?;

    // 1. Consultar descripción real en CL_INDICATOR
    let url_meta = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/CL_INDICATOR/{}/es/{}/2.0/{}?type=json",
        id_limpio, banco_limpio, token_limpio
    );

    let mut descripcion_oficial = format!("Actividad SCIAN {} (Ind. {})", scian_limpio, id_limpio);
    if let Ok(resp_meta) = client.get(&url_meta).send().await {
        if let Ok(cat) = resp_meta.json::<InegiClCatalogResp>().await {
            if let Some(codes) = cat.code {
                if let Some(first) = codes.first() {
                    descripcion_oficial = first.description.clone();
                }
            }
        }
    }

    // 2. Consultar serie real en el INEGI para descubrir qué periodos existen
    let url_serie = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/00/false/{}/2.0/{}?type=json",
        id_limpio, banco_limpio, token_limpio
    );

    let resp = client
        .get(&url_serie)
        .send()
        .await
        .map_err(|e| format!("Error de red al conectar con INEGI ({}): {}", banco_limpio, e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "El INEGI devolvió HTTP {} para el indicador {} en el banco {}.",
            resp.status(),
            id_limpio,
            banco_limpio
        ));
    }

    let parsed: InegiIndicatorResp = resp.json().await.map_err(|e| {
        format!(
            "No se pudo interpretar la serie JSON del indicador {}: {}",
            id_limpio, e
        )
    })?;

    let mut periodos = BTreeSet::new();
    if let Some(series) = parsed.series {
        if let Some(primera) = series.first() {
            for obs in &primera.observations {
                let texto_per = obs.time_period.trim();
                let anio_str = texto_per.split('/').next().unwrap_or(texto_per);
                if let Ok(anio) = anio_str.parse::<i32>() {
                    periodos.insert(anio);
                }
            }
        }
    }

    if periodos.is_empty() {
        return Err(format!(
            "El indicador {} no devolvió observaciones en el banco {}.",
            id_limpio, banco_limpio
        ));
    }

    Ok(SerieDescubiertaSAIC {
        meta: IndicadorScianMeta {
            indicador_id: id_limpio.to_string(),
            codigo_scian: scian_limpio.to_string(),
            descripcion_scian: descripcion_oficial,
            banco: banco_limpio.to_string(),
        },
        periodos_disponibles: periodos.into_iter().collect(),
    })
}

/// Descarga los valores reales desde la API del INEGI evaluando si existen celdas con reserva de confidencialidad
pub async fn descargar_saic_real_por_destino(
    destino: &DestinoGeo,
    meta: &IndicadorScianMeta,
    periodos_filtro: &[i32],
    token: &str,
) -> Result<Vec<RegistroSAIC>, String> {
    let url = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/false/{}/2.0/{}?type=json",
        meta.indicador_id,
        destino.cvegeo,
        meta.banco,
        token.trim()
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
            meta.indicador_id
        ));
    }

    let parsed: InegiIndicatorResp = resp
        .json()
        .await
        .map_err(|e| format!("Error interpretando JSON de {}: {}", destino.cvegeo, e))?;

    let mut salida = Vec::new();
    if let Some(series) = parsed.series {
        if let Some(primera) = series.first() {
            for obs in &primera.observations {
                let texto_per = obs.time_period.trim();
                let anio_str = texto_per.split('/').next().unwrap_or(texto_per);
                if let Ok(anio) = anio_str.parse::<i32>() {
                    if periodos_filtro.contains(&anio) {
                        let raw_str = obs.obs_value.clone().unwrap_or_default();
                        let limpio = raw_str.trim().replace(',', "");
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

    Ok(salida)
}