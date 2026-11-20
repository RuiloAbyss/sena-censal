use crate::config::obtener_token_inegi;
use crate::db::{DestinoGeo, RegistroCPV};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, REFERER};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::process::Command;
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

/// 21 rangos quinquenales oficiales de edad (de 0-4 años hasta 100 años y más)
const LISTA_IDS_RANGOS_EDAD_4: &[&str] = &[
    "1002000058", // 0 a 4 años
    "1002000061", // 5 a 9 años
    "1002000064", // 10 a 14 años
    "1002000067", // 15 a 19 años
    "1002000070", // 20 a 24 años
    "1002000073", // 25 a 29 años
    "1002000076", // 30 a 34 años
    "1002000079", // 35 a 39 años
    "1002000082", // 40 a 44 años
    "1002000085", // 45 a 49 años
    "1002000088", // 50 a 54 años
    "1002000091", // 55 a 59 años
    "1002000094", // 60 a 64 años
    "1002000097", // 65 a 69 años
    "1002000100", // 70 a 74 años
    "1002000103", // 75 a 79 años
    "1002000106", // 80 a 84 años
    "1002000109", // 85 a 89 años
    "1002000112", // 90 a 94 años
    "1002000115", // 95 a 99 años
    "1002000118", // 100 años y más
];

const IDS_BASE_CPV: &[&str] = &["1002000001", "1002000002", "1002000003"];

const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

type MapaIterEntidad = HashMap<String, (f64, f64, f64)>;
type MapaBiseGeo = HashMap<String, Vec<(i32, f64)>>;

static CACHE_ITER: OnceLock<Mutex<HashMap<(String, i32), MapaIterEntidad>>> = OnceLock::new();
static CACHE_BISE_GEO: OnceLock<Mutex<HashMap<String, MapaBiseGeo>>> = OnceLock::new();
static CACHE_NOMBRES_RANGOS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn normalizar_geo_bise(cvegeo: &str) -> &str {
    let limpio = cvegeo.trim();
    if limpio == "00" || limpio.is_empty() {
        "0"
    } else {
        limpio
    }
}

fn construir_cliente_cpv() -> Result<reqwest::Client, String> {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers.insert(
        ACCEPT_LANGUAGE,
        HeaderValue::from_static("es-MX,es;q=0.9,en;q=0.8"),
    );
    headers.insert(
        REFERER,
        HeaderValue::from_static("https://www.inegi.org.mx/programas/ccpv/2020/"),
    );

    reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .user_agent(CHROME_UA)
        .default_headers(headers)
        .build()
        .map_err(|e| format!("Error inicializando cliente HTTP CPV: {}", e))
}

fn decodificar_texto_inegi(bytes: &[u8]) -> String {
    let sin_bom = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(sin_bom) {
        Ok(s) => s.to_string(),
        Err(_) => sin_bom.iter().map(|&b| b as char).collect(),
    }
}

fn normalizar_header(h: &str) -> String {
    h.trim()
        .trim_matches('"')
        .to_uppercase()
        .replace('Á', "A")
        .replace('É', "E")
        .replace('Í', "I")
        .replace('Ó', "O")
        .replace('Ú', "U")
        .replace('Ñ', "N")
        .replace(' ', "_")
}

fn parsear_numero_csv(raw: &str) -> Option<f64> {
    let limpio = raw.trim().replace(',', "");
    if limpio.is_empty() || limpio == "*" || limpio.eq_ignore_ascii_case("N/D") {
        return None;
    }
    limpio.parse::<f64>().ok()
}

fn parsear_valor_obs(obs: &Value) -> Option<f64> {
    let v = obs.get("OBS_VALUE")?;
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if let Some(s) = v.as_str() {
        return parsear_numero_csv(s);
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

fn intentar_curl_bytes(url: &str, ruta_tmp: &PathBuf) -> Option<Vec<u8>> {
    let ruta_str = ruta_tmp.to_str()?;
    let status = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "120",
            "-A",
            CHROME_UA,
            "-H",
            "Accept: */*",
            "-H",
            "Referer: https://www.inegi.org.mx/programas/ccpv/2020/",
            "-o",
            ruta_str,
            url,
        ])
        .status()
        .ok()?;

    if !status.success() {
        let _ = fs::remove_file(ruta_tmp);
        return None;
    }

    let bytes = fs::read(ruta_tmp).ok()?;
    let _ = fs::remove_file(ruta_tmp);
    Some(bytes)
}

