use crate::config::obtener_token_inegi;
use crate::db::{DestinoGeo, RegistroCPV};
use calamine::{open_workbook_auto_from_rs, Data, Reader};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, REFERER};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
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

const RANGOS_OFICIALES: &[(&str, &str)] = &[
    ("1002000058", "Población total de 0 a 4 años"),
    ("1002000061", "Población total de 5 a 9 años"),
    ("1002000064", "Población total de 10 a 14 años"),
    ("1002000067", "Población total de 15 a 19 años"),
    ("1002000070", "Población total de 20 a 24 años"),
    ("1002000073", "Población total de 25 a 29 años"),
    ("1002000076", "Población total de 30 a 34 años"),
    ("1002000079", "Población total de 35 a 39 años"),
    ("1002000082", "Población total de 40 a 44 años"),
    ("1002000085", "Población total de 45 a 49 años"),
    ("1002000088", "Población total de 50 a 54 años"),
    ("1002000091", "Población total de 55 a 59 años"),
    ("1002000094", "Población total de 60 a 64 años"),
    ("1002000097", "Población total de 65 a 69 años"),
    ("1002000100", "Población total de 70 a 74 años"),
    ("1002000103", "Población total de 75 a 79 años"),
    ("1002000106", "Población total de 80 a 84 años"),
    ("1002000109", "Población total de 85 a 89 años"),
    ("1002000112", "Población total de 90 a 94 años"),
    ("1002000115", "Población total de 95 a 99 años"),
    ("1002000118", "Población total de 100 años y más"),
];

const IDS_BASE_CPV: &[&str] = &["1002000001", "1002000002", "1002000003"];

const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// cvegeo -> (indicador_id -> valor)
type MapaTabuladoEntidad = HashMap<String, HashMap<String, f64>>;

/// indicador_id -> Vec<(anio, valor)>
type MapaBiseGeo = HashMap<String, Vec<(i32, f64)>>;

struct CatalogoNombresGeo {
    entidades: HashMap<String, String>,
    municipios: HashMap<String, String>,
}

static CACHE_TABULADO: OnceLock<Mutex<HashMap<(String, i32), Option<MapaTabuladoEntidad>>>> =
    OnceLock::new();
static CACHE_BISE_GEO: OnceLock<Mutex<HashMap<String, MapaBiseGeo>>> = OnceLock::new();
static CONSULTADOS_HISTORICO_OK: OnceLock<Mutex<HashSet<(String, String)>>> = OnceLock::new();
static PREFERIR_GEO_LARGO_BISE: AtomicBool = AtomicBool::new(false);
static DIAGNOSTICO_CPV: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn limpiar_diagnostico_cpv() {
    let diag = DIAGNOSTICO_CPV.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut g) = diag.lock() {
        g.clear();
    }
}

fn registrar_diagnostico(msg: String) {
    let diag = DIAGNOSTICO_CPV.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut g) = diag.lock() {
        if g.len() < 4 && !g.contains(&msg) {
            g.push(msg);
        }
    }
}

pub fn obtener_ultimo_diagnostico_cpv() -> String {
    let diag = DIAGNOSTICO_CPV.get_or_init(|| Mutex::new(Vec::new()));
    diag.lock().map(|g| g.join(" | ")).unwrap_or_default()
}

fn nombre_oficial_rango(r_id: &str) -> String {
    RANGOS_OFICIALES
        .iter()
        .find(|(id, _)| *id == r_id)
        .map(|(_, desc)| (*desc).to_string())
        .unwrap_or_else(|| format!("Población en rango de edad ({})", r_id))
}

fn abreviaturas_cpv2020(cve_ent: &str) -> &'static [&'static str] {
    match cve_ent.trim() {
        "00" => &["eum"],
        "01" => &["ags"],
        "02" => &["bc"],
        "03" => &["bcs"],
        "04" => &["cam", "camp"],
        "05" => &["coa", "coah"],
        "06" => &["col"],
        "07" => &["chs", "chis", "chp"],
        "08" => &["chi", "chih"],
        "09" => &["cdmx", "df"],
        "10" => &["dur", "dgo"],
        "11" => &["gto", "gua"],
        "12" => &["gro", "gue"],
        "13" => &["hgo", "hid"],
        "14" => &["jal"],
        "15" => &["mex"],
        "16" => &["mic", "mich"],
        "17" => &["mor"],
        "18" => &["nay"],
        "19" => &["nl", "nle"],
        "20" => &["oax"],
        "21" => &["pue"],
        "22" => &["que", "qro"],
        "23" => &["qroo", "roo"],
        "24" => &["slp"],
        "25" => &["sin"],
        "26" => &["son"],
        "27" => &["tab"],
        "28" => &["tam", "tamps"],
        "29" => &["tla", "tlax"],
        "30" => &["ver"],
        "31" => &["yuc"],
        "32" => &["zac"],
        _ => &["eum"],
    }
}

fn abreviaturas_cpv_historico(cve_ent: &str) -> &'static [&'static str] {
    match cve_ent.trim() {
        "00" => &["NAL", "EUM", "Nal"],
        "01" => &["Ags", "AGS"],
        "02" => &["BC", "Bc"],
        "03" => &["BCS", "Bcs"],
        "04" => &["Camp", "Cam"],
        "05" => &["Coah", "Coa"],
        "06" => &["Col"],
        "07" => &["Chis", "Chs", "Chp"],
        "08" => &["Chih", "Chi"],
        "09" => &["DF", "CDMX"],
        "10" => &["Dgo", "Dur"],
        "11" => &["Gto", "Gua"],
        "12" => &["Gro", "Gue"],
        "13" => &["Hgo", "Hid"],
        "14" => &["Jal"],
        "15" => &["Mex"],
        "16" => &["Mich", "Mic"],
        "17" => &["Mor"],
        "18" => &["Nay"],
        "19" => &["NL", "NLE"],
        "20" => &["Oax"],
        "21" => &["Pue"],
        "22" => &["Qro", "Que"],
        "23" => &["QR", "QRoo", "Qroo"],
        "24" => &["SLP", "Slp"],
        "25" => &["Sin"],
        "26" => &["Son"],
        "27" => &["Tab"],
        "28" => &["Tamps", "Tam"],
        "29" => &["Tlax", "Tla"],
        "30" => &["Ver"],
        "31" => &["Yuc"],
        "32" => &["Zac"],
        _ => &["NAL"],
    }
}

fn normalizar_texto(s: &str) -> String {
    let limpio = s
        .replace('\u{00A0}', " ")
        .replace('\n', " ")
        .replace('\r', " ")
        .replace('\t', " ")
        .to_lowercase()
        .replace('á', "a")
        .replace('é', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ú', "u")
        .replace('ü', "u")
        .replace('ñ', "n");
    limpio.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn es_archivo_excel_o_zip(bytes: &[u8]) -> bool {
    bytes.len() > 512
        && (bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]))
}

fn cargar_catalogo_nombres_geo(db_path: &PathBuf, cve_ent: &str) -> CatalogoNombresGeo {
    let mut entidades = HashMap::new();
    let mut municipios = HashMap::new();

    if let Ok(conn) = Connection::open(db_path) {
        if let Ok(mut stmt) = conn.prepare("SELECT cve_ent, nomgeo FROM cat_entidades") {
            if let Ok(rows) =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            {
                for (cve, nom) in rows.flatten() {
                    let norm = normalizar_texto(&nom);
                    if !norm.is_empty() {
                        entidades.insert(norm, cve.trim().to_string());
                    }
                }
            }
        }

        if cve_ent != "00" && !cve_ent.is_empty() {
            if let Ok(mut stmt) =
                conn.prepare("SELECT cve_mun, nomgeo FROM cat_municipios WHERE cve_ent = ?1")
            {
                if let Ok(rows) = stmt.query_map(params![cve_ent], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                }) {
                    for (cve, nom) in rows.flatten() {
                        let norm = normalizar_texto(&nom);
                        if !norm.is_empty() {
                            municipios.insert(norm, cve.trim().to_string());
                        }
                    }
                }
            }
        }
    }

    CatalogoNombresGeo {
        entidades,
        municipios,
    }
}

fn construir_cliente_archivos() -> Result<reqwest::Client, String> {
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
        .timeout(Duration::from_secs(60))
        .user_agent(CHROME_UA)
        .default_headers(headers)
        .build()
        .map_err(|e| format!("Error inicializando cliente HTTP archivos CPV: {}", e))
}

fn construir_cliente_bise() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| format!("Error inicializando cliente HTTP BISE: {}", e))
}

