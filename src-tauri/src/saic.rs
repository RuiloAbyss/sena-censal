use crate::db::{guardar_catalogo_scian_db, DestinoGeo, ItemCatalogoScian, RegistroSAIC};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, REFERER};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::process::Command;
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
struct FilaDatosAbiertos {
    cvegeo: String,
    cve_ent: String,
    cve_mun: String,
    codigo_scian: String,
    periodo: i32,
    unidades_economicas: f64,
    personal_ocupado: f64,
    es_confidencial: bool,
}

#[derive(Debug, Clone)]
struct PaqueteEstadoSAIC {
    por_cvegeo: HashMap<String, Vec<FilaDatosAbiertos>>,
    catalogo_nombres: BTreeMap<String, String>,
    periodos_disponibles: Vec<i32>,
}

/// Caché en memoria separada por (cve_ent, anio_paquete)
static CACHE_PAQUETES_ESTADO: OnceLock<Mutex<HashMap<(String, i32), PaqueteEstadoSAIC>>> =
    OnceLock::new();

const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn es_codigo_31_33(codigo: &str) -> bool {
    let c = codigo.trim();
    if c == "31-33" {
        return true;
    }
    c.len() >= 2
        && c.len() <= 6
        && c.chars().all(|ch| ch.is_ascii_digit())
        && (c.starts_with("31") || c.starts_with("32") || c.starts_with("33"))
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

fn abreviaturas_entidad(cve_ent: &str) -> &'static [&'static str] {
    match cve_ent.trim() {
        "00" => &["nal", "eum", "00"],
        "01" => &["ags", "01"],
        "02" => &["bc", "02"],
        "03" => &["bcs", "03"],
        "04" => &["camp", "cam", "04"],
        "05" => &["coah", "coa", "05"],
        "06" => &["col", "06"],
        "07" => &["chis", "chp", "07"],
        "08" => &["chih", "chi", "08"],
        "09" => &["cdmx", "df", "09"],
        "10" => &["dgo", "dur", "10"],
        "11" => &["gto", "gua", "11"],
        "12" => &["gro", "gue", "12"],
        "13" => &["hgo", "hid", "13"],
        "14" => &["jal", "14"],
        "15" => &["mex", "15"],
        "16" => &["mich", "mic", "16"],
        "17" => &["mor", "17"],
        "18" => &["nay", "18"],
        "19" => &["nl", "nle", "19"],
        "20" => &["oax", "20"],
        "21" => &["pue", "21"],
        "22" => &["qro", "que", "22"],
        "23" => &["qroo", "roo", "23"],
        "24" => &["slp", "24"],
        "25" => &["sin", "25"],
        "26" => &["son", "26"],
        "27" => &["tab", "27"],
        "28" => &["tamps", "tam", "28"],
        "29" => &["tlax", "tla", "29"],
        "30" => &["ver", "30"],
        "31" => &["yuc", "31"],
        "32" => &["zac", "32"],
        _ => &["ags", "01"],
    }
}

fn normalizar_anio_censal(anio: i32) -> i32 {
    match anio {
        2003 => 2004,
        2008 => 2009,
        2013 => 2014,
        2018 => 2019,
        2023 => 2024,
        otro => otro,
    }
}

