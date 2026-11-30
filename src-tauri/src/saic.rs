use crate::db::{guardar_catalogo_scian_db, ItemCatalogoScian, RegistroSAIC};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, REFERER};
use rusqlite::{params, Connection};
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
    pub cve_ent: String,
    pub nom_ent: String,
    pub periodos: Vec<i32>,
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
    filas: Vec<FilaDatosAbiertos>,
    catalogo_nombres: BTreeMap<String, String>,
    periodos_disponibles: Vec<i32>,
}

static DICCIONARIO_SCIAN_MAESTRO: OnceLock<Mutex<BTreeMap<String, String>>> = OnceLock::new();

const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn normalizar_codigo_scian(codigo: &str) -> String {
    codigo.trim().replace('–', "-").replace('—', "-")
}

pub fn es_codigo_31_33(codigo: &str) -> bool {
    let c = normalizar_codigo_scian(codigo);
    if c == "31-33" {
        return true;
    }
    c.len() >= 2
        && c.len() <= 6
        && c.chars().all(|ch| ch.is_ascii_digit())
        && (c.starts_with("31") || c.starts_with("32") || c.starts_with("33"))
}

pub fn deducir_jerarquia_scian(codigo: &str) -> (u8, String) {
    let limpio = normalizar_codigo_scian(codigo);
    if limpio == "31-33" || limpio.len() <= 2 {
        return (2, String::new());
    }
    let len = limpio.len();
    if len == 3 {
        return (3, "31-33".to_string());
    }
    if (4..=6).contains(&len) {
        return (len as u8, limpio[0..len - 1].to_string());
    }
    (2, String::new())
}