// =============================================================================
// CAPA 1: DESCARGA MASIVA DE PAQUETES ZIP ITER (POBLACIÓN TOTAL, HOMBRES, MUJERES)
// =============================================================================

fn urls_iter_candidatas(cve_ent: &str, periodo: i32) -> Vec<String> {
    let ent = cve_ent.trim();
    if ent.is_empty() || ent == "00" {
        return Vec::new();
    }

    match periodo {
        2020 => vec![
            format!(
                "https://www.inegi.org.mx/contenidos/programas/ccpv/2020/datosabiertos/iter/iter_{}_cpv2020_csv.zip",
                ent
            ),
            format!(
                "https://www.inegi.org.mx/contenidos/programas/ccpv/2020/microdatos/iter/iter_{}_cpv2020_csv.zip",
                ent
            ),
        ],
        2010 => vec![format!(
            "https://www.inegi.org.mx/contenidos/programas/ccpv/2010/datosabiertos/iter/iter_{}_cpv2010_csv.zip",
            ent
        )],
        _ => Vec::new(),
    }
}

fn parsear_zip_iter(bytes_zip: &[u8]) -> MapaIterEntidad {
    let mut mapa: MapaIterEntidad = HashMap::new();
    let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes_zip)) else {
        return mapa;
    };

    for i in 0..archive.len() {
        let Ok(mut file) = archive.by_index(i) else {
            continue;
        };
        let nombre = file.name().replace('\\', "/").to_lowercase();
        if !nombre.ends_with(".csv")
            || nombre.contains("diccionario")
            || nombre.contains("metadato")
            || nombre.contains("catalogo")
        {
            continue;
        }

        let mut buf = Vec::new();
        if file.read_to_end(&mut buf).is_err() {
            continue;
        }
        let texto = decodificar_texto_inegi(&buf);
        let mut rdr = csv::ReaderBuilder::new()
            .flexible(true)
            .from_reader(texto.as_bytes());

        let Ok(headers) = rdr.headers() else {
            continue;
        };
        let norm_h: Vec<String> = headers.iter().map(normalizar_header).collect();

        let idx_ent = norm_h.iter().position(|h| h == "ENTIDAD" || h == "CVE_ENT");
        let idx_mun = norm_h
            .iter()
            .position(|h| h == "MUN" || h == "MUNICIPIO" || h == "CVE_MUN");
        let idx_loc = norm_h
            .iter()
            .position(|h| h == "LOC" || h == "LOCALIDAD" || h == "CVE_LOC");
        let idx_tot = norm_h.iter().position(|h| h == "POBTOT" || h == "P_TOTAL");
        let idx_mas = norm_h.iter().position(|h| h == "POBMAS");
        let idx_fem = norm_h.iter().position(|h| h == "POBFEM");

        let (Some(i_ent), Some(i_mun), Some(i_tot)) = (idx_ent, idx_mun, idx_tot) else {
            continue;
        };

        for rec in rdr.records().flatten() {
            if let Some(i_loc) = idx_loc {
                let loc = rec.get(i_loc).unwrap_or("").trim();
                if !loc.is_empty() && loc != "0" && loc != "0000" {
                    continue;
                }
            }

            let ent_raw = rec.get(i_ent).unwrap_or("").trim();
            let cve_ent = if ent_raw.is_empty() || ent_raw == "0" || ent_raw == "00" {
                "00".to_string()
            } else if let Ok(n) = ent_raw.parse::<u32>() {
                format!("{:02}", n)
            } else {
                ent_raw.to_string()
            };

            let mun_raw = rec.get(i_mun).unwrap_or("").trim();
            let cve_mun = if mun_raw.is_empty()
                || mun_raw == "0"
                || mun_raw == "00"
                || mun_raw == "000"
            {
                "000".to_string()
            } else if mun_raw.len() == 5 && mun_raw.starts_with(&cve_ent) {
                mun_raw[2..5].to_string()
            } else if let Ok(n) = mun_raw.parse::<u32>() {
                format!("{:03}", n)
            } else {
                mun_raw.to_string()
            };

            let cvegeo = if cve_ent == "00" {
                "00".to_string()
            } else if cve_mun == "000" {
                cve_ent
            } else {
                format!("{}{}", cve_ent, cve_mun)
            };

            let pob_tot = parsear_numero_csv(rec.get(i_tot).unwrap_or("")).unwrap_or(0.0);
            let pob_mas = idx_mas
                .and_then(|im| parsear_numero_csv(rec.get(im).unwrap_or("")))
                .unwrap_or(0.0);
            let pob_fem = idx_fem
                .and_then(|ifem| parsear_numero_csv(rec.get(ifem).unwrap_or("")))
                .unwrap_or(0.0);

            if pob_tot > 0.0 {
                mapa.insert(cvegeo, (pob_tot, pob_mas, pob_fem));
            }
        }
    }

    mapa
}