fn inferir_anio_de_nombre(nombre: &str) -> i32 {
    let low = nombre.to_lowercase();
    if low.contains("2024") || low.contains("ce24") {
        2024
    } else if low.contains("2019") || low.contains("ce19") {
        2019
    } else if low.contains("2014") || low.contains("ce14") {
        2014
    } else if low.contains("2009") || low.contains("ce09") {
        2009
    } else if low.contains("2004") || low.contains("ce04") {
        2004
    } else {
        2019
    }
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

fn parsear_celda_saic(raw: &str) -> (f64, bool, bool) {
    let limpio = raw.trim().replace(',', "");
    if limpio.is_empty() {
        return (0.0, false, true);
    }
    if limpio == "*"
        || limpio.eq_ignore_ascii_case("C")
        || limpio.eq_ignore_ascii_case("N/D")
        || limpio.eq_ignore_ascii_case("NA")
    {
        return (0.0, true, false);
    }
    match limpio.parse::<f64>() {
        Ok(v) => (v, false, false),
        Err(_) => (0.0, false, true),
    }
}

fn construir_cliente_inegi() -> Result<reqwest::Client, String> {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers.insert(
        ACCEPT_LANGUAGE,
        HeaderValue::from_static("es-MX,es;q=0.9,en;q=0.8"),
    );
    headers.insert(
        REFERER,
        HeaderValue::from_static("https://www.inegi.org.mx/programas/ce/2019/"),
    );

    reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent(CHROME_UA)
        .default_headers(headers)
        .build()
        .map_err(|e| format!("Error inicializando cliente HTTP: {}", e))
}

fn construir_urls_candidatas_anio(cve_ent: &str, anio_paquete: i32) -> Vec<String> {
    let tags = abreviaturas_entidad(cve_ent);
    let mut urls = Vec::new();
    for tag in tags {
        urls.push(format!(
            "https://www.inegi.org.mx/contenidos/programas/ce/{}/Datosabiertos/ce{}_{}_csv.zip",
            anio_paquete, anio_paquete, tag
        ));
        urls.push(format!(
            "https://www.inegi.org.mx/contenidos/programas/ce/{}/datosabiertos/ce{}_{}_csv.zip",
            anio_paquete, anio_paquete, tag
        ));
        urls.push(format!(
            "https://www.inegi.org.mx/contenidos/programas/ce/{}/Datosabiertos/ce{}_{}.zip",
            anio_paquete, anio_paquete, tag
        ));
    }
    urls
}

fn extraer_links_zip_de_html(html: &str, tags: &[&str]) -> Vec<String> {
    let mut encontrados = Vec::new();
    for segmento in html.split(|c| c == '"' || c == '\'') {
        let s = segmento.trim();
        let low = s.to_lowercase();
        if !low.ends_with(".zip") {
            continue;
        }
        if !low.contains("datosabiertos") && !low.contains("ce20") {
            continue;
        }
        let coincide = tags.iter().any(|t| {
            let p1 = format!("_{}_", t);
            let p2 = format!("_{}.zip", t);
            low.contains(&p1) || low.ends_with(&p2)
        });
        if !coincide {
            continue;
        }
        let url_completa = if low.starts_with("http://") || low.starts_with("https://") {
            s.to_string()
        } else if s.starts_with('/') {
            format!("https://www.inegi.org.mx{}", s)
        } else {
            continue;
        };
        if !encontrados.contains(&url_completa) {
            encontrados.push(url_completa);
        }
    }
    encontrados
}

fn intentar_curl_zip(url: &str, ruta_tmp: &PathBuf) -> Option<Vec<u8>> {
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
            "Referer: https://www.inegi.org.mx/programas/ce/2019/",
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
    if bytes.len() > 128 && bytes.starts_with(b"PK\x03\x04") {
        Some(bytes)
    } else {
        let _ = fs::remove_file(ruta_tmp);
        None
    }
}

async fn intentar_descarga_url(
    client: &reqwest::Client,
    url: &str,
    ruta_tmp: &PathBuf,
    diagnostico: &mut Vec<String>,
) -> Option<Vec<u8>> {
    match client.get(url).send().await {
        Ok(resp) => {
            let status = resp.status();
            let ct = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_lowercase();

            if status.is_success() && !ct.contains("text/html") {
                if let Ok(bytes) = resp.bytes().await {
                    let vec_bytes = bytes.to_vec();
                    if vec_bytes.len() > 128 && vec_bytes.starts_with(b"PK\x03\x04") {
                        return Some(vec_bytes);
                    }
                }
                diagnostico.push(format!("{} -> contenido no ZIP", url));
            } else if status.as_u16() == 403 {
                if let Some(bytes_curl) = intentar_curl_zip(url, ruta_tmp) {
                    return Some(bytes_curl);
                }
                diagnostico.push(format!("HTTP 403 en {}", url));
            } else {
                diagnostico.push(format!("HTTP {} en {}", status.as_u16(), url));
            }
        }
        Err(e) => {
            diagnostico.push(format!("Error de red ({}) en {}", e, url));
        }
    }
    None
}

/// Descarga el ZIP de Datos Abiertos del año exacto (2024 o 2019) para una entidad
/// y lo almacena en caché como `ce_{anio}_{ent}.zip` para no mezclar versiones.
async fn obtener_bytes_zip_entidad(
    db_path: &PathBuf,
    cve_ent: &str,
    anio_objetivo: i32,
) -> Result<(Vec<u8>, i32), String> {
    let ent_limpia = if cve_ent.trim().is_empty() {
        "01"
    } else {
        cve_ent.trim()
    };

    let anios_intento = if anio_objetivo >= 2024 {
        vec![2024, 2019]
    } else {
        vec![2019, 2024]
    };

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_saic_zip");
    let _ = fs::create_dir_all(&cache_dir);

    // 1. Revisar primero si el año exacto pedido ya está en caché en disco
    let anio_principal = anios_intento[0];
    let ruta_exacta = cache_dir.join(format!("ce_{}_{}.zip", anio_principal, ent_limpia));
    if let Ok(bytes_locales) = fs::read(&ruta_exacta) {
        if bytes_locales.len() > 128 && bytes_locales.starts_with(b"PK\x03\x04") {
            return Ok((bytes_locales, anio_principal));
        }
    }

    let client = construir_cliente_inegi()?;
    let mut diagnostico = Vec::new();

    for anio in anios_intento {
        let ruta_zip = cache_dir.join(format!("ce_{}_{}.zip", anio, ent_limpia));
        let ruta_tmp = cache_dir.join(format!("ce_{}_{}.tmp", anio, ent_limpia));

        if let Ok(bytes_locales) = fs::read(&ruta_zip) {
            if bytes_locales.len() > 128 && bytes_locales.starts_with(b"PK\x03\x04") {
                return Ok((bytes_locales, anio));
            }
        }

        for url in construir_urls_candidatas_anio(ent_limpia, anio) {
            if let Some(vec_bytes) =
                intentar_descarga_url(&client, &url, &ruta_tmp, &mut diagnostico).await
            {
                let _ = fs::write(&ruta_zip, &vec_bytes);
                let _ = fs::remove_file(&ruta_tmp);
                return Ok((vec_bytes, anio));
            }
        }

        let pagina = format!("https://www.inegi.org.mx/programas/ce/{}/", anio);
        let tags = abreviaturas_entidad(ent_limpia);
        if let Ok(resp) = client.get(&pagina).send().await {
            if resp.status().is_success() {
                if let Ok(html) = resp.text().await {
                    for url_zip in extraer_links_zip_de_html(&html, tags) {
                        if let Some(vec_bytes) =
                            intentar_descarga_url(&client, &url_zip, &ruta_tmp, &mut diagnostico)
                                .await
                        {
                            let _ = fs::write(&ruta_zip, &vec_bytes);
                            let _ = fs::remove_file(&ruta_tmp);
                            return Ok((vec_bytes, anio));
                        }
                    }
                }
            }
        }
    }

    let muestra = diagnostico
        .iter()
        .take(3)
        .cloned()
        .collect::<Vec<_>>()
        .join(" | ");

    Err(format!(
        "No se pudo descargar el paquete ZIP SAIC para la entidad '{}'. Diagnóstico: {}",
        ent_limpia, muestra
    ))
}

fn parsear_zip_datos_abiertos(bytes_zip: &[u8]) -> Result<PaqueteEstadoSAIC, String> {
    let cursor = Cursor::new(bytes_zip);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| format!("El archivo descargado del INEGI no es un ZIP válido: {}", e))?;

    let mut catalogo_nombres: BTreeMap<String, String> = BTreeMap::new();
    let mut mapa_dedup: HashMap<(String, String, i32), FilaDatosAbiertos> = HashMap::new();
    let mut periodos_set: HashSet<i32> = HashSet::new();

    // 1. Leer catálogos oficiales dentro del ZIP (catalogos/*.csv o tc_*.csv)
    for i in 0..archive.len() {
        let Ok(mut file) = archive.by_index(i) else {
            continue;
        };
        let nombre = file.name().replace('\\', "/").to_lowercase();
        if !nombre.ends_with(".csv") || (!nombre.contains("catalogo") && !nombre.contains("tc_")) {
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

        let idx_cod = norm_h.iter().position(|h| {
            h == "CODIGO"
                || h == "CODIGO_SCIAN"
                || h == "CLAVE"
                || h == "SCIAN"
                || h == "ACTIVIDAD_ECONOMICA"
        });
        let idx_desc = norm_h.iter().position(|h| {
            h.contains("DESC")
                || h.contains("NOMBRE")
                || h == "ACTIVIDAD"
                || h == "TITULO"
                || h == "ETIQUETA"
        });

        let (Some(ic), Some(id)) = (idx_cod, idx_desc) else {
            continue;
        };

        for rec in rdr.records().flatten() {
            let cod = rec.get(ic).unwrap_or("").trim();
            let desc = rec.get(id).unwrap_or("").trim();
            if es_codigo_31_33(cod) && !desc.is_empty() {
                catalogo_nombres.insert(cod.to_string(), desc.to_string());
            }
        }
    }

    // 2. Leer únicamente la tabla principal de conjunto_de_datos (excluyendo tablas auxiliares)
    for i in 0..archive.len() {
        let Ok(mut file) = archive.by_index(i) else {
            continue;
        };
        let nombre = file.name().replace('\\', "/").to_lowercase();
        if !nombre.ends_with(".csv")
            || nombre.contains("catalogo")
            || nombre.contains("tc_")
            || nombre.contains("diccionario")
            || nombre.contains("metadato")
            || nombre.contains("estratos")
            || nombre.contains("ageb")
            || nombre.contains("manzana")
        {
            continue;
        }

        let mut buf = Vec::new();
        if file.read_to_end(&mut buf).is_err() {
            continue;
        }
        let texto = decodificar_texto_inegi(&buf);
        let anio_default = inferir_anio_de_nombre(&nombre);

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
            .position(|h| h == "MUNICIPIO" || h == "CVE_MUN");
        let idx_loc = norm_h
            .iter()
            .position(|h| h == "LOCALIDAD" || h == "CVE_LOC");
        let idx_ageb = norm_h.iter().position(|h| h == "AGEB" || h == "CVE_AGEB");
        let idx_cod = norm_h
            .iter()
            .position(|h| h == "CODIGO" || h == "SCIAN" || h == "CODIGO_SCIAN");
        let idx_estrato = norm_h
            .iter()
            .position(|h| h == "ID_ESTRATO" || h == "ESTRATO");
        let idx_anio = norm_h.iter().position(|h| {
            h == "ANIO_CENSAL"
                || h == "ANO_CENSAL"
                || h == "ANIO"
                || h == "ANO"
                || h == "PERIODO"
                || h == "A_O"
        });
        let idx_ue = norm_h
            .iter()
            .position(|h| h == "UE" || h == "UNIDADES_ECONOMICAS");
        let idx_po = norm_h
            .iter()
            .position(|h| h == "H001A" || h == "PERSONAL_OCUPADO");

        let (Some(i_ent), Some(i_cod)) = (idx_ent, idx_cod) else {
            continue;
        };
        if idx_ue.is_none() && idx_po.is_none() {
            continue;
        }

        for rec in rdr.records().flatten() {
            let cod = rec.get(i_cod).unwrap_or("").trim();
            if !es_codigo_31_33(cod) {
                continue;
            }

            if let Some(i_est) = idx_estrato {
                let est = rec.get(i_est).unwrap_or("").trim();
                if !est.is_empty() && est != "0" && est != "00" && !est.eq_ignore_ascii_case("total")
                {
                    continue;
                }
            }

            if let Some(i_loc) = idx_loc {
                let loc = rec.get(i_loc).unwrap_or("").trim();
                if !loc.is_empty() && loc != "0" && loc != "0000" {
                    continue;
                }
            }

            if let Some(i_ageb) = idx_ageb {
                let ageb = rec.get(i_ageb).unwrap_or("").trim();
                if !ageb.is_empty() && ageb != "0" && ageb != "0000" {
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

            let mun_raw = idx_mun.and_then(|im| rec.get(im)).unwrap_or("").trim();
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
                cve_ent.clone()
            } else {
                format!("{}{}", cve_ent, cve_mun)
            };

            let anio_raw = idx_anio
                .and_then(|ia| rec.get(ia))
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or(anio_default);
            let periodo = normalizar_anio_censal(anio_raw);
            periodos_set.insert(periodo);

            let ue_raw = idx_ue.and_then(|iu| rec.get(iu)).unwrap_or("");
            let po_raw = idx_po.and_then(|ip| rec.get(ip)).unwrap_or("");

            let (ue, ue_conf, _) = parsear_celda_saic(ue_raw);
            let (po, po_conf, po_vacio) = parsear_celda_saic(po_raw);
            let es_confidencial = ue_conf || po_conf || (ue > 0.0 && po_vacio);

            catalogo_nombres
                .entry(cod.to_string())
                .or_insert_with(|| format!("Actividad SCIAN {}", cod));

            let fila = FilaDatosAbiertos {
                cvegeo: cvegeo.clone(),
                cve_ent,
                cve_mun,
                codigo_scian: cod.to_string(),
                periodo,
                unidades_economicas: ue,
                personal_ocupado: po,
                es_confidencial,
            };

            let llave = (cvegeo, cod.to_string(), periodo);
            mapa_dedup
                .entry(llave)
                .and_modify(|prev| {
                    if fila.unidades_economicas > prev.unidades_economicas
                        || fila.personal_ocupado > prev.personal_ocupado
                    {
                        *prev = fila.clone();
                    }
                })
                .or_insert(fila);
        }
    }

    if mapa_dedup.is_empty() {
        return Err(
            "El ZIP se descargó, pero no se encontraron filas del sector 31-33 en conjunto_de_datos/*.csv."
                .into(),
        );
    }

    let mut por_cvegeo: HashMap<String, Vec<FilaDatosAbiertos>> = HashMap::new();
    for fila in mapa_dedup.into_values() {
        por_cvegeo
            .entry(fila.cvegeo.clone())
            .or_default()
            .push(fila);
    }

    let mut periodos_disponibles: Vec<i32> = periodos_set.into_iter().collect();
    periodos_disponibles.sort();

    Ok(PaqueteEstadoSAIC {
        por_cvegeo,
        catalogo_nombres,
        periodos_disponibles,
    })
}

async fn obtener_paquete_estado(
    db_path: &PathBuf,
    cve_ent: &str,
    anio_objetivo: i32,
) -> Result<PaqueteEstadoSAIC, String> {
    let ent_key = if cve_ent.trim().is_empty() {
        "01".to_string()
    } else {
        cve_ent.trim().to_string()
    };
    let anio_norm = if anio_objetivo >= 2024 { 2024 } else { 2019 };

    let cache = CACHE_PAQUETES_ESTADO.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(paq) = guard.get(&(ent_key.clone(), anio_norm)) {
            return Ok(paq.clone());
        }
    }

    let (bytes, anio_real) = obtener_bytes_zip_entidad(db_path, &ent_key, anio_norm).await?;
    let paquete = parsear_zip_datos_abiertos(&bytes)?;

    // Guardar en cat_scian únicamente los periodos realmente presentes en el paquete descargado
    let mut items_cat = Vec::new();
    for &per in &paquete.periodos_disponibles {
        for (cod, desc) in &paquete.catalogo_nombres {
            let (nivel, padre) = deducir_jerarquia_scian(cod);
            items_cat.push(ItemCatalogoScian {
                periodo: per,
                codigo_scian: cod.clone(),
                codigo_padre: padre,
                descripcion_scian: desc.clone(),
                nivel,
                indicador_id: "SAIC_DA_UE_H001A".to_string(),
            });
        }
    }
    let _ = guardar_catalogo_scian_db(db_path, &items_cat);

    if let Ok(mut guard) = cache.lock() {
        guard.insert((ent_key.clone(), anio_real), paquete.clone());
        guard.insert((ent_key, anio_norm), paquete.clone());
    }

    Ok(paquete)
}

/// Descarga el catálogo oficial del sector 31-33 (2 a 6 dígitos) para el periodo solicitado
pub async fn descargar_catalogo_scian_api_por_periodo(
    db_path: &PathBuf,
    periodo: i32,
) -> Result<Vec<ItemCatalogoScian>, String> {
    let paquete = obtener_paquete_estado(db_path, "01", periodo).await?;

    let mut items = Vec::new();
    for (cod, desc) in &paquete.catalogo_nombres {
        let (nivel, padre) = deducir_jerarquia_scian(cod);
        items.push(ItemCatalogoScian {
            periodo,
            codigo_scian: cod.clone(),
            codigo_padre: padre,
            descripcion_scian: desc.clone(),
            nivel,
            indicador_id: "SAIC_DA_UE_H001A".to_string(),
        });
    }

    if items.is_empty() {
        return Err(format!(
            "No se encontraron claves 31-33 en el catálogo de Datos Abiertos para {}.",
            periodo
        ));
    }

    Ok(items)
}

/// Descarga con FILTRADO ESTRICTO: únicamente inserta las claves exactas marcadas en `actividades`
/// y únicamente para los años exactos marcados en `periodos_filtro`.
pub async fn descargar_lote_saic_por_destino(
    db_path: &PathBuf,
    destino: &DestinoGeo,
    actividades: &[ItemCatalogoScian],
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroSAIC>, String> {
    let claves_exactas: HashSet<String> = actividades
        .iter()
        .map(|a| a.codigo_scian.trim().to_string())
        .filter(|c| es_codigo_31_33(c))
        .collect();

    if claves_exactas.is_empty() || periodos_filtro.is_empty() {
        return Ok(Vec::new());
    }

    let periodos_set: HashSet<i32> = periodos_filtro.iter().copied().collect();
    let periodo_pref = periodos_filtro.iter().copied().max().unwrap_or(2019);

    let paquete = obtener_paquete_estado(db_path, &destino.cve_ent, periodo_pref).await?;
    let mut salida_mapa: HashMap<(String, i32), RegistroSAIC> = HashMap::new();

    if let Some(filas_geo) = paquete.por_cvegeo.get(&destino.cvegeo) {
        for f in filas_geo {
            if !periodos_set.contains(&f.periodo) {
                continue;
            }
            if !claves_exactas.contains(&f.codigo_scian) {
                continue;
            }

            let descripcion = paquete
                .catalogo_nombres
                .get(&f.codigo_scian)
                .cloned()
                .unwrap_or_else(|| format!("Actividad SCIAN {}", f.codigo_scian));

            let valor_principal = if f.personal_ocupado > 0.0 {
                f.personal_ocupado
            } else {
                f.unidades_economicas
            };

            salida_mapa.insert(
                (f.codigo_scian.clone(), f.periodo),
                RegistroSAIC {
                    cvegeo: destino.cvegeo.clone(),
                    cve_ent: f.cve_ent.clone(),
                    cve_mun: f.cve_mun.clone(),
                    nomgeo: destino.nomgeo.clone(),
                    indicador_id: "SAIC_DA_UE_H001A".to_string(),
                    codigo_scian: f.codigo_scian.clone(),
                    descripcion_scian: descripcion,
                    periodo: f.periodo,
                    valor: valor_principal,
                    unidades_economicas: f.unidades_economicas,
                    personal_ocupado: f.personal_ocupado,
                    es_confidencial: f.es_confidencial,
                },
            );
        }
    }

    Ok(salida_mapa.into_values().collect())
}