fn intentar_curl_bytes(url: &str, ruta_tmp: &PathBuf) -> Option<Vec<u8>> {
    let ruta_str = ruta_tmp.to_str()?;
    let status = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "45",
            "-A",
            CHROME_UA,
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

fn urls_tabulado_candidatas(cve_ent: &str, periodo: i32) -> Vec<(String, &'static str)> {
    let ent = cve_ent.trim();
    let mut urls = Vec::new();

    match periodo {
        2020 => {
            for abrev in abreviaturas_cpv2020(ent) {
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/2020/tabulados/cpv2020_b_{}_01_poblacion.xlsx",
                        abrev
                    ),
                    "xlsx",
                ));
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/2020/tabulados/Ori/cpv2020_b_{}_01_poblacion.xlsx",
                        abrev
                    ),
                    "xlsx",
                ));
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/2020/tabulados/basico/cpv2020_b_{}_01_poblacion.xlsx",
                        abrev
                    ),
                    "xlsx",
                ));
            }
        }
        2010 => {
            if ent == "00" {
                urls.push((
                    "https://www.inegi.org.mx/contenidos/programas/ccpv/2010/tabulados/Basico/01_02B_ESTATAL.xls".to_string(),
                    "xls",
                ));
                urls.push((
                    "https://www.inegi.org.mx/contenidos/programas/ccpv/2010/tabulados/basico/01_02B_ESTATAL.xls".to_string(),
                    "xls",
                ));
            } else {
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/2010/tabulados/Basico/01_02B_MUNICIPAL_{}.xls",
                        ent
                    ),
                    "xls",
                ));
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/2010/tabulados/basico/01_02B_MUNICIPAL_{}.xls",
                        ent
                    ),
                    "xls",
                ));
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/2010/tabulados/Basico/01_02B_MUNICIPAL_{}.xlsx",
                        ent
                    ),
                    "xlsx",
                ));
            }
        }
        2000 => {
            for abrev in abreviaturas_cpv_historico(ent) {
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/2000/tabulados/CPyV2000_{}_Poblacion.xlsx",
                        abrev
                    ),
                    "xlsx",
                ));
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/2000/tabulados/CPyV2000_{}_Poblacion.xls",
                        abrev
                    ),
                    "xls",
                ));
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/2000/tabulados/CPyV2000_{}_Poblacion.zip",
                        abrev
                    ),
                    "zip",
                ));
            }
        }
        1990 => {
            for abrev in abreviaturas_cpv_historico(ent) {
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/1990/tabulados/CPyV90_{}_Poblacion.xlsx",
                        abrev
                    ),
                    "xlsx",
                ));
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/1990/tabulados/CPyV90_{}_Poblacion.xls",
                        abrev
                    ),
                    "xls",
                ));
                urls.push((
                    format!(
                        "https://www.inegi.org.mx/contenidos/programas/ccpv/1990/tabulados/CPyV90_{}_Poblacion.zip",
                        abrev
                    ),
                    "zip",
                ));
            }
        }
        _ => {}
    }

    urls
}

fn extraer_links_tabulados_de_html(
    html: &str,
    abrevs: &[&str],
    cve_ent: &str,
) -> Vec<(String, &'static str)> {
    let mut encontrados = Vec::new();
    for segmento in html.split(|c| c == '"' || c == '\'') {
        let s = segmento.trim();
        let low = s.to_lowercase();
        let ext = if low.ends_with(".xlsx") {
            "xlsx"
        } else if low.ends_with(".xls") {
            "xls"
        } else if low.ends_with(".zip") {
            "zip"
        } else {
            continue;
        };
        if !low.contains("poblacion") && !low.contains("01_02b") {
            continue;
        }
        let pat_ent = format!("_{}.", cve_ent.to_lowercase());
        let coincide = low.contains(&pat_ent)
            || abrevs.iter().any(|ab| {
                let p = format!("_{}_", ab.to_lowercase());
                low.contains(&p)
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
        if !encontrados.iter().any(|(u, _)| u == &url_completa) {
            encontrados.push((url_completa, ext));
        }
    }
    encontrados
}

fn celda_a_texto(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.fract().abs() < 1e-9 {
                format!("{}", *f as i64)
            } else {
                f.to_string()
            }
        }
        otro => otro.to_string().trim().to_string(),
    }
}

fn celda_a_numero(cell: &Data) -> Option<f64> {
    match cell {
        Data::Int(i) => Some(*i as f64),
        Data::Float(f) => Some(*f),
        Data::String(s) => {
            let limpio = s
                .trim()
                .replace('\u{00A0}', "")
                .replace(',', "")
                .replace(' ', "");
            if limpio.is_empty()
                || limpio == "*"
                || limpio == "-"
                || limpio.eq_ignore_ascii_case("N/D")
                || limpio.eq_ignore_ascii_case("NS")
            {
                None
            } else {
                limpio.parse::<f64>().ok()
            }
        }
        _ => None,
    }
}

fn extraer_clave_entidad(texto: &str) -> Option<String> {
    let t = texto.trim();
    let digitos: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digitos.is_empty() || digitos.len() > 2 {
        return None;
    }
    let resto = t[digitos.len()..].trim();
    if !resto.is_empty() && !resto.chars().next().unwrap_or(' ').is_alphabetic() {
        return None;
    }
    let n = digitos.parse::<u32>().ok()?;
    if n <= 32 {
        Some(format!("{:02}", n))
    } else {
        None
    }
}

/// Detecta claves municipales explícitas de 3 o 5 dígitos (`001 Aguascalientes`, `01001 ...`)
fn extraer_clave_municipio_explicita(texto: &str, ent_actual: &str) -> Option<String> {
    let t = texto.trim();
    let digitos: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digitos.is_empty() {
        return None;
    }
    let resto = t[digitos.len()..].trim();
    if !resto.is_empty() && !resto.chars().next().unwrap_or(' ').is_alphabetic() {
        return None;
    }
    if digitos.len() == 5 && digitos.starts_with(ent_actual) {
        return Some(digitos[2..5].to_string());
    }
    if digitos.len() == 3 {
        let n = digitos.parse::<u32>().ok()?;
        return Some(format!("{:03}", n));
    }
    None
}

fn extraer_clave_municipio_flexible(texto: &str, ent_actual: &str) -> Option<String> {
    let t = texto.trim();
    let digitos: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digitos.is_empty() {
        return None;
    }
    if digitos.len() == 5 && digitos.starts_with(ent_actual) {
        return Some(digitos[2..5].to_string());
    }
    if digitos.len() <= 3 {
        let n = digitos.parse::<u32>().ok()?;
        return Some(format!("{:03}", n));
    }
    None
}

/// Resuelve si una celda de texto de una columna geográfica combinada ("Entidad / Municipio")
/// indica un cambio de entidad o municipio, devolviendo `true` si cambió.
fn actualizar_geo_desde_celda_combinada(
    txt: &str,
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
    ent_actual: &mut String,
    mun_actual: &mut String,
    entro_a_municipios: &mut bool,
    tiene_estado_en_mapa: bool,
) -> bool {
    let limpio = txt.trim();
    if limpio.is_empty() {
        return false;
    }
    let norm = normalizar_texto(limpio);

    if norm.contains("estados unidos mexicanos") || norm.starts_with("00 ") {
        *ent_actual = "00".to_string();
        *mun_actual = "000".to_string();
        return true;
    }

    if norm == "total" || norm == "total estatal" || norm.starts_with("total de la entidad") {
        *mun_actual = "000".to_string();
        return true;
    }

    // 1. Clave municipal explícita de 3 o 5 dígitos (ej. "001 Aguascalientes", "01001 Aguascalientes")
    if let Some(cl_mun) = extraer_clave_municipio_explicita(limpio, ent_actual) {
        if cl_mun == "000" {
            *mun_actual = "000".to_string();
        } else {
            *mun_actual = cl_mun;
            *entro_a_municipios = true;
        }
        return true;
    }

    // 2. Clave estatal de 2 dígitos (ej. "01 Aguascalientes")
    if let Some(cl_ent) = extraer_clave_entidad(limpio) {
        *ent_actual = cl_ent;
        *mun_actual = "000".to_string();
        return true;
    }

    // 3. Coincidencia por nombre (sin prefijo numérico)
    let es_nombre_estado = catalogo
        .entidades
        .get(&norm)
        .map(|c| c == cve_ent_esperada)
        .unwrap_or(false);

    if es_nombre_estado && !*entro_a_municipios && !tiene_estado_en_mapa {
        *ent_actual = cve_ent_esperada.to_string();
        *mun_actual = "000".to_string();
        return true;
    }

    if let Some(cl_mun) = catalogo.municipios.get(&norm) {
        *mun_actual = cl_mun.clone();
        *entro_a_municipios = true;
        return true;
    }

    if cve_ent_esperada == "00" {
        if let Some(cl_ent) = catalogo.entidades.get(&norm) {
            *ent_actual = cl_ent.clone();
            *mun_actual = "000".to_string();
            return true;
        }
    }

    false
}

fn clasificar_grupo_edad(etiqueta: &str) -> Option<&'static str> {
    let norm = normalizar_texto(etiqueta);
    if norm.is_empty()
        || norm.contains("no especificado")
        || norm.contains("nota")
        || norm.contains("fuente")
        || norm.contains("censo")
        || norm.contains("continua")
        || norm.contains("concluye")
    {
        return None;
    }

    if norm == "total"
        || norm == "poblacion total"
        || norm.starts_with("total ")
        || norm.starts_with("total/")
    {
        return Some("TOTAL");
    }

    let sin_nota = norm
        .split_whitespace()
        .filter(|tok| !tok.ends_with('/'))
        .collect::<Vec<_>>()
        .join(" ");

    let mut nums: Vec<u32> = Vec::new();
    let mut actual = String::new();
    for ch in sin_nota.chars() {
        if ch.is_ascii_digit() {
            actual.push(ch);
        } else if !actual.is_empty() {
            if let Ok(n) = actual.parse::<u32>() {
                nums.push(n);
            }
            actual.clear();
        }
    }
    if !actual.is_empty() {
        if let Ok(n) = actual.parse::<u32>() {
            nums.push(n);
        }
    }

    if nums.len() >= 2 && nums[1] >= nums[0] && (nums[1] - nums[0] == 4) {
        return match nums[0] {
            0 => Some("RANGOS_EDAD:1002000058"),
            5 => Some("RANGOS_EDAD:1002000061"),
            10 => Some("RANGOS_EDAD:1002000064"),
            15 => Some("RANGOS_EDAD:1002000067"),
            20 => Some("RANGOS_EDAD:1002000070"),
            25 => Some("RANGOS_EDAD:1002000073"),
            30 => Some("RANGOS_EDAD:1002000076"),
            35 => Some("RANGOS_EDAD:1002000079"),
            40 => Some("RANGOS_EDAD:1002000082"),
            45 => Some("RANGOS_EDAD:1002000085"),
            50 => Some("RANGOS_EDAD:1002000088"),
            55 => Some("RANGOS_EDAD:1002000091"),
            60 => Some("RANGOS_EDAD:1002000094"),
            65 => Some("RANGOS_EDAD:1002000097"),
            70 => Some("RANGOS_EDAD:1002000100"),
            75 => Some("RANGOS_EDAD:1002000103"),
            80 => Some("RANGOS_EDAD:1002000106"),
            85 => Some("RANGOS_EDAD:1002000109"),
            90 => Some("RANGOS_EDAD:1002000112"),
            95 => Some("RANGOS_EDAD:1002000115"),
            _ => None,
        };
    }

    if let Some(&primero) = nums.first() {
        if sin_nota.contains("mas") || sin_nota.contains('+') {
            return match primero {
                100 => Some("RANGOS_EDAD:1002000118"),
                85 => Some("RANGOS_EDAD:1002000109"),
                _ => None,
            };
        }
    }

    None
}