async fn obtener_iter_estado_periodo(
    db_path: &PathBuf,
    client: &reqwest::Client,
    cve_ent: &str,
    periodo: i32,
) -> MapaIterEntidad {
    let ent_key = cve_ent.trim().to_string();
    if ent_key.is_empty() || ent_key == "00" {
        return HashMap::new();
    }

    let urls = urls_iter_candidatas(&ent_key, periodo);
    if urls.is_empty() {
        return HashMap::new();
    }

    let llave = (ent_key.clone(), periodo);
    let cache = CACHE_ITER.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(mapa) = guard.get(&llave) {
            return mapa.clone();
        }
    }

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_cpv_zip");
    let _ = fs::create_dir_all(&cache_dir);
    let ruta_zip = cache_dir.join(format!("iter_{}_{}.zip", ent_key, periodo));
    let ruta_tmp = cache_dir.join(format!("iter_{}_{}.tmp", ent_key, periodo));

    let mut bytes_zip: Option<Vec<u8>> = fs::read(&ruta_zip)
        .ok()
        .filter(|b| b.len() > 128 && b.starts_with(b"PK\x03\x04"));

    if bytes_zip.is_none() {
        for url in urls {
            if let Ok(resp) = client.get(&url).send().await {
                let status = resp.status();
                let ct = resp
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_lowercase();

                if status.is_success() && !ct.contains("text/html") {
                    if let Ok(b) = resp.bytes().await {
                        let vec_b = b.to_vec();
                        if vec_b.len() > 128 && vec_b.starts_with(b"PK\x03\x04") {
                            let _ = fs::write(&ruta_zip, &vec_b);
                            bytes_zip = Some(vec_b);
                            break;
                        }
                    }
                } else if status.as_u16() == 403 {
                    if let Some(vec_b) = intentar_curl_bytes(&url, &ruta_tmp) {
                        if vec_b.len() > 128 && vec_b.starts_with(b"PK\x03\x04") {
                            let _ = fs::write(&ruta_zip, &vec_b);
                            bytes_zip = Some(vec_b);
                            break;
                        }
                    }
                }
            }
        }
    }

    let mapa = match bytes_zip {
        Some(ref b) => parsear_zip_iter(b),
        None => HashMap::new(),
    };

    if let Ok(mut guard) = cache.lock() {
        guard.insert(llave, mapa.clone());
    }

    mapa
}

// =============================================================================
// CAPA 2: PAQUETE UNIFICADO BISE 2.0 + CACHÉ EN DISCO (21 RANGOS DE EDAD)
// =============================================================================

async fn obtener_nombres_rangos_bise(
    db_path: &PathBuf,
    client: &reqwest::Client,
    token: &str,
) -> HashMap<String, String> {
    let cache = CACHE_NOMBRES_RANGOS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if guard.len() >= LISTA_IDS_RANGOS_EDAD_4.len() {
            return guard.clone();
        }
    }

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_cpv_bise");
    let _ = fs::create_dir_all(&cache_dir);
    let ruta_cl = cache_dir.join("cl_rangos_edad.json");

    let mut mapa: HashMap<String, String> = fs::read_to_string(&ruta_cl)
        .ok()
        .and_then(|txt| serde_json::from_str(&txt).ok())
        .unwrap_or_default();

    let mut hubo_cambios = false;
    for &ind_id in LISTA_IDS_RANGOS_EDAD_4 {
        if mapa.contains_key(ind_id) {
            continue;
        }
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
                                hubo_cambios = true;
                            }
                        }
                    }
                }
            }
        }
    }

    if hubo_cambios {
        if let Ok(json_txt) = serde_json::to_string_pretty(&mapa) {
            let _ = fs::write(&ruta_cl, json_txt);
        }
    }

    if !mapa.is_empty() {
        if let Ok(mut guard) = cache.lock() {
            *guard = mapa.clone();
        }
    }

    mapa
}

