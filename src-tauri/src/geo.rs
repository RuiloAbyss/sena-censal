use crate::db::{EntidadGeo, MunicipioGeo};
use serde_json::Value;
use std::time::Duration;

fn extraer_texto(val: &Value, claves: &[&str]) -> String {
    for k in claves {
        if let Some(v) = val.get(k) {
            if let Some(s) = v.as_str() {
                let recortado = s.trim();
                if !recortado.is_empty() {
                    return recortado.to_string();
                }
            } else if let Some(n) = v.as_i64() {
                return n.to_string();
            } else if let Some(n) = v.as_u64() {
                return n.to_string();
            }
        }
    }
    String::new()
}

fn extraer_poblacion(val: &Value) -> i64 {
    for k in &["pob_total", "pob_tot", "poblacion", "total"] {
        if let Some(v) = val.get(k) {
            if let Some(n) = v.as_i64() {
                return n;
            } else if let Some(s) = v.as_str() {
                let limpio = s.trim().replace(',', "");
                if let Ok(n) = limpio.parse::<i64>() {
                    return n;
                }
            }
        }
    }
    0
}

pub async fn descargar_entidades_wscatgeo() -> Result<Vec<EntidadGeo>, String> {
    let url = "https://gaia.inegi.org.mx/wscatgeo/v2/mgee/";
    
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Error creando cliente HTTP: {}", e))?;

    let resp = client
        .get(url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .header("Accept", "application/json, text/plain, */*")
        .send()
        .await
        .map_err(|e| format!("Fallo de red al conectar con GAIA-INEGI: {}", e))?;

    let status = resp.status();
    let body_text = resp
        .text()
        .await
        .map_err(|e| format!("Error leyendo respuesta del INEGI: {}", e))?;

    if !status.is_success() {
        return Err(format!("INEGI respondió con código HTTP {}: {}", status, body_text));
    }

    let parsed: Value = serde_json::from_str(&body_text).map_err(|_e| {
        format!(
            "El servidor no devolvió JSON válido. Respuesta recibida: {}",
            if body_text.len() > 250 { &body_text[..250] } else { &body_text }
        )
    })?;

    // El catálogo puede venir en parsed["datos"] o directamente como un arreglo
    let arreglo = if let Some(datos) = parsed.get("datos").and_then(|d| d.as_array()) {
        datos
    } else if let Some(arr) = parsed.as_array() {
        arr
    } else {
        return Err(format!("Estructura JSON inesperada: {}", parsed));
    };

    let mut entidades = Vec::new();
    for item in arreglo {
        let mut cve_ent = extraer_texto(item, &["cve_ent", "cve_agee", "cvegeo", "cve"]);
        // Normalizar clave a dos dígitos ("1" -> "01")
        if cve_ent.len() == 1 {
            cve_ent = format!("0{}", cve_ent);
        }

        let nomgeo = extraer_texto(item, &["nomgeo", "nom_agee", "nombre", "nom_ent"]);
        let mut nom_abrev = extraer_texto(item, &["nom_abrev", "abrev"]);
        if nom_abrev.is_empty() {
            nom_abrev = cve_ent.clone();
        }
        let pob_total = extraer_poblacion(item);

        if !cve_ent.is_empty() && !nomgeo.is_empty() {
            entidades.push(EntidadGeo {
                cve_ent,
                nomgeo,
                nom_abrev,
                pob_total,
            });
        }
    }

    if entidades.is_empty() {
        return Err("No se encontraron entidades federativas en la respuesta del INEGI.".into());
    }

    // Ordenar por clave (01 a 32)
    entidades.sort_by(|a, b| a.cve_ent.cmp(&b.cve_ent));
    Ok(entidades)
}

pub async fn descargar_municipios_por_estado_wscatgeo(
    cve_ent: &str,
) -> Result<Vec<MunicipioGeo>, String> {
    let url = format!("https://gaia.inegi.org.mx/wscatgeo/v2/mgem/{}", cve_ent);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Error cliente HTTP: {}", e))?;

    let resp = client
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .header("Accept", "application/json, text/plain, */*")
        .send()
        .await
        .map_err(|e| format!("Error conectando a municipios de {}: {}", cve_ent, e))?;

    let status = resp.status();
    let body_text = resp
        .text()
        .await
        .map_err(|e| format!("Error leyendo respuesta: {}", e))?;

    if !status.is_success() {
        return Err(format!("HTTP {} en municipios de {}: {}", status, cve_ent, body_text));
    }

    let parsed: Value = serde_json::from_str(&body_text).map_err(|_e| {
        format!(
            "JSON inválido para entidad {}. Contenido: {}",
            cve_ent,
            if body_text.len() > 200 { &body_text[..200] } else { &body_text }
        )
    })?;

    let arreglo = if let Some(datos) = parsed.get("datos").and_then(|d| d.as_array()) {
        datos
    } else if let Some(arr) = parsed.as_array() {
        arr
    } else {
        return Ok(Vec::new());
    };

    let mut municipios = Vec::new();
    for item in arreglo {
        let mut cve_e = extraer_texto(item, &["cve_ent", "cve_agee"]);
        if cve_e.is_empty() {
            cve_e = cve_ent.to_string();
        }
        if cve_e.len() == 1 {
            cve_e = format!("0{}", cve_e);
        }

        let mut cve_m = extraer_texto(item, &["cve_mun", "cve_agem"]);
        while cve_m.len() < 3 && !cve_m.is_empty() {
            cve_m = format!("0{}", cve_m);
        }

        let mut cvegeo = extraer_texto(item, &["cvegeo"]);
        if cvegeo.is_empty() {
            cvegeo = format!("{}{}", cve_e, cve_m);
        }

        let nomgeo = extraer_texto(item, &["nomgeo", "nom_agem", "nombre"]);
        let pob_total = extraer_poblacion(item);

        if !cve_m.is_empty() && !nomgeo.is_empty() {
            municipios.push(MunicipioGeo {
                cvegeo,
                cve_ent: cve_e,
                cve_mun: cve_m,
                nomgeo,
                pob_total,
            });
        }
    }

    municipios.sort_by(|a, b| a.cve_mun.cmp(&b.cve_mun));
    Ok(municipios)
}