fn es_etiqueta_edad_desplegada(etiqueta: &str) -> bool {
    let norm = normalizar_texto(etiqueta);
    if norm.contains("no especificado")
        || norm.contains("menor de un")
        || norm.contains("menores de")
    {
        return true;
    }
    let tokens: Vec<&str> = norm.split_whitespace().collect();
    if tokens.len() <= 3
        && tokens
            .first()
            .map(|t| t.chars().all(|c| c.is_ascii_digit()))
            .unwrap_or(false)
        && tokens.iter().any(|t| *t == "ano" || *t == "anos")
    {
        return true;
    }
    false
}

fn es_fila_de_datos(row: &[Data], c_edad: usize) -> bool {
    let tiene_num_der = row
        .iter()
        .skip(c_edad + 1)
        .take(6)
        .any(|c| celda_a_numero(c).is_some());
    if tiene_num_der {
        return true;
    }
    if let Some(cell_e) = row.get(c_edad) {
        let txt = celda_a_texto(cell_e);
        if matches!(clasificar_grupo_edad(&txt), Some(k) if k.starts_with("RANGOS_EDAD:")) {
            return true;
        }
    }
    false
}

/// FORMATO A (Vertical con columnas separadas — CPV 2020 y 2010):
/// Ahora detecta correctamente tanto columnas separadas (`Entidad`, `Municipio`)
/// como columna única combinada (`"Entidad federativa / Municipio"`).
fn parsear_hoja_columnas_separadas(
    filas: &[&[Data]],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
) -> Option<(MapaTabuladoEntidad, bool, bool)> {
    if filas.len() < 8 {
        return None;
    }

    let mut fila_header: Option<usize> = None;
    let mut fila_inicio_datos: usize = 0;
    let mut col_ent: Option<usize> = None;
    let mut col_mun: Option<usize> = None;
    let mut col_ent_mun: Option<usize> = None;
    let mut col_edad: Option<usize> = None;
    let mut col_tam_loc: Option<usize> = None;
    let mut col_tot: Option<usize> = None;
    let mut col_hom: Option<usize> = None;
    let mut col_muj: Option<usize> = None;

    let limite = filas.len().min(22);
    for r in 0..limite {
        let textos_r: Vec<String> = filas[r]
            .iter()
            .map(|c| normalizar_texto(&celda_a_texto(c)))
            .collect();

        let no_vacias_r = textos_r.iter().filter(|t| !t.is_empty()).count();
        let no_vacias_next = filas
            .get(r + 1)
            .map(|f| {
                f.iter()
                    .filter(|c| !normalizar_texto(&celda_a_texto(c)).is_empty())
                    .count()
            })
            .unwrap_or(0);
        if no_vacias_r < 2 && no_vacias_next < 2 {
            continue;
        }

        let idx_edad = textos_r.iter().position(|t| {
            !t.is_empty()
                && t.len() <= 45
                && !t.contains("poblacion total por")
                && !t.contains("municipio")
                && !t.contains("entidad")
                && !t.contains("edad desplegada")
                && !t.contains("edad simple")
                && (t.contains("quinquenal") || t.contains("grupos de edad") || t == "edad")
        });

        let Some(c_e) = idx_edad else {
            continue;
        };

        let mut fin_hdr = r;
        if let Some(f1) = filas.get(r + 1) {
            if !es_fila_de_datos(f1, c_e) {
                fin_hdr = r + 1;
                if let Some(f2) = filas.get(r + 2) {
                    if !es_fila_de_datos(f2, c_e) {
                        fin_hdr = r + 2;
                    }
                }
            }
        }

        let ncols = (r..=fin_hdr)
            .map(|idx| filas[idx].len())
            .max()
            .unwrap_or(0);

        let mut c_ent = None;
        let mut c_mun = None;
        let mut c_ent_mun = None;
        let mut c_tam = None;
        let mut c_tot = None;
        let mut c_hom = None;
        let mut c_muj = None;

        for c in 0..ncols {
            let mut partes = Vec::new();
            for idx in r..=fin_hdr {
                if let Some(cell) = filas[idx].get(c) {
                    let t = normalizar_texto(&celda_a_texto(cell));
                    if !t.is_empty() {
                        partes.push(t);
                    }
                }
            }
            let comb = partes.join(" ");
            if comb.is_empty()
                || comb.contains('%')
                || comb.contains("porcentaje")
                || comb.contains("relacion")
                || comb.contains("mediana")
                || comb.contains("relativa")
                || comb.contains("relativo")
            {
                continue;
            }

            if c < c_e {
                let dice_ent = comb.contains("entidad");
                let dice_mun = comb.contains("municipio")
                    || comb.contains("delegacion")
                    || comb.contains("demarcacion");

                if dice_ent && dice_mun {
                    c_ent_mun = Some(c);
                } else if c_ent.is_none() && dice_ent {
                    c_ent = Some(c);
                } else if c_mun.is_none() && dice_mun {
                    c_mun = Some(c);
                } else if c_tam.is_none()
                    && comb.contains("tamano")
                    && comb.contains("localidad")
                {
                    c_tam = Some(c);
                }
            } else if c > c_e {
                if c_tot.is_none()
                    && (comb == "total"
                        || comb.contains("poblacion total")
                        || comb.starts_with("total "))
                {
                    c_tot = Some(c);
                } else if c_hom.is_none() && comb.contains("hombres") {
                    c_hom = Some(c);
                } else if c_muj.is_none() && comb.contains("mujeres") {
                    c_muj = Some(c);
                }
            }
        }

        // Si solo existe una columna geo antes de c_edad y estamos en archivo estatal (cve_ent != "00"),
        // tratarla como columna combinada Entidad/Municipio para no perder claves municipales "001 ..."
        if c_ent_mun.is_none() && c_ent.is_some() && c_mun.is_none() && cve_ent_esperada != "00" {
            c_ent_mun = c_ent;
            c_ent = None;
        }

        col_edad = Some(c_e);
        col_ent = c_ent;
        col_mun = c_mun;
        col_ent_mun = c_ent_mun;
        col_tam_loc = c_tam;
        col_tot = c_tot;
        col_hom = c_hom;
        col_muj = c_muj;
        fila_header = Some(r);
        fila_inicio_datos = fin_hdr + 1;
        break;
    }

    let (Some(_), Some(c_edad)) = (fila_header, col_edad) else {
        return None;
    };

    let c_tot = col_tot.unwrap_or(c_edad + 1);
    let c_hom = col_hom.unwrap_or(c_tot + 1);
    let c_muj = col_muj.unwrap_or(c_hom + 1);

    let mut mapa: MapaTabuladoEntidad = HashMap::new();
    let mut ent_actual = if cve_ent_esperada == "00" {
        "00".to_string()
    } else {
        cve_ent_esperada.to_string()
    };
    let mut mun_actual = "000".to_string();
    let mut entro_a_municipios = false;
    let mut tam_loc_actual = "total".to_string();

    for row in filas.iter().skip(fila_inicio_datos) {
        if let Some(cem) = col_ent_mun {
            let txt_em = row.get(cem).map(celda_a_texto).unwrap_or_default();
            if !txt_em.is_empty() {
                let tiene_est = mapa.contains_key(cve_ent_esperada);
                let _ = actualizar_geo_desde_celda_combinada(
                    &txt_em,
                    cve_ent_esperada,
                    catalogo,
                    &mut ent_actual,
                    &mut mun_actual,
                    &mut entro_a_municipios,
                    tiene_est,
                );
            }
        } else {
            if let Some(ce) = col_ent {
                let txt_e = row.get(ce).map(celda_a_texto).unwrap_or_default();
                let norm_e = normalizar_texto(&txt_e);
                if !txt_e.is_empty() {
                    if norm_e.contains("estados unidos mexicanos")
                        || norm_e == "total"
                        || norm_e.starts_with("00 ")
                    {
                        if ent_actual != "00" {
                            ent_actual = "00".to_string();
                            mun_actual = "000".to_string();
                        }
                    } else if let Some(cl) = extraer_clave_entidad(&txt_e) {
                        if ent_actual != cl {
                            ent_actual = cl;
                            mun_actual = "000".to_string();
                        }
                    }
                }
            }

            if let Some(cm) = col_mun {
                let txt_m = row.get(cm).map(celda_a_texto).unwrap_or_default();
                let norm_m = normalizar_texto(&txt_m);
                if !txt_m.is_empty() {
                    if norm_m == "total"
                        || norm_m.starts_with("total ")
                        || norm_m.starts_with("000 ")
                    {
                        mun_actual = "000".to_string();
                    } else if let Some(cl) = extraer_clave_municipio_flexible(&txt_m, &ent_actual) {
                        mun_actual = cl;
                    } else if let Some(cl) = catalogo.municipios.get(&norm_m) {
                        mun_actual = cl.clone();
                    }
                }
            }
        }

        if let Some(ctl) = col_tam_loc {
            let txt_tl = row.get(ctl).map(celda_a_texto).unwrap_or_default();
            if !txt_tl.is_empty() {
                tam_loc_actual = normalizar_texto(&txt_tl);
            }
            if tam_loc_actual != "total" && !tam_loc_actual.starts_with("total ") {
                continue;
            }
        }

        let txt_edad = row.get(c_edad).map(celda_a_texto).unwrap_or_default();
        let Some(clave_grupo) = clasificar_grupo_edad(&txt_edad) else {
            continue;
        };

        let Some(val_tot) = row.get(c_tot).and_then(celda_a_numero) else {
            continue;
        };
        let val_hom = row.get(c_hom).and_then(celda_a_numero);
        let val_muj = row.get(c_muj).and_then(celda_a_numero);

        let tiene_nivel_mun = col_mun.is_some() || col_ent_mun.is_some();
        let cvegeo = if ent_actual == "00" {
            "00".to_string()
        } else if !tiene_nivel_mun || mun_actual == "000" {
            ent_actual.clone()
        } else {
            format!("{}{}", ent_actual, mun_actual)
        };

        let entry = mapa.entry(cvegeo).or_default();
        if clave_grupo == "TOTAL" {
            entry.entry("1002000001".to_string()).or_insert(val_tot);
            if let Some(h) = val_hom {
                entry.entry("1002000002".to_string()).or_insert(h);
            }
            if let Some(m) = val_muj {
                entry.entry("1002000003".to_string()).or_insert(m);
            }
        } else {
            entry.entry(clave_grupo.to_string()).or_insert(val_tot);
        }
    }

    if mapa.is_empty() {
        None
    } else {
        let tiene_muns =
            col_mun.is_some() || col_ent_mun.is_some() || mapa.keys().any(|k| k.len() == 5);
        Some((mapa, tiene_muns, col_tam_loc.is_some()))
    }
}

