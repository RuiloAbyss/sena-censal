use crate::db::CatalogoGeoItem;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntidadGeo {
    pub cve_ent: String,
    pub nombre: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DestinoGeo {
    pub cve_ent: String,
    pub cve_mun: String,
    pub nombre_geo: String,
}

#[derive(Debug, Deserialize)]
struct InegiAgesgeoMunResp {
    datos: Option<Vec<InegiAgesgeoMunItem>>,
}

#[derive(Debug, Deserialize)]
struct InegiAgesgeoMunItem {
    cve_agee: String,
    cve_agem: String,
    nom_agem: String,
}

pub async fn sincronizar_entidades_inegi() -> Result<Vec<EntidadGeo>, String> {
    let url = "https://gaia.inegi.org.mx/wscatgeo/mgee/";
    let client = reqwest::Client::builder().timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())?;

    if let Ok(resp) = client.get(url).send().await {
        if let Ok(parsed) = resp.json::<InegiAgesgeoMunResp>().await {
            if let Some(datos) = parsed.datos {
                return Ok(datos.into_iter().map(|e| EntidadGeo {
                    cve_ent: e.cve_agee,
                    nombre: e.nom_agem,
                }).collect());
            }
        }
    }
    Err("Error descargando catálogo INEGI.".into())
}

pub async fn cargar_municipios_estado(db_path: &PathBuf, cve_ent: &str) -> Result<Vec<CatalogoGeoItem>, String> {
    if let Ok(locales) = crate::db::leer_municipios_estado(db_path, cve_ent) {
        if !locales.is_empty() {
            return Ok(locales);
        }
    }

    let url = format!("https://gaia.inegi.org.mx/wscatgeo/mgee/{}", cve_ent);
    let client = reqwest::Client::builder().timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())?;
    let resp = client.get(&url).send().await.map_err(|e| format!("Error INEGI: {}", e))?;
    let parsed = resp.json::<InegiAgesgeoMunResp>().await.map_err(|e| format!("Error parseo: {}", e))?;

    if let Some(datos) = parsed.datos {
        let items: Vec<CatalogoGeoItem> = datos.into_iter().map(|m| CatalogoGeoItem {
            cve_ent: m.cve_agee,
            cve_mun: m.cve_agem,
            nombre: m.nom_agem,
        }).collect();

        let _ = crate::db::insertar_catalogo_geo(db_path, &items);
        Ok(items)
    } else {
        Err(format!("Sin municipios para {}", cve_ent))
    }
}