fn abreviaturas_entidad(cve_ent: &str) -> &'static [&'static str] {
    match cve_ent.trim() {
        "00" => &["nac", "nal", "eum", "nacional", "00"],
        "01" => &["ags", "01"],
        "02" => &["bc", "bcn", "02"],
        "03" => &["bcs", "03"],
        "04" => &["camp", "cam", "04"],
        "05" => &["coah", "coa", "05"],
        "06" => &["col", "06"],
        "07" => &["chis", "chs", "chp", "07"],
        "08" => &["chih", "chi", "08"],
        "09" => &["cdmx", "df", "cmx", "09"],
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
        "23" => &["qroo", "qr", "roo", "23"],
        "24" => &["slp", "24"],
        "25" => &["sin", "25"],
        "26" => &["son", "26"],
        "27" => &["tab", "27"],
        "28" => &["tamps", "tam", "tms", "28"],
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

fn inferir_anio_de_nombre(nombre: &str, anio_esperado: i32) -> i32 {
    let low = nombre.to_lowercase();
    if low.contains("2024") || low.contains("ce24") || low.contains("2023") {
        2024
    } else if low.contains("2019") || low.contains("ce19") || low.contains("2018") {
        2019
    } else if low.contains("2014") || low.contains("ce14") || low.contains("2013") {
        2014
    } else if low.contains("2009") || low.contains("ce09") || low.contains("2008") {
        2009
    } else if low.contains("2004") || low.contains("ce04") || low.contains("2003") {
        2004
    } else {
        anio_esperado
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
        .trim_start_matches('\u{FEFF}')
        .trim_matches('"')
        .to_uppercase()
        .replace("Ã‘", "N")
        .replace('Á', "A")
        .replace('É', "E")
        .replace('Í', "I")
        .replace('Ó', "O")
        .replace('Ú', "U")
        .replace('Ñ', "N")
        .replace(' ', "_")
}

fn detectar_delimitador_csv(texto: &str) -> u8 {
    let primera_linea = texto.lines().next().unwrap_or("");
    let comas = primera_linea.matches(',').count();
    let punto_coma = primera_linea.matches(';').count();
    if punto_coma > comas {
        b';'
    } else {
        b','
    }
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
        HeaderValue::from_static("https://www.inegi.org.mx/programas/ce/2024/"),
    );

    reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .user_agent(CHROME_UA)
        .default_headers(headers)
        .build()
        .map_err(|e| format!("Error inicializando cliente HTTP: {}", e))
}

/// Rutas oficiales de Datos Abiertos CE 2024 (2004, 2009, 2014, 2019 y 2024)
fn construir_urls_candidatas_anio(cve_ent: &str, anio_paquete: i32) -> Vec<String> {
    let tags = abreviaturas_entidad(cve_ent);
    let mut urls = Vec::new();

    if cve_ent.trim() == "00" && anio_paquete == 2019 {
        urls.push(
            "https://inegi.org.mx/contenidos/programas/ce/2024/datosabiertos/conjunto_de_datos_ce_nac_2019_csv.zip"
                .to_string(),
        );
    }

    for tag in tags {
        urls.push(format!(
            "https://www.inegi.org.mx/contenidos/programas/ce/2024/datosabiertos/conjunto_de_datos_ce_{}_{}_csv.zip",
            tag, anio_paquete
        ));
        urls.push(format!(
            "https://www.inegi.org.mx/contenidos/programas/ce/2024/Datosabiertos/conjunto_de_datos_ce_{}_{}_csv.zip",
            tag, anio_paquete
        ));
        urls.push(format!(
            "https://www.inegi.org.mx/contenidos/programas/ce/2024/datosabiertos/ce{}_{}_csv.zip",
            anio_paquete, tag
        ));
    }

    for tag in tags {
        urls.push(format!(
            "https://www.inegi.org.mx/contenidos/programas/ce/{}/Datosabiertos/ce{}_{}_csv.zip",
            anio_paquete, anio_paquete, tag
        ));
        urls.push(format!(
            "https://www.inegi.org.mx/contenidos/programas/ce/{}/datosabiertos/ce{}_{}_csv.zip",
            anio_paquete, anio_paquete, tag
        ));
    }

    urls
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
            "Referer: https://www.inegi.org.mx/programas/ce/2024/",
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
    if bytes.len() > 128 && bytes.starts_with(b"PK\x03\x04") {
        Some(bytes)
    } else {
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

async fn obtener_bytes_zip_entidad_anio(
    db_path: &PathBuf,
    cve_ent: &str,
    anio: i32,
) -> Result<Vec<u8>, String> {
    let ent_limpia = if cve_ent.trim().is_empty() {
        "00"
    } else {
        cve_ent.trim()
    };

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_saic_zip");
    let _ = fs::create_dir_all(&cache_dir);

    let ruta_zip = cache_dir.join(format!("ce_da_{}_{}.zip", ent_limpia, anio));
    let ruta_tmp = cache_dir.join(format!("ce_da_{}_{}.tmp", ent_limpia, anio));

    if let Ok(bytes_locales) = fs::read(&ruta_zip) {
        if bytes_locales.len() > 128 && bytes_locales.starts_with(b"PK\x03\x04") {
            return Ok(bytes_locales);
        }
    }

    let client = construir_cliente_inegi()?;
    let mut diagnostico = Vec::new();

    for url in construir_urls_candidatas_anio(ent_limpia, anio) {
        if let Some(vec_bytes) =
            intentar_descarga_url(&client, &url, &ruta_tmp, &mut diagnostico).await
        {
            let _ = fs::write(&ruta_zip, &vec_bytes);
            let _ = fs::remove_file(&ruta_tmp);
            return Ok(vec_bytes);
        }
    }

    let muestra = diagnostico
        .iter()
        .take(2)
        .cloned()
        .collect::<Vec<_>>()
        .join(" | ");

    Err(format!(
        "CE {} ent '{}': sin ZIP disponible ({})",
        anio, ent_limpia, muestra
    ))
}

fn es_descripcion_real(desc: &str) -> bool {
    let d = desc.trim();
    !d.is_empty() && !d.starts_with("Actividad SCIAN ")
}

fn parsear_csv_catalogo(texto: &str, catalogo_nombres: &mut BTreeMap<String, String>) {
    let delim = detectar_delimitador_csv(texto);
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .flexible(true)
        .from_reader(texto.as_bytes());

    let Ok(headers) = rdr.headers() else {
        return;
    };
    let norm_h: Vec<String> = headers.iter().map(normalizar_header).collect();

    let idx_cod = norm_h.iter().position(|h| {
        h == "CODIGO"
            || h == "CODIGO_SCIAN"
            || h == "COD_SCIAN"
            || h == "CLAVE"
            || h == "SCIAN"
            || h == "ACTIVIDAD_ECONOMICA"
            || h == "CVE_ACT"
    });
    let idx_desc = norm_h.iter().position(|h| {
        h.contains("DESC")
            || h.contains("NOMBRE")
            || h == "ACTIVIDAD"
            || h == "TITULO"
            || h == "ETIQUETA"
    });

    let (Some(ic), Some(id)) = (idx_cod, idx_desc) else {
        return;
    };

    for rec in rdr.records().flatten() {
        let cod = normalizar_codigo_scian(rec.get(ic).unwrap_or(""));
        let desc = rec.get(id).unwrap_or("").trim();
        if es_codigo_31_33(&cod) && es_descripcion_real(desc) {
            catalogo_nombres.insert(cod, desc.to_string());
        }
    }
}

fn extraer_catalogo_de_zip(bytes_zip: &[u8]) -> BTreeMap<String, String> {
    let mut nombres = BTreeMap::new();
    let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes_zip)) else {
        return nombres;
    };

    for i in 0..archive.len() {
        let Ok(mut file) = archive.by_index(i) else {
            continue;
        };
        let nombre = file.name().replace('\\', "/").to_lowercase();
        if !nombre.ends_with(".csv")
            || (!nombre.contains("catalogo")
                && !nombre.contains("tc_")
                && !nombre.contains("scian")
                && !nombre.contains("actividad"))
        {
            continue;
        }
        let mut buf = Vec::new();
        if file.read_to_end(&mut buf).is_ok() {
            let texto = decodificar_texto_inegi(&buf);
            parsear_csv_catalogo(&texto, &mut nombres);
        }
    }

    nombres
}

async fn obtener_diccionario_scian_maestro(db_path: &PathBuf) -> BTreeMap<String, String> {
    let lock = DICCIONARIO_SCIAN_MAESTRO.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Ok(guard) = lock.lock() {
        if guard.len() >= 100 {
            return guard.clone();
        }
    }

    let mut maestro: BTreeMap<String, String> = BTreeMap::new();
    maestro.insert("31-33".to_string(), "Industrias manufactureras".to_string());

    if let Ok(conn) = Connection::open(db_path) {
        if let Ok(mut stmt) = conn.prepare(
            "SELECT codigo_scian, descripcion_scian
             FROM cat_scian
             WHERE (codigo_scian = '31-33' OR codigo_scian LIKE '31%' OR codigo_scian LIKE '32%' OR codigo_scian LIKE '33%')
             ORDER BY periodo DESC",
        ) {
            if let Ok(rows) =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            {
                for (cod, desc) in rows.flatten() {
                    let c = normalizar_codigo_scian(&cod);
                    if es_codigo_31_33(&c) && es_descripcion_real(&desc) {
                        maestro.entry(c).or_insert_with(|| desc.trim().to_string());
                    }
                }
            }
        }
    }

    if maestro.len() < 100 {
        let cache_dir = db_path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("cache_saic_zip");
        let _ = fs::create_dir_all(&cache_dir);

        let rutas_locales_cat = [
            cache_dir.join("cat_scian_ref_2019.zip"),
            cache_dir.join("ce_da_01_2019.zip"),
            cache_dir.join("ce_2019_01.zip"),
            cache_dir.join("ce_01.zip"),
        ];

        let mut bytes_cat: Option<Vec<u8>> = None;
        for ruta in &rutas_locales_cat {
            if let Ok(b) = fs::read(ruta) {
                if b.len() > 128 && b.starts_with(b"PK\x03\x04") {
                    let extraidos = extraer_catalogo_de_zip(&b);
                    if extraidos.len() >= 50 {
                        bytes_cat = Some(b);
                        break;
                    }
                }
            }
        }

        if bytes_cat.is_none() {
            if let Ok(client) = construir_cliente_inegi() {
                let ruta_tmp = cache_dir.join("cat_scian_ref.tmp");
                let mut diag_tmp = Vec::new();
                let urls_cat = [
                    "https://www.inegi.org.mx/contenidos/programas/ce/2024/datosabiertos/tc_codigo_actividad_ce2024_csv.zip",
                    "https://www.inegi.org.mx/contenidos/programas/ce/2019/Datosabiertos/ce2019_ags_csv.zip",
                ];
                for url in urls_cat {
                    if let Some(b) =
                        intentar_descarga_url(&client, url, &ruta_tmp, &mut diag_tmp).await
                    {
                        let extraidos = extraer_catalogo_de_zip(&b);
                        if extraidos.len() >= 50 {
                            let _ = fs::write(cache_dir.join("cat_scian_ref_2019.zip"), &b);
                            bytes_cat = Some(b);
                            break;
                        }
                    }
                }
            }
        }

        if let Some(b) = bytes_cat {
            for (c, d) in extraer_catalogo_de_zip(&b) {
                maestro.entry(c).or_insert(d);
            }
        }
    }

    if let Ok(mut guard) = lock.lock() {
        for (k, v) in &maestro {
            guard.entry(k.clone()).or_insert_with(|| v.clone());
        }
        return guard.clone();
    }

    maestro
}

fn resolver_nombre_scian(
    codigo: &str,
    catalogo_local: &BTreeMap<String, String>,
    maestro: &BTreeMap<String, String>,
) -> String {
    if let Some(d) = catalogo_local.get(codigo) {
        if es_descripcion_real(d) {
            return d.clone();
        }
    }
    if let Some(d) = maestro.get(codigo) {
        if es_descripcion_real(d) {
            return d.clone();
        }
    }

    let mut actual = codigo.to_string();
    while actual.len() > 3 {
        actual.pop();
        if let Some(d_padre) = maestro.get(&actual).or_else(|| catalogo_local.get(&actual)) {
            if es_descripcion_real(d_padre) {
                return format!("SCIAN {} ({})", codigo, d_padre);
            }
        }
    }

    if codigo == "31-33" {
        "Industrias manufactureras".to_string()
    } else {
        format!("Actividad SCIAN {}", codigo)
    }
}

fn cargar_nombres_geo_estado(
    db_path: &PathBuf,
    cve_ent: &str,
    nom_ent_fallback: &str,
) -> HashMap<String, String> {
    let mut mapa = HashMap::new();
    if cve_ent == "00" {
        mapa.insert(
            "00".to_string(),
            "Total Nacional (Estados Unidos Mexicanos)".to_string(),
        );
    } else if !nom_ent_fallback.trim().is_empty() {
        mapa.insert(
            cve_ent.to_string(),
            format!("{} (Total Estatal)", nom_ent_fallback.trim()),
        );
    }

    if let Ok(conn) = Connection::open(db_path) {
        if cve_ent != "00" {
            if let Ok(nom) = conn.query_row(
                "SELECT nomgeo FROM cat_entidades WHERE cve_ent = ?1",
                params![cve_ent],
                |r| r.get::<_, String>(0),
            ) {
                mapa.insert(
                    cve_ent.to_string(),
                    format!("{} (Total Estatal)", nom.trim()),
                );
            }

            if let Ok(mut stmt) =
                conn.prepare("SELECT cvegeo, nomgeo FROM cat_municipios WHERE cve_ent = ?1")
            {
                if let Ok(rows) = stmt.query_map(params![cve_ent], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                }) {
                    for (g, n) in rows.flatten() {
                        mapa.insert(g.trim().to_string(), n.trim().to_string());
                    }
                }
            }
        }
    }

    mapa
}

fn parsear_csv_datos_abiertos(
    texto: &str,
    nombre_archivo: &str,
    anio_esperado: i32,
    ent_esperada: &str,
    catalogo_nombres: &mut BTreeMap<String, String>,
    mapa_dedup: &mut HashMap<(String, String, i32), FilaDatosAbiertos>,
    periodos_set: &mut HashSet<i32>,
) -> Option<String> {
    let anio_default = inferir_anio_de_nombre(nombre_archivo, anio_esperado);
    let delim = detectar_delimitador_csv(texto);

    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .flexible(true)
        .from_reader(texto.as_bytes());

    let Ok(headers) = rdr.headers() else {
        return Some(format!("{}: sin encabezados CSV", nombre_archivo));
    };
    let norm_h: Vec<String> = headers.iter().map(normalizar_header).collect();

    let idx_ent = norm_h
        .iter()
        .position(|h| h == "ENTIDAD" || h == "CVE_ENT" || h == "E03");
    let idx_mun = norm_h
        .iter()
        .position(|h| h == "MUNICIPIO" || h == "CVE_MUN" || h == "E04");
    let idx_loc = norm_h
        .iter()
        .position(|h| h == "LOCALIDAD" || h == "CVE_LOC");
    let idx_ageb = norm_h.iter().position(|h| h == "AGEB" || h == "CVE_AGEB");
    let idx_cod = norm_h.iter().position(|h| {
        h == "CODIGO"
            || h == "SCIAN"
            || h == "CODIGO_SCIAN"
            || h == "COD_SCIAN"
            || h == "ACTIVIDAD_ECONOMICA"
            || h == "ACTIVIDAD"
            || h == "CLAVE"
            || h == "CVE_SCIAN"
            || h == "CVE_ACT"
            || h == "E17"
    });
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
            || h == "A_O_CENSAL"
            || h == "ID_ANIO"
            || h == "ANIO_REF"
            || h.contains("ANIO")
            || h.contains("ANO_CENSAL")
    });
    let idx_ue = norm_h.iter().position(|h| {
        h == "UE" || h == "UNIDADES_ECONOMICAS" || h == "A001A" || h == "ESTABLECIMIENTOS"
    });
    let idx_po = norm_h
        .iter()
        .position(|h| h == "H001A" || h == "PERSONAL_OCUPADO");

    let Some(i_cod) = idx_cod else {
        let muestra = norm_h.iter().take(10).cloned().collect::<Vec<_>>().join(",");
        return Some(format!("{}: sin columna CODIGO ({})", nombre_archivo, muestra));
    };
    if idx_ue.is_none() && idx_po.is_none() {
        let muestra = norm_h.iter().take(10).cloned().collect::<Vec<_>>().join(",");
        return Some(format!(
            "{}: sin columnas UE/H001A ({})",
            nombre_archivo, muestra
        ));
    }

    for rec in rdr.records().flatten() {
        let cod = normalizar_codigo_scian(rec.get(i_cod).unwrap_or(""));
        if !es_codigo_31_33(&cod) {
            continue;
        }

        if let Some(i_est) = idx_estrato {
            let est = rec.get(i_est).unwrap_or("").trim();
            if !est.is_empty() && est != "0" && est != "00" && !est.eq_ignore_ascii_case("total") {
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

        let ent_raw = idx_ent.and_then(|ie| rec.get(ie)).unwrap_or("").trim();
        let cve_ent = if idx_ent.is_none() {
            ent_esperada.to_string()
        } else if ent_raw.is_empty() || ent_raw == "0" || ent_raw == "00" {
            "00".to_string()
        } else if let Ok(n) = ent_raw.parse::<u32>() {
            format!("{:02}", n)
        } else {
            ent_raw.to_string()
        };

        if ent_esperada == "00" {
            if cve_ent != "00" {
                continue;
            }
        } else if cve_ent != ent_esperada {
            continue;
        }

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
            .filter(|&a| (1990..=2035).contains(&a))
            .unwrap_or(anio_default);
        let periodo = normalizar_anio_censal(anio_raw);
        periodos_set.insert(periodo);

        let ue_raw = idx_ue.and_then(|iu| rec.get(iu)).unwrap_or("");
        let po_raw = idx_po.and_then(|ip| rec.get(ip)).unwrap_or("");

        let (ue, ue_conf, _) = parsear_celda_saic(ue_raw);
        let (po, po_conf, po_vacio) = parsear_celda_saic(po_raw);
        let es_confidencial = ue_conf || po_conf || (ue > 0.0 && po_vacio);

        catalogo_nombres
            .entry(cod.clone())
            .or_insert_with(|| format!("Actividad SCIAN {}", cod));

        let fila = FilaDatosAbiertos {
            cvegeo: cvegeo.clone(),
            cve_ent,
            cve_mun,
            codigo_scian: cod.clone(),
            periodo,
            unidades_economicas: ue,
            personal_ocupado: po,
            es_confidencial,
        };

        let llave = (cvegeo, cod, periodo);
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

    None
}

fn parsear_zip_datos_abiertos(
    bytes_zip: &[u8],
    anio_esperado: i32,
    ent_esperada: &str,
    diccionario_maestro: &BTreeMap<String, String>,
) -> Result<PaqueteEstadoSAIC, String> {
    let cursor = Cursor::new(bytes_zip);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|e| format!("El archivo descargado del INEGI no es un ZIP válido: {}", e))?;

    let mut catalogo_nombres: BTreeMap<String, String> = BTreeMap::new();
    let mut mapa_dedup: HashMap<(String, String, i32), FilaDatosAbiertos> = HashMap::new();
    let mut periodos_set: HashSet<i32> = HashSet::new();
    let mut notas_parseo: Vec<String> = Vec::new();

    // Leer catálogos internos si existen
    for i in 0..archive.len() {
        let Ok(mut file) = archive.by_index(i) else {
            continue;
        };
        let nombre = file.name().replace('\\', "/").to_lowercase();
        if !nombre.ends_with(".csv") || (!nombre.contains("catalogo") && !nombre.contains("tc_")) {
            continue;
        }
        let mut buf = Vec::new();
        if file.read_to_end(&mut buf).is_ok() {
            let texto = decodificar_texto_inegi(&buf);
            parsear_csv_catalogo(&texto, &mut catalogo_nombres);
        }
    }

    // 2. Leer tablas de datos (incluyendo posibles ZIPs anidados)
    for i in 0..archive.len() {
        let Ok(mut file) = archive.by_index(i) else {
            continue;
        };
        let nombre = file.name().replace('\\', "/").to_lowercase();

        if nombre.ends_with(".zip") {
            let mut inner_zip_bytes = Vec::new();
            if file.read_to_end(&mut inner_zip_bytes).is_ok() {
                if let Ok(paq_interno) = parsear_zip_datos_abiertos(
                    &inner_zip_bytes,
                    anio_esperado,
                    ent_esperada,
                    diccionario_maestro,
                ) {
                    for (k, v) in paq_interno.catalogo_nombres {
                        if es_descripcion_real(&v) {
                            catalogo_nombres.insert(k, v);
                        } else {
                            catalogo_nombres.entry(k).or_insert(v);
                        }
                    }
                    for p in paq_interno.periodos_disponibles {
                        periodos_set.insert(p);
                    }
                    for f in paq_interno.filas {
                        let ll = (f.cvegeo.clone(), f.codigo_scian.clone(), f.periodo);
                        mapa_dedup.entry(ll).or_insert(f);
                    }
                }
            }
            continue;
        }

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
        if let Some(nota) = parsear_csv_datos_abiertos(
            &texto,
            &nombre,
            anio_esperado,
            ent_esperada,
            &mut catalogo_nombres,
            &mut mapa_dedup,
            &mut periodos_set,
        ) {
            notas_parseo.push(nota);
        }
    }

    if mapa_dedup.is_empty() {
        let detalle = if notas_parseo.is_empty() {
            "sin filas del sector 31-33".to_string()
        } else {
            notas_parseo.join("; ")
        };
        return Err(format!(
            "El ZIP de CE {} (ent {}) se descargó pero no produjo registros 31-33 ({}).",
            anio_esperado, ent_esperada, detalle
        ));
    }

    let claves_presentes: Vec<String> = catalogo_nombres.keys().cloned().collect();
    for cod in claves_presentes {
        let resuelto = resolver_nombre_scian(&cod, &catalogo_nombres, diccionario_maestro);
        catalogo_nombres.insert(cod, resuelto);
    }

    let mut periodos_disponibles: Vec<i32> = periodos_set.into_iter().collect();
    periodos_disponibles.sort();

    Ok(PaqueteEstadoSAIC {
        filas: mapa_dedup.into_values().collect(),
        catalogo_nombres,
        periodos_disponibles,
    })
}

/// Descarga COMPLETA por Estado y Periodo (sin filtros de municipio ni claves):
/// carga el total estatal, todos los municipios y todo el árbol 31-33 (2 a 6 dígitos),
/// y sincroniza automáticamente las descripciones en `cat_scian`.
pub async fn descargar_saic_estado_por_periodo(
    db_path: &PathBuf,
    cve_ent: &str,
    nom_ent: &str,
    periodo: i32,
) -> Result<Vec<RegistroSAIC>, String> {
    let ent_key = if cve_ent.trim().is_empty() {
        "00"
    } else {
        cve_ent.trim()
    };

    let diccionario_maestro = obtener_diccionario_scian_maestro(db_path).await;
    let bytes = obtener_bytes_zip_entidad_anio(db_path, ent_key, periodo).await?;
    let paquete = parsear_zip_datos_abiertos(&bytes, periodo, ent_key, &diccionario_maestro)?;

    // Actualizar diccionario maestro en memoria con nombres reales nuevos
    if let Ok(mut gm) = DICCIONARIO_SCIAN_MAESTRO
        .get_or_init(|| Mutex::new(BTreeMap::new()))
        .lock()
    {
        for (c, d) in &paquete.catalogo_nombres {
            if es_descripcion_real(d) {
                gm.entry(c.clone()).or_insert_with(|| d.clone());
            }
        }
    }

    // Guardar catálogo 31-33 completo del periodo en `cat_scian`
    let mut items_cat = Vec::new();
    for (cod, desc) in &paquete.catalogo_nombres {
        let (nivel, padre) = deducir_jerarquia_scian(cod);
        items_cat.push(ItemCatalogoScian {
            periodo,
            codigo_scian: cod.clone(),
            codigo_padre: padre,
            descripcion_scian: desc.clone(),
            nivel,
            indicador_id: "SAIC_DA_UE_H001A".to_string(),
        });
    }
    let _ = guardar_catalogo_scian_db(db_path, &items_cat);

    let nombres_geo = cargar_nombres_geo_estado(db_path, ent_key, nom_ent);
    let mut salida = Vec::with_capacity(paquete.filas.len());

    for f in paquete.filas {
        if f.periodo != periodo {
            continue;
        }

        let nomgeo = nombres_geo.get(&f.cvegeo).cloned().unwrap_or_else(|| {
            if f.cvegeo == "00" {
                "Total Nacional (Estados Unidos Mexicanos)".to_string()
            } else if f.cve_mun == "000" {
                format!("Entidad {} (Total Estatal)", f.cve_ent)
            } else {
                format!("Municipio {}", f.cvegeo)
            }
        });

        let descripcion =
            resolver_nombre_scian(&f.codigo_scian, &paquete.catalogo_nombres, &diccionario_maestro);

        let valor_principal = if f.personal_ocupado > 0.0 {
            f.personal_ocupado
        } else {
            f.unidades_economicas
        };

        salida.push(RegistroSAIC {
            cvegeo: f.cvegeo,
            cve_ent: f.cve_ent,
            cve_mun: f.cve_mun,
            nomgeo,
            indicador_id: "SAIC_DA_UE_H001A".to_string(),
            codigo_scian: f.codigo_scian,
            descripcion_scian: descripcion,
            periodo: f.periodo,
            valor: valor_principal,
            unidades_economicas: f.unidades_economicas,
            personal_ocupado: f.personal_ocupado,
            es_confidencial: f.es_confidencial,
        });
    }

    if salida.is_empty() {
        return Err(format!(
            "CE {} ent '{}': el archivo contenía periodos {:?}, ninguno coincidió con {}.",
            periodo, ent_key, paquete.periodos_disponibles, periodo
        ));
    }

    Ok(salida)
}

/// Mantenido por compatibilidad con el comando `sincronizar_catalogo_scian_periodo`
pub async fn descargar_catalogo_scian_api_por_periodo(
    db_path: &PathBuf,
    periodo: i32,
) -> Result<Vec<ItemCatalogoScian>, String> {
    let maestro = obtener_diccionario_scian_maestro(db_path).await;
    let mut items = Vec::new();
    for (cod, desc) in maestro {
        if !es_codigo_31_33(&cod) {
            continue;
        }
        let (nivel, padre) = deducir_jerarquia_scian(&cod);
        items.push(ItemCatalogoScian {
            periodo,
            codigo_scian: cod,
            codigo_padre: padre,
            descripcion_scian: desc,
            nivel,
            indicador_id: "SAIC_DA_UE_H001A".to_string(),
        });
    }
    if items.is_empty() {
        return Err(format!(
            "No se pudo cargar el catálogo SCIAN 31-33 para CE {}.",
            periodo
        ));
    }
    Ok(items)
}