/// FORMATO C (Horizontal / Ancho — CPV 2010 `01_02B_MUNICIPAL` y CPV 2000/1990):
/// Municipios y Sexo vienen en filas, mientras que los 21 grupos quinquenales (`00-04 años`,
/// `05-09 años`, ..., `100 años y más`) son columnas en el encabezado.
fn parsear_hoja_grupos_en_columnas(
    filas: &[&[Data]],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
) -> Option<(MapaTabuladoEntidad, bool, bool)> {
    if filas.len() < 6 {
        return None;
    }

    let limite = filas.len().min(22);
    let mut fila_header_edad: Option<usize> = None;
    let mut cols_edad: Vec<(usize, &'static str)> = Vec::new();
    let mut col_total_val: Option<usize> = None;

    for r in 0..limite {
        let mut encontradas: Vec<(usize, &'static str)> = Vec::new();
        for (c, cell) in filas[r].iter().enumerate() {
            let txt = celda_a_texto(cell);
            if let Some(clave) = clasificar_grupo_edad(&txt) {
                if clave.starts_with("RANGOS_EDAD:") {
                    encontradas.push((c, clave));
                }
            }
        }

        if encontradas.len() >= 5 {
            fila_header_edad = Some(r);
            cols_edad = encontradas;
            let primera_col_edad = cols_edad[0].0;

            // Buscar columna "Total" (población total) justo antes de la primera columna de edad
            for c in (0..primera_col_edad).rev() {
                let mut comb = String::new();
                for hr in r.saturating_sub(2)..=r {
                    if let Some(cell) = filas[hr].get(c) {
                        let t = normalizar_texto(&celda_a_texto(cell));
                        if !t.is_empty() {
                            if !comb.is_empty() {
                                comb.push(' ');
                            }
                            comb.push_str(&t);
                        }
                    }
                }
                if comb == "total"
                    || comb.contains("poblacion total")
                    || comb.starts_with("total ")
                {
                    col_total_val = Some(c);
                    break;
                }
            }
            break;
        }
    }

    let r_edad = fila_header_edad?;
    let primera_col_num = col_total_val.unwrap_or(cols_edad[0].0);
    if primera_col_num == 0 {
        return None;
    }

    // Identificar columnas geográficas y de sexo a la izquierda de los números
    let mut col_ent: Option<usize> = None;
    let mut col_mun: Option<usize> = None;
    let mut col_ent_mun: Option<usize> = None;
    let mut col_sexo: Option<usize> = None;
    let mut col_tam_loc: Option<usize> = None;

    let r_ini_hdr = r_edad.saturating_sub(3);
    for c in 0..primera_col_num {
        let mut partes = Vec::new();
        for hr in r_ini_hdr..=r_edad {
            if let Some(cell) = filas[hr].get(c) {
                let t = normalizar_texto(&celda_a_texto(cell));
                if !t.is_empty() {
                    partes.push(t);
                }
            }
        }
        let comb = partes.join(" ");
        let dice_ent = comb.contains("entidad");
        let dice_mun = comb.contains("municipio")
            || comb.contains("delegacion")
            || comb.contains("demarcacion");

        if dice_ent && dice_mun {
            col_ent_mun = Some(c);
        } else if col_ent.is_none() && dice_ent {
            col_ent = Some(c);
        } else if col_mun.is_none() && dice_mun {
            col_mun = Some(c);
        } else if col_sexo.is_none() && comb.contains("sexo") {
            col_sexo = Some(c);
        } else if col_tam_loc.is_none()
            && comb.contains("tamano")
            && comb.contains("localidad")
        {
            col_tam_loc = Some(c);
        }
    }

    if col_ent_mun.is_none() && col_ent.is_none() && col_mun.is_none() {
        col_ent_mun = Some(0);
    } else if col_ent_mun.is_none() && col_ent.is_some() && col_mun.is_none() && cve_ent_esperada != "00" {
        col_ent_mun = col_ent;
        col_ent = None;
    }

    // Avanzar si hay una fila extra de subencabezado debajo de r_edad
    let mut fila_inicio_datos = r_edad + 1;
    if let Some(f_next) = filas.get(fila_inicio_datos) {
        let tiene_nums = cols_edad
            .iter()
            .take(5)
            .any(|(c, _)| f_next.get(*c).and_then(celda_a_numero).is_some());
        if !tiene_nums {
            fila_inicio_datos += 1;
        }
    }

    let mut mapa: MapaTabuladoEntidad = HashMap::new();
    let mut ent_actual = if cve_ent_esperada == "00" {
        "00".to_string()
    } else {
        cve_ent_esperada.to_string()
    };
    let mut mun_actual = "000".to_string();
    let mut entro_a_municipios = false;
    let mut sexo_actual = "total".to_string();
    let mut tam_loc_actual = "total".to_string();

    for row in filas.iter().skip(fila_inicio_datos) {
        let mut cambio_geo = false;

        if let Some(cem) = col_ent_mun {
            let txt_em = row.get(cem).map(celda_a_texto).unwrap_or_default();
            let norm_em = normalizar_texto(&txt_em);
            if norm_em == "hombres" || norm_em == "mujeres" {
                sexo_actual = norm_em;
            } else if !txt_em.is_empty() {
                if norm_em == "total" && col_sexo.is_none() && entro_a_municipios {
                    sexo_actual = "total".to_string();
                } else {
                    let tiene_est = mapa.contains_key(cve_ent_esperada);
                    if actualizar_geo_desde_celda_combinada(
                        &txt_em,
                        cve_ent_esperada,
                        catalogo,
                        &mut ent_actual,
                        &mut mun_actual,
                        &mut entro_a_municipios,
                        tiene_est,
                    ) {
                        cambio_geo = true;
                        sexo_actual = "total".to_string();
                    }
                }
            }
        } else {
            if let Some(ce) = col_ent {
                let txt_e = row.get(ce).map(celda_a_texto).unwrap_or_default();
                let norm_e = normalizar_texto(&txt_e);
                if !txt_e.is_empty() {
                    if norm_e.contains("estados unidos mexicanos")
                        || norm_e == "total"
                        || norm_e.starts_with("00 ")
                    {
                        ent_actual = "00".to_string();
                        mun_actual = "000".to_string();
                        cambio_geo = true;
                    } else if let Some(cl) = extraer_clave_entidad(&txt_e) {
                        if ent_actual != cl {
                            ent_actual = cl;
                            mun_actual = "000".to_string();
                            cambio_geo = true;
                        }
                    }
                }
            }

            if let Some(cm) = col_mun {
                let txt_m = row.get(cm).map(celda_a_texto).unwrap_or_default();
                let norm_m = normalizar_texto(&txt_m);
                if !txt_m.is_empty() {
                    if norm_m == "total"
                        || norm_m.starts_with("total ")
                        || norm_m.starts_with("000 ")
                    {
                        mun_actual = "000".to_string();
                        cambio_geo = true;
                    } else if let Some(cl) = extraer_clave_municipio_flexible(&txt_m, &ent_actual) {
                        mun_actual = cl;
                        entro_a_municipios = true;
                        cambio_geo = true;
                    } else if let Some(cl) = catalogo.municipios.get(&norm_m) {
                        mun_actual = cl.clone();
                        entro_a_municipios = true;
                        cambio_geo = true;
                    }
                }
            }
            if cambio_geo {
                sexo_actual = "total".to_string();
            }
        }

        if let Some(cs) = col_sexo {
            let txt_s = row.get(cs).map(celda_a_texto).unwrap_or_default();
            let norm_s = normalizar_texto(&txt_s);
            if !norm_s.is_empty() {
                if norm_s.contains("hombre") {
                    sexo_actual = "hombres".to_string();
                } else if norm_s.contains("mujer") {
                    sexo_actual = "mujeres".to_string();
                } else if norm_s.contains("total") || norm_s.contains("ambos") {
                    sexo_actual = "total".to_string();
                }
            }
        }

        if let Some(ctl) = col_tam_loc {
            let txt_tl = row.get(ctl).map(celda_a_texto).unwrap_or_default();
            if !txt_tl.is_empty() {
                tam_loc_actual = normalizar_texto(&txt_tl);
            }
            if tam_loc_actual != "total" && !tam_loc_actual.starts_with("total ") {
                continue;
            }
        }

        let tiene_algun_num = cols_edad
            .iter()
            .any(|(c, _)| row.get(*c).and_then(celda_a_numero).is_some());
        if !tiene_algun_num {
            continue;
        }

        let cvegeo = if ent_actual == "00" {
            "00".to_string()
        } else if mun_actual == "000" {
            ent_actual.clone()
        } else {
            format!("{}{}", ent_actual, mun_actual)
        };

        let val_tot_fila = col_total_val
            .and_then(|ct| row.get(ct).and_then(celda_a_numero))
            .unwrap_or_else(|| {
                cols_edad
                    .iter()
                    .filter_map(|(c, _)| row.get(*c).and_then(celda_a_numero))
                    .sum()
            });

        let entry = mapa.entry(cvegeo).or_default();
        if sexo_actual == "hombres" {
            if val_tot_fila > 0.0 {
                entry.entry("1002000002".to_string()).or_insert(val_tot_fila);
            }
        } else if sexo_actual == "mujeres" {
            if val_tot_fila > 0.0 {
                entry.entry("1002000003".to_string()).or_insert(val_tot_fila);
            }
        } else {
            if val_tot_fila > 0.0 {
                entry.entry("1002000001".to_string()).or_insert(val_tot_fila);
            }
            for &(c_idx, clave_rango) in &cols_edad {
                if let Some(val) = row.get(c_idx).and_then(celda_a_numero) {
                    entry.entry(clave_rango.to_string()).or_insert(val);
                }
            }
        }
    }

    if mapa.is_empty() {
        None
    } else {
        let tiene_muns = mapa.keys().any(|k| k.len() == 5);
        Some((mapa, tiene_muns, col_tam_loc.is_some()))
    }
}

/// FORMATO B (Columna 0 combinada — CPV 2000 y 1990):
/// Entidad/Municipio y Grupos quinquenales aparecen apilados en la misma columna 0.
fn parsear_hoja_columna_combinada(
    filas: &[&[Data]],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
) -> Option<(MapaTabuladoEntidad, bool, bool)> {
    if filas.len() < 8 {
        return None;
    }

    let mut tiene_tam_loc = false;
    let mut es_hoja_municipal = false;
    let mut col_label: Option<usize> = None;
    let mut fila_inicio_datos: usize = 0;
    let mut col_tot: Option<usize> = None;
    let mut col_hom: Option<usize> = None;
    let mut col_muj: Option<usize> = None;

    let limite = filas.len().min(22);
    for r in 0..limite {
        let textos_r: Vec<String> = filas[r]
            .iter()
            .map(|c| normalizar_texto(&celda_a_texto(c)))
            .collect();

        for t in &textos_r {
            if t.contains("tamano de localidad") || t.contains("tamano de la localidad") {
                tiene_tam_loc = true;
            }
            if t.contains("por municipio") || t.contains("delegacion") {
                es_hoja_municipal = true;
            }
        }

        let no_vacias_r = textos_r.iter().filter(|t| !t.is_empty()).count();
        let no_vacias_next = filas
            .get(r + 1)
            .map(|f| {
                f.iter()
                    .filter(|c| !normalizar_texto(&celda_a_texto(c)).is_empty())
                    .count()
            })
            .unwrap_or(0);
        if no_vacias_r < 2 && no_vacias_next < 2 {
            continue;
        }

        let idx_lbl = textos_r.iter().position(|t| {
            !t.is_empty()
                && !t.contains("poblacion total por")
                && (((t.contains("municipio")
                    || t.contains("entidad")
                    || t.contains("delegacion"))
                    && (t.contains("edad") || t.contains("quinquenal")))
                    || (t.contains("edad desplegada") && t.contains("quinquenal")))
        });

        let Some(c_l) = idx_lbl else {
            continue;
        };

        if textos_r[c_l].contains("municipio") || textos_r[c_l].contains("delegacion") {
            es_hoja_municipal = true;
        }

        let mut fin_hdr = r;
        if let Some(f1) = filas.get(r + 1) {
            if !es_fila_de_datos(f1, c_l) {
                fin_hdr = r + 1;
                if let Some(f2) = filas.get(r + 2) {
                    if !es_fila_de_datos(f2, c_l) {
                        fin_hdr = r + 2;
                    }
                }
            }
        }

        let ncols = (r..=fin_hdr)
            .map(|idx| filas[idx].len())
            .max()
            .unwrap_or(0);

        let mut c_tot = None;
        let mut c_hom = None;
        let mut c_muj = None;

        let mut padre_col: Vec<String> = vec![String::new(); ncols];
        let mut ultimo_padre = String::new();
        for c in 0..ncols {
            let t = filas[r]
                .get(c)
                .map(|x| normalizar_texto(&celda_a_texto(x)))
                .unwrap_or_default();
            if !t.is_empty() {
                ultimo_padre = t;
            }
            padre_col[c] = ultimo_padre.clone();
        }

        for c in (c_l + 1)..ncols {
            let mut partes = vec![padre_col[c].clone()];
            for idx in (r + 1)..=fin_hdr {
                if let Some(cell) = filas[idx].get(c) {
                    let t = normalizar_texto(&celda_a_texto(cell));
                    if !t.is_empty() {
                        partes.push(t);
                    }
                }
            }
            let comb = partes.join(" ");
            if comb.contains('%')
                || comb.contains("porcentaje")
                || comb.contains("relativa")
                || comb.contains("relativo")
                || comb.contains("indice")
                || comb.contains("mediana")
                || comb.contains("relacion")
            {
                continue;
            }

            if c_tot.is_none()
                && (comb.contains("poblacion total")
                    || comb == "total"
                    || comb.starts_with("total ")
                    || comb.contains("total absoluto"))
            {
                c_tot = Some(c);
            } else if c_hom.is_none() && comb.contains("hombres") {
                c_hom = Some(c);
            } else if c_muj.is_none() && comb.contains("mujeres") {
                c_muj = Some(c);
            }
        }

        col_label = Some(c_l);
        col_tot = c_tot;
        col_hom = c_hom;
        col_muj = c_muj;
        fila_inicio_datos = fin_hdr + 1;
        break;
    }

    let Some(c_lbl) = col_label else {
        return None;
    };

    let c_tot = col_tot.unwrap_or(c_lbl + 1);
    let c_hom = col_hom.unwrap_or(c_tot + 1);
    let c_muj = col_muj.unwrap_or(c_hom + 1);

    let mut mapa: MapaTabuladoEntidad = HashMap::new();
    let mut ent_actual = if cve_ent_esperada == "00" {
        "00".to_string()
    } else {
        cve_ent_esperada.to_string()
    };
    let mut mun_actual = "000".to_string();
    let mut entro_a_municipios = false;
    let mut en_subbloque_tam_loc = false;

    for row in filas.iter().skip(fila_inicio_datos) {
        let txt = row.get(c_lbl).map(celda_a_texto).unwrap_or_default();
        if txt.is_empty() {
            continue;
        }
        let norm = normalizar_texto(&txt);
        if norm.contains("fuente") || norm.contains("nota") || norm.contains("continua") {
            continue;
        }

        if tiene_tam_loc
            && (norm.contains("habitantes")
                || norm.contains("localidades de")
                || norm.contains("1 a 2 499")
                || norm.contains("2 500 a"))
        {
            en_subbloque_tam_loc = true;
            continue;
        }

        let val_tot_opt = row.get(c_tot).and_then(celda_a_numero);
        let val_hom_opt = row.get(c_hom).and_then(celda_a_numero);
        let val_muj_opt = row.get(c_muj).and_then(celda_a_numero);

        if let Some(clave_grupo) = clasificar_grupo_edad(&txt) {
            if en_subbloque_tam_loc && clave_grupo != "TOTAL" {
                continue;
            }
            if clave_grupo == "TOTAL" {
                en_subbloque_tam_loc = false;
            }
            let Some(val_tot) = val_tot_opt else {
                continue;
            };
            let cvegeo = if ent_actual == "00" {
                "00".to_string()
            } else if mun_actual == "000" {
                ent_actual.clone()
            } else {
                format!("{}{}", ent_actual, mun_actual)
            };
            let entry = mapa.entry(cvegeo).or_default();
            if clave_grupo == "TOTAL" {
                entry.entry("1002000001".to_string()).or_insert(val_tot);
                if let Some(h) = val_hom_opt {
                    entry.entry("1002000002".to_string()).or_insert(h);
                }
                if let Some(m) = val_muj_opt {
                    entry.entry("1002000003".to_string()).or_insert(m);
                }
            } else {
                entry.entry(clave_grupo.to_string()).or_insert(val_tot);
            }
            continue;
        }

        if es_etiqueta_edad_desplegada(&txt) {
            continue;
        }

        let tiene_est = mapa.contains_key(cve_ent_esperada);
        let cambio_geo = actualizar_geo_desde_celda_combinada(
            &txt,
            cve_ent_esperada,
            catalogo,
            &mut ent_actual,
            &mut mun_actual,
            &mut entro_a_municipios,
            tiene_est,
        );

        if cambio_geo {
            en_subbloque_tam_loc = false;
            if let Some(val_tot) = val_tot_opt {
                let cvegeo = if ent_actual == "00" {
                    "00".to_string()
                } else if mun_actual == "000" {
                    ent_actual.clone()
                } else {
                    format!("{}{}", ent_actual, mun_actual)
                };
                let entry = mapa.entry(cvegeo).or_default();
                entry.entry("1002000001".to_string()).or_insert(val_tot);
                if let Some(h) = val_hom_opt {
                    entry.entry("1002000002".to_string()).or_insert(h);
                }
                if let Some(m) = val_muj_opt {
                    entry.entry("1002000003".to_string()).or_insert(m);
                }
            }
        }
    }

    if mapa.is_empty() {
        None
    } else {
        let tiene_muns_reales = mapa.keys().any(|k| k.len() == 5);
        Some((mapa, es_hoja_municipal || tiene_muns_reales, tiene_tam_loc))
    }
}

fn puntuar_mapa_hoja(
    mapa_hoja: &MapaTabuladoEntidad,
    tiene_mun: bool,
    tiene_tam: bool,
    cve_ent_esperada: &str,
) -> usize {
    let total_rangos: usize = mapa_hoja
        .values()
        .map(|m| m.keys().filter(|k| k.starts_with("RANGOS_EDAD:")).count())
        .sum();
    if total_rangos == 0 {
        return 0;
    }
    let total_muns: usize = mapa_hoja.keys().filter(|k| k.len() == 5).count();
    let mut puntaje = total_rangos * 10 + total_muns * 1000;
    if tiene_mun && cve_ent_esperada != "00" {
        puntaje += 5000;
    }
    if !tiene_tam {
        puntaje += 500;
    }
    puntaje
}

fn parsear_excel_tabulado(
    bytes: &[u8],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
) -> Result<MapaTabuladoEntidad, String> {
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes.to_vec()))
        .map_err(|e| format!("No se pudo abrir el Excel del INEGI: {}", e))?;

    let hojas = workbook.sheet_names();
    let mut candidatas: Vec<(usize, MapaTabuladoEntidad)> = Vec::new();

    for nombre_hoja in hojas {
        let low = normalizar_texto(&nombre_hoja);
        if low.contains("indice") || low.contains("nota") || low.contains("glosario") {
            continue;
        }

        let Ok(range) = workbook.worksheet_range(&nombre_hoja) else {
            continue;
        };
        let filas: Vec<&[Data]> = range.rows().collect();

        // Probar los 3 formatos en cada hoja y conservar el que extraiga más municipios + rangos
        let intentos = [
            parsear_hoja_columnas_separadas(&filas, cve_ent_esperada, catalogo),
            parsear_hoja_grupos_en_columnas(&filas, cve_ent_esperada, catalogo),
            parsear_hoja_columna_combinada(&filas, cve_ent_esperada, catalogo),
        ];

        let mut mejor_hoja: Option<(usize, MapaTabuladoEntidad)> = None;
        for res in intentos.into_iter().flatten() {
            let (m, tiene_mun, tiene_tam) = res;
            let pts = puntuar_mapa_hoja(&m, tiene_mun, tiene_tam, cve_ent_esperada);
            if pts > 0 {
                if mejor_hoja.as_ref().map(|(p, _)| pts > *p).unwrap_or(true) {
                    mejor_hoja = Some((pts, m));
                }
            }
        }

        if let Some(best) = mejor_hoja {
            candidatas.push(best);
        }
    }

    if candidatas.is_empty() {
        return Err("No se encontraron grupos quinquenales en el Excel.".into());
    }

    candidatas.sort_by(|a, b| b.0.cmp(&a.0));
    let mut mapa_final: MapaTabuladoEntidad = HashMap::new();
    for (_, mapa_hoja) in candidatas {
        for (geo, valores) in mapa_hoja {
            let entry = mapa_final.entry(geo).or_default();
            for (ind_id, val) in valores {
                entry.entry(ind_id).or_insert(val);
            }
        }
    }

    Ok(mapa_final)
}