fn absorber_json_bise(body: &str, destino_mapa: &mut MapaBiseGeo) -> usize {
    let Ok(parsed) = serde_json::from_str::<Value>(body) else {
        return 0;
    };

    let mut cargadas = 0;
    if let Some(series_arr) = parsed.get("Series").and_then(|s| s.as_array()) {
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

            if let Some(observaciones) = serie.get("OBSERVATIONS").and_then(|o| o.as_array()) {
                let mut obs_vec = Vec::new();
                for obs in observaciones {
                    if let Some(anio) = parsear_anio_obs(obs) {
                        if anio % 10 != 5 {
                            if let Some(val) = parsear_valor_obs(obs) {
                                obs_vec.push((anio, val));
                            }
                        }
                    }
                }
                if !obs_vec.is_empty() {
                    destino_mapa.insert(ind_id, obs_vec);
                    cargadas += 1;
                }
            }
        }
    }

    cargadas
}

async fn consultar_lote_bise_raw(
    client: &reqwest::Client,
    ids: &[&str],
    geo_bise: &str,
    token: &str,
    ruta_tmp: &PathBuf,
    destino_mapa: &mut MapaBiseGeo,
) -> Result<usize, String> {
    let ids_csv = ids.join(",");
    for solo_reciente in ["false", "true"] {
        let url = format!(
            "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
            ids_csv, geo_bise, solo_reciente, token
        );

        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Error de conexión BISE en {}: {}", geo_bise, e))?;

        let code = resp.status().as_u16();
        if code == 401 || code == 403 {
            if let Some(bytes_curl) = intentar_curl_bytes(&url, ruta_tmp) {
                let txt = decodificar_texto_inegi(&bytes_curl);
                let n = absorber_json_bise(&txt, destino_mapa);
                if n > 0 {
                    return Ok(n);
                }
            }
            if code == 401 {
                return Err("Token BISE inválido o no autorizado (HTTP 401).".into());
            }
            continue;
        }
        if resp.status().is_server_error() {
            return Err(format!(
                "Error del servidor INEGI (HTTP {}) en {}",
                code, geo_bise
            ));
        }

        if resp.status().is_success() {
            let body = resp.text().await.map_err(|e| e.to_string())?;
            let n = absorber_json_bise(&body, destino_mapa);
            if n > 0 {
                return Ok(n);
            }
        }
    }
    Ok(0)
}

async fn obtener_paquete_bise_geo(
    db_path: &PathBuf,
    client: &reqwest::Client,
    cvegeo: &str,
    token: &str,
) -> Result<MapaBiseGeo, String> {
    let llave = cvegeo.trim().to_string();
    let cache = CACHE_BISE_GEO.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(mapa) = guard.get(&llave) {
            return Ok(mapa.clone());
        }
    }

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_cpv_bise");
    let _ = fs::create_dir_all(&cache_dir);
    let ruta_json = cache_dir.join(format!("geo_{}.json", llave));
    let ruta_tmp = cache_dir.join(format!("geo_{}.tmp", llave));

    if let Ok(txt) = fs::read_to_string(&ruta_json) {
        if let Ok(mapa_disco) = serde_json::from_str::<MapaBiseGeo>(&txt) {
            if mapa_disco.len() >= LISTA_IDS_RANGOS_EDAD_4.len() {
                if let Ok(mut guard) = cache.lock() {
                    guard.insert(llave, mapa_disco.clone());
                }
                return Ok(mapa_disco);
            }
        }
    }

    let geo_bise = normalizar_geo_bise(&llave);
    let mut todos_ids: Vec<&str> =
        Vec::with_capacity(IDS_BASE_CPV.len() + LISTA_IDS_RANGOS_EDAD_4.len());
    todos_ids.extend_from_slice(IDS_BASE_CPV);
    todos_ids.extend_from_slice(LISTA_IDS_RANGOS_EDAD_4);

    let mut mapa: MapaBiseGeo = HashMap::new();

    for chunk in todos_ids.chunks(12) {
        let _ = consultar_lote_bise_raw(client, chunk, geo_bise, token, &ruta_tmp, &mut mapa).await?;
    }

    for &ind_id in &todos_ids {
        if mapa.contains_key(ind_id) {
            continue;
        }
        let _ = consultar_lote_bise_raw(client, &[ind_id], geo_bise, token, &ruta_tmp, &mut mapa).await;
    }

    if !mapa.is_empty() {
        if let Ok(json_txt) = serde_json::to_string(&mapa) {
            let _ = fs::write(&ruta_json, json_txt);
        }
        if let Ok(mut guard) = cache.lock() {
            guard.insert(llave, mapa.clone());
        }
    }

    Ok(mapa)
}