fn parsear_archivo_tabulado(
    bytes: &[u8],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
) -> Result<MapaTabuladoEntidad, String> {
    if let Ok(m) = parsear_excel_tabulado(bytes, cve_ent_esperada, catalogo) {
        return Ok(m);
    }

    if bytes.starts_with(b"PK\x03\x04") {
        if let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) {
            let mut acumulado: MapaTabuladoEntidad = HashMap::new();
            for i in 0..archive.len() {
                let Ok(mut f) = archive.by_index(i) else {
                    continue;
                };
                let nombre = f.name().to_lowercase();
                if !nombre.ends_with(".xlsx") && !nombre.ends_with(".xls") {
                    continue;
                }
                let mut inner = Vec::new();
                if f.read_to_end(&mut inner).is_ok() {
                    if let Ok(m) = parsear_excel_tabulado(&inner, cve_ent_esperada, catalogo) {
                        for (geo, vals) in m {
                            let e = acumulado.entry(geo).or_default();
                            for (k, v) in vals {
                                e.entry(k).or_insert(v);
                            }
                        }
                    }
                }
            }
            if !acumulado.is_empty() {
                return Ok(acumulado);
            }
        }
    }

    Err("Archivo tabulado sin tabla quinquenal reconocible.".into())
}

async fn descargar_excel_si_valido(
    client: &reqwest::Client,
    url: &str,
    timeout_segs: u64,
    ruta_tmp: &PathBuf,
) -> Option<Vec<u8>> {
    if let Ok(resp) = client
        .get(url)
        .timeout(Duration::from_secs(timeout_segs))
        .send()
        .await
    {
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
                if es_archivo_excel_o_zip(&vec_b) {
                    return Some(vec_b);
                }
            }
        } else if status.as_u16() == 403 {
            if let Some(vec_b) = intentar_curl_bytes(url, ruta_tmp) {
                if es_archivo_excel_o_zip(&vec_b) {
                    return Some(vec_b);
                }
            }
        }
    }
    None
}

async fn obtener_tabulado_estado(
    db_path: &PathBuf,
    client: &reqwest::Client,
    cve_ent: &str,
    periodo: i32,
) -> Option<MapaTabuladoEntidad> {
    let ent_key = if cve_ent.trim().is_empty() {
        "00".to_string()
    } else {
        cve_ent.trim().to_string()
    };
    let llave = (ent_key.clone(), periodo);

    let cache = CACHE_TABULADO.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached_opt) = guard.get(&llave) {
            return cached_opt.clone();
        }
    }

    let urls = urls_tabulado_candidatas(&ent_key, periodo);
    if urls.is_empty() {
        if let Ok(mut guard) = cache.lock() {
            guard.insert(llave, None);
        }
        return None;
    }

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_cpv_tabulados");
    let _ = fs::create_dir_all(&cache_dir);

    let mut bytes_excel: Option<Vec<u8>> = None;
    for ext in ["xlsx", "xls", "zip"] {
        let ruta_local = cache_dir.join(format!("cpv_{}_{}.{}", periodo, ent_key, ext));
        if let Ok(b) = fs::read(&ruta_local) {
            if es_archivo_excel_o_zip(&b) {
                bytes_excel = Some(b);
                break;
            }
        }
    }

    if bytes_excel.is_none() {
        let ruta_tmp = cache_dir.join(format!("cpv_{}_{}.tmp", periodo, ent_key));
        let timeout_probe = if periodo >= 2010 { 45 } else { 12 };

        // 1. Intento directo sobre rutas oficiales
        for (url, ext) in urls {
            if let Some(vec_b) =
                descargar_excel_si_valido(client, &url, timeout_probe, &ruta_tmp).await
            {
                let ruta_local = cache_dir.join(format!("cpv_{}_{}.{}", periodo, ent_key, ext));
                let _ = fs::write(&ruta_local, &vec_b);
                bytes_excel = Some(vec_b);
                break;
            }
        }

        // 2. Descubrimiento dinámico de enlace en el portal del INEGI para 1990 / 2000
        if bytes_excel.is_none() && matches!(periodo, 1990 | 2000) {
            let pagina = format!("https://www.inegi.org.mx/programas/ccpv/{}/", periodo);
            let abrevs = abreviaturas_cpv_historico(&ent_key);
            if let Ok(resp) = client
                .get(&pagina)
                .timeout(Duration::from_secs(15))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(html) = resp.text().await {
                        for (url_desc, ext) in
                            extraer_links_tabulados_de_html(&html, abrevs, &ent_key)
                        {
                            if let Some(vec_b) =
                                descargar_excel_si_valido(client, &url_desc, 25, &ruta_tmp).await
                            {
                                let ruta_local =
                                    cache_dir.join(format!("cpv_{}_{}.{}", periodo, ent_key, ext));
                                let _ = fs::write(&ruta_local, &vec_b);
                                bytes_excel = Some(vec_b);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    let resultado = match bytes_excel {
        Some(ref bytes) => {
            let catalogo = cargar_catalogo_nombres_geo(db_path, &ent_key);
            match parsear_archivo_tabulado(bytes, &ent_key, &catalogo) {
                Ok(m) => {
                    let muns_ok = m.keys().filter(|k| k.len() == 5).count();
                    if ent_key != "00" && muns_ok == 0 {
                        registrar_diagnostico(format!(
                            "Tabulado {} de ent {} solo extrajo nivel estatal (0 municipios)",
                            periodo, ent_key
                        ));
                    }
                    Some(m)
                }
                Err(e) => {
                    registrar_diagnostico(format!(
                        "Tabulado {} de ent {} no parseado: {}",
                        periodo, ent_key, e
                    ));
                    None
                }
            }
        }
        None => {
            registrar_diagnostico(format!(
                "Sin archivo tabulado Excel para CPV {} ent {} (usando BISE)",
                periodo, ent_key
            ));
            None
        }
    };

    if let Ok(mut guard) = cache.lock() {
        guard.insert(llave, resultado.clone());
    }

    resultado
}

// =============================================================================
// RESPALDO HISTÓRICO BISE 2.0 (CLIENTE LIMPIO + CLAVE CORTA Y LARGA)
// =============================================================================

fn geos_bise_candidatas(cvegeo: &str) -> Vec<String> {
    let limpio = cvegeo.trim();
    let preferir_largo = PREFERIR_GEO_LARGO_BISE.load(Ordering::Relaxed);

    if limpio == "00" || limpio.is_empty() || limpio == "0" {
        if preferir_largo {
            vec!["0700".to_string(), "00".to_string(), "0".to_string()]
        } else {
            vec!["00".to_string(), "0".to_string(), "0700".to_string()]
        }
    } else if limpio.len() == 2 && limpio.is_ascii() {
        let largo = format!("070000{}", limpio);
        if preferir_largo {
            vec![largo, limpio.to_string()]
        } else {
            vec![limpio.to_string(), largo]
        }
    } else if limpio.len() == 5 && limpio.is_ascii() {
        let largo = format!("070000{}0{}", &limpio[0..2], &limpio[2..5]);
        if preferir_largo {
            vec![largo, limpio.to_string()]
        } else {
            vec![limpio.to_string(), largo]
        }
    } else {
        vec![limpio.to_string()]
    }
}

fn parsear_valor_obs(obs: &Value) -> Option<f64> {
    let v = obs.get("OBS_VALUE")?;
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if let Some(s) = v.as_str() {
        let limpio = s.trim().replace(',', "");
        if limpio.is_empty() || limpio == "*" || limpio.eq_ignore_ascii_case("N/D") {
            return None;
        }
        return limpio.parse::<f64>().ok();
    }
    None
}

fn parsear_anio_obs(obs: &Value) -> Option<i32> {
    let tp = obs.get("TIME_PERIOD")?;
    if let Some(n) = tp.as_i64() {
        return Some(n as i32);
    }
    if let Some(s) = tp.as_str() {
        let digitos: String = s.trim().chars().take_while(|c| c.is_ascii_digit()).collect();
        if digitos.len() == 4 {
            return digitos.parse::<i32>().ok();
        }
    }
    None
}

fn absorber_json_bise(body: &str, destino_mapa: &mut MapaBiseGeo) -> (usize, BTreeSet<i32>) {
    let limpio = body.trim_start_matches('\u{FEFF}').trim();
    let Ok(parsed) = serde_json::from_str::<Value>(limpio) else {
        return (0, BTreeSet::new());
    };

    let mut cargadas = 0usize;
    let mut anios_vistos = BTreeSet::new();

    let series_opt = parsed
        .get("Series")
        .or_else(|| parsed.get("series"))
        .and_then(|s| s.as_array());

    if let Some(series_arr) = series_opt {
        for serie in series_arr {
            let ind_id = serie
                .get("INDICADOR")
                .or_else(|| serie.get("INDICATOR"))
                .or_else(|| serie.get("indicator"))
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

            let obs_opt = serie
                .get("OBSERVATIONS")
                .or_else(|| serie.get("observations"))
                .and_then(|o| o.as_array());

            if let Some(obs_arr) = obs_opt {
                let mut por_anio: HashMap<i32, f64> = HashMap::new();
                if let Some(prev) = destino_mapa.get(&ind_id) {
                    for &(a, v) in prev {
                        por_anio.insert(a, v);
                    }
                }

                let mut nuevas = 0;
                for obs in obs_arr {
                    if let Some(anio) = parsear_anio_obs(obs) {
                        anios_vistos.insert(anio);
                        if anio % 10 != 5 {
                            if let Some(val) = parsear_valor_obs(obs) {
                                por_anio.insert(anio, val);
                                nuevas += 1;
                            }
                        }
                    }
                }

                if nuevas > 0 {
                    let mut vec_obs: Vec<(i32, f64)> = por_anio.into_iter().collect();
                    vec_obs.sort_by_key(|(a, _)| *a);
                    destino_mapa.insert(ind_id, vec_obs);
                    cargadas += 1;
                }
            }
        }
    }

    (cargadas, anios_vistos)
}

async fn consultar_chunk_bise_historico(
    client_bise: &reqwest::Client,
    ids: &[&str],
    cvegeo: &str,
    token: &str,
    requiere_historico: bool,
    ruta_tmp: &PathBuf,
    mapa: &mut MapaBiseGeo,
) -> Result<(usize, bool, BTreeSet<i32>), String> {
    let ids_csv = ids.join(",");
    let modos: &[&str] = if requiere_historico {
        &["false"]
    } else {
        &["false", "true"]
    };

    let mut ultimo_estado = String::new();
    let mut todos_anios = BTreeSet::new();

    for geo_bise in geos_bise_candidatas(cvegeo) {
        for &solo_reciente in modos {
            let url = format!(
                "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
                ids_csv, geo_bise, solo_reciente, token
            );

            for intento in 0..2 {
                match client_bise.get(&url).send().await {
                    Ok(resp) => {
                        let code = resp.status().as_u16();
                        if code == 401 {
                            return Err("Token BISE inválido o no autorizado (HTTP 401).".into());
                        }
                        if code == 429 || code >= 500 {
                            ultimo_estado = format!("HTTP {} en geo {}", code, geo_bise);
                            if intento == 0 {
                                tokio::time::sleep(Duration::from_millis(600)).await;
                                continue;
                            }
                            break;
                        }
                        if code == 403 {
                            if let Some(bytes_curl) = intentar_curl_bytes(&url, ruta_tmp) {
                                let txt = String::from_utf8_lossy(&bytes_curl);
                                let (n, anios) = absorber_json_bise(&txt, mapa);
                                todos_anios.extend(anios);
                                if n > 0 {
                                    if geo_bise.starts_with("0700") {
                                        PREFERIR_GEO_LARGO_BISE.store(true, Ordering::Relaxed);
                                    }
                                    return Ok((n, true, todos_anios));
                                }
                            }
                            ultimo_estado = format!("HTTP 403 en geo {}", geo_bise);
                            break;
                        }
                        if resp.status().is_success() {
                            if let Ok(body) = resp.text().await {
                                let (n, anios) = absorber_json_bise(&body, mapa);
                                todos_anios.extend(anios);
                                if n > 0 {
                                    if geo_bise.starts_with("0700") {
                                        PREFERIR_GEO_LARGO_BISE.store(true, Ordering::Relaxed);
                                    }
                                    return Ok((n, true, todos_anios));
                                }
                                let snippet: String = body
                                    .trim_start_matches('\u{FEFF}')
                                    .trim()
                                    .chars()
                                    .take(70)
                                    .collect();
                                ultimo_estado = format!(
                                    "HTTP 200 sin series en geo {} ({})",
                                    geo_bise, snippet
                                );
                            }
                            break;
                        } else {
                            ultimo_estado = format!("HTTP {} en geo {}", code, geo_bise);
                            break;
                        }
                    }
                    Err(e) => {
                        ultimo_estado = format!("Red ({}) en geo {}", e, geo_bise);
                        if intento == 0 {
                            tokio::time::sleep(Duration::from_millis(400)).await;
                            continue;
                        }
                        break;
                    }
                }
            }
        }
    }

    if !ultimo_estado.is_empty() {
        registrar_diagnostico(format!(
            "BISE {} ({}): {}",
            cvegeo,
            ids.first().copied().unwrap_or(""),
            ultimo_estado
        ));
    }

    Ok((0, false, todos_anios))
}

async fn consultar_bise_historico(
    db_path: &PathBuf,
    client_bise: &reqwest::Client,
    cvegeo: &str,
    ids_bise: &[String],
    periodos_faltantes: &HashSet<i32>,
    token: &str,
) -> Result<MapaBiseGeo, String> {
    let llave = cvegeo.trim().to_string();
    let requiere_historico = periodos_faltantes.iter().any(|&p| p < 2020);

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_cpv_bise");
    let _ = fs::create_dir_all(&cache_dir);
    let ruta_json = cache_dir.join(format!("geo_{}.json", llave));
    let ruta_tmp = cache_dir.join(format!("geo_{}.tmp", llave));

    let cache = CACHE_BISE_GEO.get_or_init(|| Mutex::new(HashMap::new()));
    let mut mapa: MapaBiseGeo = if let Ok(guard) = cache.lock() {
        guard.get(&llave).cloned().unwrap_or_default()
    } else {
        HashMap::new()
    };

    if mapa.is_empty() {
        if let Ok(txt) = fs::read_to_string(&ruta_json) {
            if let Ok(m_disco) = serde_json::from_str::<MapaBiseGeo>(&txt) {
                mapa = m_disco;
            }
        }
    }

    let consultados = CONSULTADOS_HISTORICO_OK.get_or_init(|| Mutex::new(HashSet::new()));

    let mut faltantes: Vec<&str> = Vec::new();
    for id in ids_bise {
        let ya_consultado_ok = consultados
            .lock()
            .map(|g| g.contains(&(llave.clone(), id.clone())))
            .unwrap_or(false);

        let cubre_todos_periodos = mapa
            .get(id)
            .map(|serie| {
                periodos_faltantes
                    .iter()
                    .all(|per| serie.iter().any(|(a, _)| a == per))
            })
            .unwrap_or(false);

        if !cubre_todos_periodos && !ya_consultado_ok {
            faltantes.push(id.as_str());
        }
    }

    if !faltantes.is_empty() {
        let mut hubo_nuevos = false;
        let mut anios_reportados = BTreeSet::new();

        for chunk in faltantes.chunks(5) {
            let (cargadas, ok_200, anios) = consultar_chunk_bise_historico(
                client_bise,
                chunk,
                &llave,
                token,
                requiere_historico,
                &ruta_tmp,
                &mut mapa,
            )
            .await?;

            anios_reportados.extend(anios);
            if cargadas > 0 {
                hubo_nuevos = true;
            }

            if ok_200 && cargadas == chunk.len() {
                if let Ok(mut g) = consultados.lock() {
                    for &id in chunk {
                        g.insert((llave.clone(), id.to_string()));
                    }
                }
                continue;
            }

            if chunk.len() > 1 {
                for &single_id in chunk {
                    let ya_cubre = mapa
                        .get(single_id)
                        .map(|serie| {
                            periodos_faltantes
                                .iter()
                                .all(|per| serie.iter().any(|(a, _)| a == per))
                        })
                        .unwrap_or(false);
                    if ya_cubre {
                        continue;
                    }

                    let (n_ind, ok_ind, anios_ind) = consultar_chunk_bise_historico(
                        client_bise,
                        &[single_id],
                        &llave,
                        token,
                        requiere_historico,
                        &ruta_tmp,
                        &mut mapa,
                    )
                    .await?;

                    anios_reportados.extend(anios_ind);
                    if n_ind > 0 {
                        hubo_nuevos = true;
                    }
                    if ok_ind {
                        if let Ok(mut g) = consultados.lock() {
                            g.insert((llave.clone(), single_id.to_string()));
                        }
                    }
                }
            }
        }

        let encontro_algun_pedido = periodos_faltantes
            .iter()
            .any(|p| anios_reportados.contains(p));
        if !anios_reportados.is_empty() && !encontro_algun_pedido {
            let lista_anios: Vec<String> = anios_reportados.iter().map(|a| a.to_string()).collect();
            registrar_diagnostico(format!(
                "BISE en {} solo devolvió años [{}]",
                llave,
                lista_anios.join(", ")
            ));
        }

        if hubo_nuevos && !mapa.is_empty() {
            if let Ok(txt) = serde_json::to_string(&mapa) {
                let _ = fs::write(&ruta_json, txt);
            }
        }
    }

    if let Ok(mut guard) = cache.lock() {
        guard.insert(llave, mapa.clone());
    }

    Ok(mapa)
}

// =============================================================================
// PRECARGA ÚNICA Y DESCARGA EN LOTE POR DESTINO (1990, 2000, 2010 Y 2020)
// =============================================================================

pub async fn precargar_cpv_para_solicitud(
    db_path: &PathBuf,
    solicitud: &SolicitudDescargaCPV,
) -> Result<(), String> {
    limpiar_diagnostico_cpv();
    let client_archivos = construir_cliente_archivos()?;

    let mut entidades_unicas: Vec<String> = solicitud
        .destinos
        .iter()
        .map(|d| {
            if d.cvegeo == "00" || d.cve_ent.trim().is_empty() {
                "00".to_string()
            } else {
                d.cve_ent.trim().to_string()
            }
        })
        .collect();
    entidades_unicas.sort();
    entidades_unicas.dedup();

    for ent in &entidades_unicas {
        for &per in &solicitud.periodos_filtro {
            if matches!(per, 2020 | 2010 | 2000 | 1990) {
                let _ = obtener_tabulado_estado(db_path, &client_archivos, ent, per).await;
            }
        }
    }

    Ok(())
}

pub async fn descargar_lote_cpv_por_destino(
    db_path: &PathBuf,
    destino: &DestinoGeo,
    indicadores: &[IndicadorMetaCPV],
    periodos_filtro: &[i32],
) -> Result<Vec<RegistroCPV>, String> {
    if indicadores.is_empty() || periodos_filtro.is_empty() {
        return Ok(Vec::new());
    }

    let client_archivos = construir_cliente_archivos()?;
    let ent_key = if destino.cvegeo == "00" || destino.cve_ent.trim().is_empty() {
        "00"
    } else {
        destino.cve_ent.trim()
    };

    let mut pedidos: Vec<(String, String, String)> = Vec::new();
    let mut vistos = HashSet::new();

    for ind in indicadores {
        let id = ind.id.trim();
        if IDS_BASE_CPV.contains(&id) {
            if vistos.insert(id.to_string()) {
                pedidos.push((id.to_string(), id.to_string(), ind.descripcion.clone()));
            }
        } else if id == "POBLACION_RANGOS_EDAD" || id == "RANGOS_EDAD" || id == "RANGOS_EDAD_4" {
            for &(r_id, r_desc) in RANGOS_OFICIALES {
                let id_comp = format!("RANGOS_EDAD:{}", r_id);
                if vistos.insert(id_comp.clone()) {
                    pedidos.push((id_comp, r_id.to_string(), r_desc.to_string()));
                }
            }
        } else if let Some(r_id) = id
            .strip_prefix("RANGOS_EDAD:")
            .or_else(|| id.strip_prefix("RANGOS_EDAD_4:"))
            .or_else(|| id.strip_prefix("POBLACION_RANGOS_EDAD:"))
        {
            let r_limpio = r_id.trim();
            if !r_limpio.is_empty() {
                let id_comp = format!("RANGOS_EDAD:{}", r_limpio);
                if vistos.insert(id_comp.clone()) {
                    pedidos.push((
                        id_comp,
                        r_limpio.to_string(),
                        nombre_oficial_rango(r_limpio),
                    ));
                }
            }
        } else if !id.is_empty() && vistos.insert(id.to_string()) {
            pedidos.push((id.to_string(), id.to_string(), ind.descripcion.clone()));
        }
    }

    let mut salida_mapa: HashMap<(String, i32), RegistroCPV> = HashMap::new();
    let mut periodos_faltantes: HashSet<i32> = HashSet::new();

    // 1. Lectura directa desde los Tabulados Oficiales Excel en caché (1990, 2000, 2010 y 2020)
    for &per in periodos_filtro {
        let mut encontrados = 0usize;
        if let Some(mapa_tab) =
            obtener_tabulado_estado(db_path, &client_archivos, ent_key, per).await
        {
            if let Some(mapa_geo) = mapa_tab.get(&destino.cvegeo) {
                for (id_guardado, _, desc) in &pedidos {
                    if let Some(&val) = mapa_geo.get(id_guardado) {
                        salida_mapa.insert(
                            (id_guardado.clone(), per),
                            RegistroCPV {
                                cvegeo: destino.cvegeo.clone(),
                                cve_ent: destino.cve_ent.clone(),
                                cve_mun: destino.cve_mun.clone(),
                                nomgeo: destino.nomgeo.clone(),
                                indicador_id: id_guardado.clone(),
                                indicador_nombre: desc.clone(),
                                periodo: per,
                                valor: val,
                            },
                        );
                        encontrados += 1;
                    }
                }
            }
        }

        if encontrados < pedidos.len() {
            periodos_faltantes.insert(per);
        }
    }

    // 2. Respaldo histórico BISE 2.0 solo para años/indicadores faltantes
    if !periodos_faltantes.is_empty() {
        let ids_faltantes: Vec<String> = pedidos
            .iter()
            .filter(|(id_g, _, _)| {
                periodos_faltantes
                    .iter()
                    .any(|per| !salida_mapa.contains_key(&(id_g.clone(), *per)))
            })
            .map(|(_, id_b, _)| id_b.clone())
            .collect();

        if !ids_faltantes.is_empty() {
            match obtener_token_inegi(db_path) {
                Ok(token) => {
                    let client_bise = construir_cliente_bise()?;
                    let mapa_bise = consultar_bise_historico(
                        db_path,
                        &client_bise,
                        &destino.cvegeo,
                        &ids_faltantes,
                        &periodos_faltantes,
                        &token,
                    )
                    .await?;

                    for (id_guardado, id_bise, desc) in &pedidos {
                        if let Some(serie) = mapa_bise.get(id_bise) {
                            for &(anio, val) in serie {
                                if periodos_faltantes.contains(&anio) {
                                    salida_mapa
                                        .entry((id_guardado.clone(), anio))
                                        .or_insert_with(|| RegistroCPV {
                                            cvegeo: destino.cvegeo.clone(),
                                            cve_ent: destino.cve_ent.clone(),
                                            cve_mun: destino.cve_mun.clone(),
                                            nomgeo: destino.nomgeo.clone(),
                                            indicador_id: id_guardado.clone(),
                                            indicador_nombre: desc.clone(),
                                            periodo: anio,
                                            valor: val,
                                        });
                                }
                            }
                        }
                    }
                }
                Err(err_tok) => {
                    if salida_mapa.is_empty() {
                        return Err(err_tok);
                    }
                }
            }
        }
    }

    Ok(salida_mapa.into_values().collect())
}