// =============================================================================
// PRECARGA Y DESCARGA EN LOTE POR DESTINO (USADO POR lib.rs)
// =============================================================================

/// Precarga una sola vez por solicitud:
/// 1) Los paquetes ZIP ITER estatales para los años disponibles (2010/2020) si se pidieron totales base.
/// 2) El catálogo oficial de nombres CL_INDICATOR si se pidieron rangos de edad.
pub async fn precargar_cpv_para_solicitud(
    db_path: &PathBuf,
    solicitud: &SolicitudDescargaCPV,
) -> Result<(), String> {
    let client = construir_cliente_cpv()?;

    let pide_base = solicitud
        .indicadores
        .iter()
        .any(|i| IDS_BASE_CPV.contains(&i.id.as_str()));

    if pide_base {
        let mut entidades_unicas: Vec<String> = solicitud
            .destinos
            .iter()
            .map(|d| d.cve_ent.trim().to_string())
            .filter(|e| !e.is_empty() && e != "00")
            .collect();
        entidades_unicas.sort();
        entidades_unicas.dedup();

        for ent in &entidades_unicas {
            for &per in &solicitud.periodos_filtro {
                let _ = obtener_iter_estado_periodo(db_path, &client, ent, per).await;
            }
        }
    }

    let pide_rangos = solicitud
        .indicadores
        .iter()
        .any(|i| i.id == "RANGOS_EDAD_4" || i.id.starts_with("RANGOS_EDAD_4:"));

    if pide_rangos {
        let token = obtener_token_inegi(db_path)?;
        let _ = obtener_nombres_rangos_bise(db_path, &client, &token).await;
    }

    Ok(())
}

/// Descarga en un solo lote TODOS los indicadores solicitados para un destino (estado o municipio),
/// aplicando filtrado estricto sobre indicadores base, rangos quinquenales individuales y periodos.
pub async fn descargar_lote_cpv_por_destino(
    db_path: &PathBuf,
    destino: &DestinoGeo,
    indicadores: &[IndicadorMetaCPV],
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroCPV>, String> {
    if indicadores.is_empty() || periodos_filtro.is_empty() {
        return Ok(Vec::new());
    }

    let client = construir_cliente_cpv()?;
    let periodos_set: HashSet<i32> = periodos_filtro.iter().copied().collect();
    let mut salida_mapa: HashMap<(String, i32), RegistroCPV> = HashMap::new();

    // Clasificar los indicadores pedidos
    let mut base_pedidos: Vec<&IndicadorMetaCPV> = Vec::new();
    let mut rangos_pedidos: Vec<(String, String)> = Vec::new();
    let mut otros_pedidos: Vec<&IndicadorMetaCPV> = Vec::new();

    for ind in indicadores {
        let id = ind.id.trim();
        if IDS_BASE_CPV.contains(&id) {
            base_pedidos.push(ind);
        } else if id == "RANGOS_EDAD_4" {
            for &r_id in LISTA_IDS_RANGOS_EDAD_4 {
                rangos_pedidos.push((r_id.to_string(), format!("Rango de edad ({})", r_id)));
            }
        } else if let Some(r_id) = id.strip_prefix("RANGOS_EDAD_4:") {
            if !r_id.trim().is_empty() {
                rangos_pedidos.push((r_id.trim().to_string(), ind.descripcion.clone()));
            }
        } else if !id.is_empty() {
            otros_pedidos.push(ind);
        }
    }

    // Deduplicar rangos pedidos manteniendo el orden
    let mut vistos_r = HashSet::new();
    rangos_pedidos.retain(|(id, _)| vistos_r.insert(id.clone()));

    // 1. Resolver indicadores base desde el paquete masivo ITER en caché
    let mut base_faltantes: Vec<(&IndicadorMetaCPV, HashSet<i32>)> = Vec::new();
    for ind in &base_pedidos {
        let mut faltan = HashSet::new();
        for &per in &periodos_set {
            let mapa_iter =
                obtener_iter_estado_periodo(db_path, &client, &destino.cve_ent, per).await;
            if let Some(&(pob_tot, pob_mas, pob_fem)) = mapa_iter.get(&destino.cvegeo) {
                let val = match ind.id.as_str() {
                    "1002000001" => pob_tot,
                    "1002000002" => pob_mas,
                    "1002000003" => pob_fem,
                    _ => 0.0,
                };
                if val > 0.0 {
                    salida_mapa.insert(
                        (ind.id.clone(), per),
                        RegistroCPV {
                            cvegeo: destino.cvegeo.clone(),
                            cve_ent: destino.cve_ent.clone(),
                            cve_mun: destino.cve_mun.clone(),
                            nomgeo: destino.nomgeo.clone(),
                            indicador_id: ind.id.clone(),
                            indicador_nombre: ind.descripcion.clone(),
                            periodo: per,
                            valor: val,
                        },
                    );
                    continue;
                }
            }
            faltan.insert(per);
        }
        if !faltan.is_empty() {
            base_faltantes.push((*ind, faltan));
        }
    }

    // 2. Consultar BISE 2.0 (caché por municipio) únicamente si hay rangos pedidos o periodos base faltantes
    if !base_faltantes.is_empty() || !rangos_pedidos.is_empty() {
        let token = obtener_token_inegi(db_path)?;
        let mapa_bise =
            obtener_paquete_bise_geo(db_path, &client, &destino.cvegeo, &token).await?;

        for (ind, faltan) in base_faltantes {
            if let Some(serie) = mapa_bise.get(&ind.id) {
                for &(anio, val) in serie {
                    if faltan.contains(&anio) {
                        salida_mapa.insert(
                            (ind.id.clone(), anio),
                            RegistroCPV {
                                cvegeo: destino.cvegeo.clone(),
                                cve_ent: destino.cve_ent.clone(),
                                cve_mun: destino.cve_mun.clone(),
                                nomgeo: destino.nomgeo.clone(),
                                indicador_id: ind.id.clone(),
                                indicador_nombre: ind.descripcion.clone(),
                                periodo: anio,
                                valor: val,
                            },
                        );
                    }
                }
            }
        }

        if !rangos_pedidos.is_empty() {
            let nombres_oficiales = obtener_nombres_rangos_bise(db_path, &client, &token).await;
            for (r_id, fallback_desc) in &rangos_pedidos {
                let Some(serie) = mapa_bise.get(r_id) else {
                    continue;
                };
                let nombre_rango = nombres_oficiales
                    .get(r_id)
                    .cloned()
                    .unwrap_or_else(|| fallback_desc.clone());
                let id_compuesto = format!("RANGOS_EDAD_4:{}", r_id);

                for &(anio, val) in serie {
                    if periodos_set.contains(&anio) {
                        salida_mapa.insert(
                            (id_compuesto.clone(), anio),
                            RegistroCPV {
                                cvegeo: destino.cvegeo.clone(),
                                cve_ent: destino.cve_ent.clone(),
                                cve_mun: destino.cve_mun.clone(),
                                nomgeo: destino.nomgeo.clone(),
                                indicador_id: id_compuesto.clone(),
                                indicador_nombre: nombre_rango.clone(),
                                periodo: anio,
                                valor: val,
                            },
                        );
                    }
                }
            }
        }
    }

    // 3. Otros indicadores individuales personalizados
    if !otros_pedidos.is_empty() {
        let token = obtener_token_inegi(db_path)?;
        let geo_bise = normalizar_geo_bise(&destino.cvegeo);
        let cache_dir = db_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("cache_cpv_bise");
        let _ = fs::create_dir_all(&cache_dir);

        for ind in otros_pedidos {
            let ruta_tmp = cache_dir.join(format!("ind_{}_{}.tmp", destino.cvegeo, ind.id));
            let mut mapa_ind: MapaBiseGeo = HashMap::new();
            let _ = consultar_lote_bise_raw(
                &client,
                &[ind.id.as_str()],
                geo_bise,
                &token,
                &ruta_tmp,
                &mut mapa_ind,
            )
            .await?;

            if let Some(serie) = mapa_ind.get(&ind.id) {
                for &(anio, val) in serie {
                    if periodos_set.contains(&anio) {
                        salida_mapa.insert(
                            (ind.id.clone(), anio),
                            RegistroCPV {
                                cvegeo: destino.cvegeo.clone(),
                                cve_ent: destino.cve_ent.clone(),
                                cve_mun: destino.cve_mun.clone(),
                                nomgeo: destino.nomgeo.clone(),
                                indicador_id: ind.id.clone(),
                                indicador_nombre: ind.descripcion.clone(),
                                periodo: anio,
                                valor: val,
                            },
                        );
                    }
                }
            }
        }
    }

    Ok(salida_mapa.into_values().collect())
}