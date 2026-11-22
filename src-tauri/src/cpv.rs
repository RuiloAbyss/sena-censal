use crate::db::RegistroCPV;
use calamine::{open_workbook_auto_from_rs, Data, Reader};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, REFERER};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudDescargaCPV {
    pub cve_ent: String,
    pub nom_ent: String,
    pub periodos: Vec<i32>,
    #[serde(default)]
    pub forzar_redescarga: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasoDepuracion {
    pub fuente: String,
    pub periodo: i32,
    pub paso_num: u8,
    pub nombre: String,
    /// "EN_CURSO" | "OK" | "AVISO" | "ERROR"
    pub estado: String,
    pub detalle: String,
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

const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

/// cvegeo -> (indicador_id -> valor)
type MapaTabuladoEntidad = HashMap<String, HashMap<String, f64>>;

struct CatalogoNombresGeo {
    entidades: HashMap<String, String>,
    municipios: HashMap<String, String>,
    municipios_validos: HashSet<String>,
    nombres_por_geo: HashMap<String, String>,
}

fn es_municipio_valido(catalogo: &CatalogoNombresGeo, cvegeo: &str) -> bool {
    catalogo.municipios_validos.is_empty() || catalogo.municipios_validos.contains(cvegeo)
}

fn nombre_indicador_cpv(indicador_id: &str) -> String {
    match indicador_id {
        "1002000001" => "Población total".to_string(),
        "1002000002" => "Población total hombres".to_string(),
        "1002000003" => "Población total mujeres".to_string(),
        otro => {
            if let Some(r_id) = otro.strip_prefix("RANGOS_EDAD:") {
                RANGOS_OFICIALES
                    .iter()
                    .find(|(id, _)| *id == r_id)
                    .map(|(_, desc)| (*desc).to_string())
                    .unwrap_or_else(|| format!("Población en rango de edad ({})", r_id))
            } else {
                otro.to_string()
            }
        }
    }
}

fn clave_rango_por_edad_simple(edad: u32) -> &'static str {
    let idx = ((edad / 5) as usize).min(RANGOS_OFICIALES.len() - 1);
    match idx {
        0 => "RANGOS_EDAD:1002000058",
        1 => "RANGOS_EDAD:1002000061",
        2 => "RANGOS_EDAD:1002000064",
        3 => "RANGOS_EDAD:1002000067",
        4 => "RANGOS_EDAD:1002000070",
        5 => "RANGOS_EDAD:1002000073",
        6 => "RANGOS_EDAD:1002000076",
        7 => "RANGOS_EDAD:1002000079",
        8 => "RANGOS_EDAD:1002000082",
        9 => "RANGOS_EDAD:1002000085",
        10 => "RANGOS_EDAD:1002000088",
        11 => "RANGOS_EDAD:1002000091",
        12 => "RANGOS_EDAD:1002000094",
        13 => "RANGOS_EDAD:1002000097",
        14 => "RANGOS_EDAD:1002000100",
        15 => "RANGOS_EDAD:1002000103",
        16 => "RANGOS_EDAD:1002000106",
        17 => "RANGOS_EDAD:1002000109",
        18 => "RANGOS_EDAD:1002000112",
        19 => "RANGOS_EDAD:1002000115",
        _ => "RANGOS_EDAD:1002000118",
    }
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
        .replace('–', "-")
        .replace('—', "-")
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

fn describir_firma_bytes(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"PK\x03\x04") {
        "ZIP/XLSX (PK..)"
    } else if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        "XLS binario OLE2 (D0CF..)"
    } else {
        "Desconocido"
    }
}

fn cargar_catalogo_nombres_geo(
    db_path: &PathBuf,
    cve_ent: &str,
    nom_ent_fallback: &str,
) -> CatalogoNombresGeo {
    let mut entidades = HashMap::new();
    let mut municipios = HashMap::new();
    let mut municipios_validos = HashSet::new();
    let mut nombres_por_geo = HashMap::new();

    if cve_ent == "00" {
        nombres_por_geo.insert(
            "00".to_string(),
            "Total Nacional (Estados Unidos Mexicanos)".to_string(),
        );
    } else if !nom_ent_fallback.trim().is_empty() {
        nombres_por_geo.insert(
            cve_ent.to_string(),
            format!("{} (Total Estatal)", nom_ent_fallback.trim()),
        );
    }

    if let Ok(conn) = Connection::open(db_path) {
        if let Ok(mut stmt) = conn.prepare("SELECT cve_ent, nomgeo FROM cat_entidades") {
            if let Ok(rows) =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            {
                for (cve, nom) in rows.flatten() {
                    let c = cve.trim().to_string();
                    let n = nom.trim().to_string();
                    let norm = normalizar_texto(&n);
                    if !norm.is_empty() {
                        entidades.insert(norm, c.clone());
                    }
                    if c == cve_ent {
                        nombres_por_geo.insert(c, format!("{} (Total Estatal)", n));
                    }
                }
            }
        }

        if cve_ent != "00" && !cve_ent.is_empty() {
            if let Ok(mut stmt) = conn.prepare(
                "SELECT cvegeo, cve_mun, nomgeo FROM cat_municipios WHERE cve_ent = ?1",
            ) {
                if let Ok(rows) = stmt.query_map(params![cve_ent], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                }) {
                    for (cvegeo, cve_mun, nom) in rows.flatten() {
                        let g = cvegeo.trim().to_string();
                        let m = cve_mun.trim().to_string();
                        let n = nom.trim().to_string();
                        let norm = normalizar_texto(&n);
                        if !norm.is_empty() {
                            municipios.insert(norm, m);
                        }
                        if g.len() == 5 {
                            municipios_validos.insert(g.clone());
                        }
                        nombres_por_geo.insert(g, n);
                    }
                }
            }
        }
    }

    CatalogoNombresGeo {
        entidades,
        municipios,
        municipios_validos,
        nombres_por_geo,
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
        .map_err(|e| format!("Error inicializando cliente HTTP CPV: {}", e))
}

fn intentar_curl_bytes(url: &str, ruta_tmp: &PathBuf) -> Option<Vec<u8>> {
    let ruta_str = ruta_tmp.to_str()?;
    let status = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "60",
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
            let limpio: String = s
                .chars()
                .filter(|c| !c.is_whitespace() && *c != '\u{00A0}' && *c != ',')
                .collect();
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

/// Para columnas combinadas: exige texto alfabético tras la clave de entidad (ej. "01 Aguascalientes")
fn extraer_clave_entidad_con_nombre(texto: &str) -> Option<String> {
    let t = texto.trim();
    let digitos: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digitos.is_empty() || digitos.len() > 2 {
        return None;
    }
    let resto = t[digitos.len()..].trim();
    if resto.is_empty() || !resto.chars().next().unwrap_or(' ').is_alphabetic() {
        return None;
    }
    let n = digitos.parse::<u32>().ok()?;
    if n <= 32 {
        Some(format!("{:02}", n))
    } else {
        None
    }
}

/// Para columnas combinadas: exige texto alfabético tras el código de 3 o 5 dígitos
/// (evita confundir números sueltos como "111", "116" o "248" con claves municipales).
fn extraer_clave_municipio_explicita(texto: &str, ent_actual: &str) -> Option<String> {
    let t = texto.trim();
    let digitos: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digitos.is_empty() {
        return None;
    }
    let resto = t[digitos.len()..].trim();
    if resto.is_empty() || !resto.chars().next().unwrap_or(' ').is_alphabetic() {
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

fn extraer_nombre_limpio_celda(texto: &str) -> String {
    let t = texto.trim();
    let sin_digitos = t.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == '-');
    if sin_digitos.is_empty() {
        t.to_string()
    } else {
        sin_digitos.trim().to_string()
    }
}

fn actualizar_geo_desde_celda_combinada(
    txt: &str,
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
    ent_actual: &mut String,
    mun_actual: &mut String,
    entro_a_municipios: &mut bool,
    tiene_estado_en_mapa: bool,
    nombres_excel: &mut HashMap<String, String>,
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

    if let Some(cl_mun) = extraer_clave_municipio_explicita(limpio, ent_actual) {
        if cl_mun == "000" {
            *mun_actual = "000".to_string();
            return true;
        }
        let candidato_geo = format!("{}{}", ent_actual, cl_mun);
        if es_municipio_valido(catalogo, &candidato_geo) {
            let nom = extraer_nombre_limpio_celda(limpio);
            if !nom.is_empty() {
                nombres_excel.entry(candidato_geo).or_insert(nom);
            }
            *mun_actual = cl_mun;
            *entro_a_municipios = true;
            return true;
        }
        return false;
    }

    if let Some(cl_ent) = extraer_clave_entidad_con_nombre(limpio) {
        *ent_actual = cl_ent;
        *mun_actual = "000".to_string();
        return true;
    }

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
        let candidato_geo = format!("{}{}", ent_actual, cl_mun);
        if es_municipio_valido(catalogo, &candidato_geo) {
            nombres_excel
                .entry(candidato_geo)
                .or_insert_with(|| limpio.to_string());
            *mun_actual = cl_mun.clone();
            *entro_a_municipios = true;
            return true;
        }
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
        || norm.contains("habitantes")
        || norm.contains("localidad")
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

fn extraer_edad_simple(etiqueta: &str) -> Option<u32> {
    let norm = normalizar_texto(etiqueta);
    if norm.is_empty()
        || norm.contains('-')
        || norm.contains(" a ")
        || norm.contains("mas")
        || norm.contains('+')
        || norm.contains("habitantes")
        || norm.contains("no especificado")
    {
        return None;
    }
    if norm.contains("menor de un") || norm.contains("menor de 1") || norm.contains("menores de 1") {
        return Some(0);
    }
    let tokens: Vec<&str> = norm.split_whitespace().collect();
    if tokens.len() <= 3 {
        if let Some(first) = tokens.first() {
            if let Ok(n) = first.parse::<u32>() {
                if n <= 99
                    && (tokens.len() == 1 || tokens.iter().any(|t| *t == "ano" || *t == "anos"))
                {
                    return Some(n);
                }
            }
        }
    }
    None
}

fn es_etiqueta_edad_desplegada(etiqueta: &str) -> bool {
    let norm = normalizar_texto(etiqueta);
    norm.contains("no especificado") || extraer_edad_simple(etiqueta).is_some()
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

fn muestra_filas_hoja(filas: &[&[Data]]) -> String {
    let mut lineas = Vec::new();
    for (r, row) in filas.iter().take(25).enumerate() {
        let celdas: Vec<String> = row
            .iter()
            .take(7)
            .map(celda_a_texto)
            .map(|s| {
                let l = s.replace('\n', " ").trim().to_string();
                if l.chars().count() > 26 {
                    format!("{}…", l.chars().take(25).collect::<String>())
                } else {
                    l
                }
            })
            .collect();
        if celdas.iter().any(|c| !c.is_empty()) {
            lineas.push(format!("F{}: [{}]", r + 1, celdas.join(" | ")));
            if lineas.len() >= 5 {
                break;
            }
        }
    }
    lineas.join(" ; ")
}

/// FORMATO A: Vertical con columnas separadas (CPV 2020 y 2010)
fn parsear_hoja_columnas_separadas(
    filas: &[&[Data]],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
    nombres_excel: &mut HashMap<String, String>,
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

    let limite = filas.len().min(30);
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
                && t.len() <= 55
                && !t.contains("poblacion total por")
                && !t.contains("municipio")
                && !t.contains("entidad")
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
        let ini_hdr = r.saturating_sub(1);

        let ncols = (ini_hdr..=fin_hdr)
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
            for idx in ini_hdr..=fin_hdr {
                if let Some(cell) = filas[idx].get(c) {
                    let t = normalizar_texto(&celda_a_texto(cell));
                    if !t.is_empty() && !t.contains("poblacion total por") {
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
                    nombres_excel,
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
                        let candidato = format!("{}{}", ent_actual, cl);
                        if es_municipio_valido(catalogo, &candidato) {
                            let nom = extraer_nombre_limpio_celda(&txt_m);
                            if !nom.is_empty() {
                                nombres_excel.entry(candidato).or_insert(nom);
                            }
                            mun_actual = cl;
                        }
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

        if cvegeo.len() == 5 && !es_municipio_valido(catalogo, &cvegeo) {
            continue;
        }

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

/// FORMATO C: Horizontal / Ancho (grupos quinquenales como columnas, municipios/sexo en filas)
fn parsear_hoja_grupos_en_columnas(
    filas: &[&[Data]],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
    nombres_excel: &mut HashMap<String, String>,
) -> Option<(MapaTabuladoEntidad, bool, bool)> {
    if filas.len() < 6 {
        return None;
    }

    let limite = filas.len().min(30);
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
    } else if col_ent_mun.is_none()
        && col_ent.is_some()
        && col_mun.is_none()
        && cve_ent_esperada != "00"
    {
        col_ent_mun = col_ent;
        col_ent = None;
    }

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
                        nombres_excel,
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
                        let candidato = format!("{}{}", ent_actual, cl);
                        if es_municipio_valido(catalogo, &candidato) {
                            let nom = extraer_nombre_limpio_celda(&txt_m);
                            if !nom.is_empty() {
                                nombres_excel.entry(candidato).or_insert(nom);
                            }
                            mun_actual = cl;
                            entro_a_municipios = true;
                            cambio_geo = true;
                        }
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

        if cvegeo.len() == 5 && !es_municipio_valido(catalogo, &cvegeo) {
            continue;
        }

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

/// FORMATO D (Guiado por contenido — agnóstico de encabezados)
fn parsear_hoja_por_contenido(
    filas: &[&[Data]],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
    nombres_excel: &mut HashMap<String, String>,
) -> Option<(MapaTabuladoEntidad, bool, bool)> {
    if filas.len() < 8 {
        return None;
    }

    let max_cols = filas.iter().take(60).map(|r| r.len()).max().unwrap_or(0).min(24);
    if max_cols < 2 {
        return None;
    }

    let mut mejor_col_quinq: Option<(usize, usize, usize)> = None;
    let mut mejor_col_simple: Option<(usize, usize, usize)> = None;

    for c in 0..max_cols {
        let mut set_q: HashSet<&'static str> = HashSet::new();
        let mut primera_q: Option<usize> = None;
        let mut set_s: HashSet<u32> = HashSet::new();
        let mut primera_s: Option<usize> = None;

        for (r, row) in filas.iter().enumerate() {
            let txt = row.get(c).map(celda_a_texto).unwrap_or_default();
            if txt.is_empty() {
                continue;
            }
            if let Some(cl) = clasificar_grupo_edad(&txt) {
                if cl.starts_with("RANGOS_EDAD:") {
                    set_q.insert(cl);
                    if primera_q.is_none() {
                        primera_q = Some(r);
                    }
                }
            }
            if let Some(edad) = extraer_edad_simple(&txt) {
                set_s.insert(edad);
                if primera_s.is_none() {
                    primera_s = Some(r);
                }
            }
        }

        if set_q.len() >= 4 {
            let p = primera_q.unwrap_or(0);
            if mejor_col_quinq.map(|(_, d, _)| set_q.len() > d).unwrap_or(true) {
                mejor_col_quinq = Some((c, set_q.len(), p));
            }
        }
        if set_s.len() >= 15 {
            let p = primera_s.unwrap_or(0);
            if mejor_col_simple.map(|(_, d, _)| set_s.len() > d).unwrap_or(true) {
                mejor_col_simple = Some((c, set_s.len(), p));
            }
        }
    }

    let (c_edad, usar_edades_simples, primera_fila_edad) = if let Some((c, _, p)) = mejor_col_quinq
    {
        (c, false, p)
    } else if let Some((c, _, p)) = mejor_col_simple {
        (c, true, p)
    } else {
        return None;
    };

    let mut tiene_tam_loc = false;
    for row in filas.iter().take(primera_fila_edad.min(12)) {
        for cell in *row {
            let t = normalizar_texto(&celda_a_texto(cell));
            if t.contains("tamano de localidad") || t.contains("tamano de la localidad") {
                tiene_tam_loc = true;
            }
        }
    }

    let hdr_ini = primera_fila_edad.saturating_sub(6);
    let mut col_tot: Option<usize> = None;
    let mut col_hom: Option<usize> = None;
    let mut col_muj: Option<usize> = None;

    for c in (c_edad + 1)..max_cols {
        let mut partes = Vec::new();
        for hr in hdr_ini..primera_fila_edad {
            if let Some(cell) = filas[hr].get(c) {
                let t = normalizar_texto(&celda_a_texto(cell));
                if !t.is_empty() && !t.contains("poblacion total por") {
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
            || comb.contains("relacion")
            || comb.contains("mediana")
        {
            continue;
        }
        if col_tot.is_none()
            && (comb == "total" || comb.contains("poblacion total") || comb.starts_with("total "))
        {
            col_tot = Some(c);
        } else if col_hom.is_none() && comb.contains("hombre") {
            col_hom = Some(c);
        } else if col_muj.is_none() && comb.contains("mujer") {
            col_muj = Some(c);
        }
    }

    let tiene_nums_en_col = |col_idx: usize| -> usize {
        filas
            .iter()
            .skip(primera_fila_edad)
            .take(80)
            .filter(|r| {
                let txt_e = r.get(c_edad).map(celda_a_texto).unwrap_or_default();
                let es_fila_edad = if usar_edades_simples {
                    extraer_edad_simple(&txt_e).is_some()
                } else {
                    matches!(clasificar_grupo_edad(&txt_e), Some(k) if k.starts_with("RANGOS_EDAD:"))
                };
                es_fila_edad && r.get(col_idx).and_then(celda_a_numero).is_some()
            })
            .count()
    };

    if col_tot.map(|c| tiene_nums_en_col(c) < 3).unwrap_or(true) {
        let mut cols_con_nums: Vec<usize> = Vec::new();
        for c in (c_edad + 1)..max_cols {
            if tiene_nums_en_col(c) >= 4 {
                cols_con_nums.push(c);
            }
        }
        if cols_con_nums.is_empty() {
            return None;
        }
        col_tot = Some(cols_con_nums[0]);
        col_hom = cols_con_nums.get(1).copied();
        col_muj = cols_con_nums.get(2).copied();
    }

    let c_tot = col_tot?;
    let c_hom = col_hom;
    let c_muj = col_muj;

    let mut col_geo_izq: Option<usize> = None;
    let mut col_tam_izq: Option<usize> = None;

    for c in 0..c_edad {
        let mut hits_geo = 0usize;
        let mut hits_tam = 0usize;
        for row in filas.iter().skip(hdr_ini).take(250) {
            let txt = row.get(c).map(celda_a_texto).unwrap_or_default();
            if txt.is_empty() {
                continue;
            }
            let norm = normalizar_texto(&txt);
            if norm.contains("tamano") && norm.contains("localidad") || norm.contains("habitantes")
            {
                hits_tam += 1;
            }
            if extraer_clave_municipio_explicita(&txt, cve_ent_esperada).is_some()
                || catalogo.municipios.contains_key(&norm)
                || catalogo.entidades.contains_key(&norm)
            {
                hits_geo += 1;
            }
        }
        if hits_tam >= 2 && hits_geo == 0 {
            col_tam_izq = Some(c);
        } else if hits_geo > 0 {
            col_geo_izq = Some(c);
        }
    }

    let fila_ini = primera_fila_edad.saturating_sub(3);
    let mut mapa: MapaTabuladoEntidad = HashMap::new();
    let mut acum_simples: HashMap<String, HashMap<&'static str, f64>> = HashMap::new();

    let mut ent_actual = if cve_ent_esperada == "00" {
        "00".to_string()
    } else {
        cve_ent_esperada.to_string()
    };
    let mut mun_actual = "000".to_string();
    let mut entro_a_municipios = false;
    let mut en_subbloque_tam_loc = false;
    let mut tam_loc_actual = "total".to_string();

    for row in filas.iter().skip(fila_ini) {
        if let Some(ctl) = col_tam_izq {
            let txt_tl = row.get(ctl).map(celda_a_texto).unwrap_or_default();
            if !txt_tl.is_empty() {
                tam_loc_actual = normalizar_texto(&txt_tl);
            }
            if tam_loc_actual != "total" && !tam_loc_actual.starts_with("total ") {
                continue;
            }
        }

        if let Some(cg) = col_geo_izq {
            let txt_g = row.get(cg).map(celda_a_texto).unwrap_or_default();
            if !txt_g.is_empty() {
                let tiene_est = mapa.contains_key(cve_ent_esperada);
                let _ = actualizar_geo_desde_celda_combinada(
                    &txt_g,
                    cve_ent_esperada,
                    catalogo,
                    &mut ent_actual,
                    &mut mun_actual,
                    &mut entro_a_municipios,
                    tiene_est,
                    nombres_excel,
                );
            }
        }

        let txt = row.get(c_edad).map(celda_a_texto).unwrap_or_default();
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
        let val_hom_opt = c_hom.and_then(|ch| row.get(ch).and_then(celda_a_numero));
        let val_muj_opt = c_muj.and_then(|cm| row.get(cm).and_then(celda_a_numero));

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
            if cvegeo.len() == 5 && !es_municipio_valido(catalogo, &cvegeo) {
                continue;
            }
            let entry = mapa.entry(cvegeo).or_default();
            if clave_grupo == "TOTAL" {
                entry.entry("1002000001".to_string()).or_insert(val_tot);
                if let Some(h) = val_hom_opt {
                    entry.entry("1002000002".to_string()).or_insert(h);
                }
                if let Some(m) = val_muj_opt {
                    entry.entry("1002000003".to_string()).or_insert(m);
                }
            } else if !usar_edades_simples {
                entry.entry(clave_grupo.to_string()).or_insert(val_tot);
            }
            continue;
        }

        if usar_edades_simples {
            if let Some(edad) = extraer_edad_simple(&txt) {
                if !en_subbloque_tam_loc {
                    if let Some(val_tot) = val_tot_opt {
                        let cvegeo = if ent_actual == "00" {
                            "00".to_string()
                        } else if mun_actual == "000" {
                            ent_actual.clone()
                        } else {
                            format!("{}{}", ent_actual, mun_actual)
                        };
                        if cvegeo.len() == 5 && !es_municipio_valido(catalogo, &cvegeo) {
                            continue;
                        }
                        let bucket = clave_rango_por_edad_simple(edad);
                        *acum_simples
                            .entry(cvegeo)
                            .or_default()
                            .entry(bucket)
                            .or_insert(0.0) += val_tot;
                    }
                }
                continue;
            }
        } else if es_etiqueta_edad_desplegada(&txt) {
            continue;
        }

        if col_geo_izq.is_none() {
            let tiene_est = mapa.contains_key(cve_ent_esperada);
            let cambio = actualizar_geo_desde_celda_combinada(
                &txt,
                cve_ent_esperada,
                catalogo,
                &mut ent_actual,
                &mut mun_actual,
                &mut entro_a_municipios,
                tiene_est,
                nombres_excel,
            );
            if cambio {
                en_subbloque_tam_loc = false;
                if let Some(val_tot) = val_tot_opt {
                    let cvegeo = if ent_actual == "00" {
                        "00".to_string()
                    } else if mun_actual == "000" {
                        ent_actual.clone()
                    } else {
                        format!("{}{}", ent_actual, mun_actual)
                    };
                    if cvegeo.len() == 5 && !es_municipio_valido(catalogo, &cvegeo) {
                        continue;
                    }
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
    }

    if usar_edades_simples {
        for (geo, buckets) in acum_simples {
            let entry = mapa.entry(geo).or_default();
            for (k, v) in buckets {
                entry.entry(k.to_string()).or_insert(v);
            }
        }
    }

    if mapa.is_empty() {
        None
    } else {
        let tiene_muns = mapa.keys().any(|k| k.len() == 5);
        Some((mapa, tiene_muns, tiene_tam_loc || col_tam_izq.is_some()))
    }
}

fn puntuar_mapa_hoja(
    mapa_hoja: &MapaTabuladoEntidad,
    tiene_mun: bool,
    tiene_tam: bool,
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
) -> usize {
    let total_rangos: usize = mapa_hoja
        .iter()
        .filter(|(k, _)| k.len() != 5 || es_municipio_valido(catalogo, k))
        .map(|(_, m)| m.keys().filter(|k| k.starts_with("RANGOS_EDAD:")).count())
        .sum();
    if total_rangos == 0 {
        return 0;
    }
    let total_muns: usize = mapa_hoja
        .keys()
        .filter(|k| k.len() == 5 && es_municipio_valido(catalogo, k))
        .count();
    let mut puntaje = total_rangos * 10 + total_muns * 1000;
    if tiene_mun && cve_ent_esperada != "00" {
        puntaje += 5000;
    }
    if !tiene_tam {
        puntaje += 500;
    }
    puntaje
}

fn parsear_excel_tabulado<F>(
    bytes: &[u8],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
    nombres_excel: &mut HashMap<String, String>,
    on_step: &F,
) -> Result<MapaTabuladoEntidad, String>
where
    F: Fn(u8, &str, &str, String),
{
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes.to_vec()))
        .map_err(|e| format!("calamine no pudo abrir el Excel: {}", e))?;

    let hojas = workbook.sheet_names();
    on_step(
        3,
        "Apertura del libro Excel",
        "OK",
        format!(
            "Formato {} • {} hoja(s) detectadas: [{}]",
            describir_firma_bytes(bytes),
            hojas.len(),
            hojas.join(", ")
        ),
    );

    let mut candidatas: Vec<(usize, MapaTabuladoEntidad)> = Vec::new();
    let mut resumen_hojas: Vec<String> = Vec::new();
    let mut muestras_fallidas: Vec<String> = Vec::new();

    for nombre_hoja in &hojas {
        let low = normalizar_texto(nombre_hoja);
        if low.contains("indice") || low.contains("nota") || low.contains("glosario") {
            resumen_hojas.push(format!("'{}': omitida (índice/notas)", nombre_hoja));
            continue;
        }

        let Ok(range) = workbook.worksheet_range(nombre_hoja) else {
            resumen_hojas.push(format!("'{}': error leyendo rango", nombre_hoja));
            continue;
        };
        let filas: Vec<&[Data]> = range.rows().collect();
        let ncols = filas.iter().take(20).map(|r| r.len()).max().unwrap_or(0);

        let intentos: [(&str, Option<(MapaTabuladoEntidad, bool, bool)>); 3] = [
            (
                "A-Vertical",
                parsear_hoja_columnas_separadas(&filas, cve_ent_esperada, catalogo, nombres_excel),
            ),
            (
                "C-Horizontal",
                parsear_hoja_grupos_en_columnas(&filas, cve_ent_esperada, catalogo, nombres_excel),
            ),
            (
                "D-Contenido",
                parsear_hoja_por_contenido(&filas, cve_ent_esperada, catalogo, nombres_excel),
            ),
        ];

        let mut mejor_hoja: Option<(usize, &str, MapaTabuladoEntidad)> = None;
        for (etiq, res) in intentos {
            if let Some((m, tiene_mun, tiene_tam)) = res {
                let pts = puntuar_mapa_hoja(&m, tiene_mun, tiene_tam, cve_ent_esperada, catalogo);
                if pts > 0 && mejor_hoja.as_ref().map(|(p, _, _)| pts > *p).unwrap_or(true) {
                    mejor_hoja = Some((pts, etiq, m));
                }
            }
        }

        if let Some((pts, etiq, m)) = mejor_hoja {
            let n_geos = m.len();
            let n_muns = m
                .keys()
                .filter(|k| k.len() == 5 && es_municipio_valido(catalogo, k))
                .count();
            let n_rangos: usize = m
                .values()
                .map(|v| v.keys().filter(|k| k.starts_with("RANGOS_EDAD:")).count())
                .sum();
            resumen_hojas.push(format!(
                "'{}' ({}×{}): {} ✓ -> {} geos ({} mun), {} rangos (pts {})",
                nombre_hoja,
                filas.len(),
                ncols,
                etiq,
                n_geos,
                n_muns,
                n_rangos,
                pts
            ));
            candidatas.push((pts, m));
        } else {
            resumen_hojas.push(format!(
                "'{}' ({}×{}): 0 rangos detectados",
                nombre_hoja,
                filas.len(),
                ncols
            ));
            if muestras_fallidas.len() < 2 {
                muestras_fallidas.push(format!(
                    "Muestra '{}': {}",
                    nombre_hoja,
                    muestra_filas_hoja(&filas)
                ));
            }
        }
    }

    if candidatas.is_empty() {
        let diag = format!(
            "Hojas revisadas: {} | {}",
            resumen_hojas.join(" ; "),
            muestras_fallidas.join(" || ")
        );
        on_step(4, "Exploración de hojas y parsers", "ERROR", diag.clone());
        return Err(diag);
    }

    on_step(
        4,
        "Exploración de hojas y parsers",
        "OK",
        resumen_hojas.join(" | "),
    );

    // Usar la hoja con mayor puntaje como fuente primaria y solo complementar claves válidas faltantes
    candidatas.sort_by(|a, b| b.0.cmp(&a.0));
    let mut mapa_final: MapaTabuladoEntidad = HashMap::new();
    for (idx, (_, mapa_hoja)) in candidatas.into_iter().enumerate() {
        for (geo, valores) in mapa_hoja {
            if geo.len() == 5 && !es_municipio_valido(catalogo, &geo) {
                continue;
            }
            if idx == 0 {
                let entry = mapa_final.entry(geo).or_default();
                for (ind_id, val) in valores {
                    entry.entry(ind_id).or_insert(val);
                }
            } else {
                // Hojas secundarias solo aportan si el geo aún no tiene datos en la hoja primaria
                let entry = mapa_final.entry(geo).or_default();
                for (ind_id, val) in valores {
                    entry.entry(ind_id).or_insert(val);
                }
            }
        }
    }

    Ok(mapa_final)
}

fn parsear_archivo_tabulado<F>(
    bytes: &[u8],
    cve_ent_esperada: &str,
    catalogo: &CatalogoNombresGeo,
    nombres_excel: &mut HashMap<String, String>,
    on_step: &F,
) -> Result<MapaTabuladoEntidad, String>
where
    F: Fn(u8, &str, &str, String),
{
    if bytes.starts_with(b"PK\x03\x04") {
        if let Ok(mut archive) = zip::ZipArchive::new(Cursor::new(bytes)) {
            let mut excel_internos = Vec::new();
            for i in 0..archive.len() {
                if let Ok(f) = archive.by_index(i) {
                    let nom = f.name().to_lowercase();
                    if nom.ends_with(".xlsx") || nom.ends_with(".xls") {
                        excel_internos.push((i, f.name().to_string()));
                    }
                }
            }

            if !excel_internos.is_empty() {
                on_step(
                    3,
                    "Apertura de archivo ZIP contenedor",
                    "OK",
                    format!(
                        "ZIP con {} Excel interno(s): [{}]",
                        excel_internos.len(),
                        excel_internos
                            .iter()
                            .map(|(_, n)| n.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                );
                let mut acumulado: MapaTabuladoEntidad = HashMap::new();
                let mut ultimo_err = String::new();
                for (idx, _) in excel_internos {
                    if let Ok(mut f) = archive.by_index(idx) {
                        let mut inner = Vec::new();
                        if f.read_to_end(&mut inner).is_ok() {
                            match parsear_excel_tabulado(
                                &inner,
                                cve_ent_esperada,
                                catalogo,
                                nombres_excel,
                                on_step,
                            ) {
                                Ok(m) => {
                                    for (geo, vals) in m {
                                        let e = acumulado.entry(geo).or_default();
                                        for (k, v) in vals {
                                            e.entry(k).or_insert(v);
                                        }
                                    }
                                }
                                Err(e) => ultimo_err = e,
                            }
                        }
                    }
                }
                if !acumulado.is_empty() {
                    return Ok(acumulado);
                }
                return Err(format!(
                    "ZIP procesado sin tablas quinquenales válidas: {}",
                    ultimo_err
                ));
            }
        }
    }

    parsear_excel_tabulado(bytes, cve_ent_esperada, catalogo, nombres_excel, on_step)
}

async fn descargar_archivo_si_valido(
    client: &reqwest::Client,
    url: &str,
    timeout_segs: u64,
    ruta_tmp: &PathBuf,
    diag: &mut Vec<String>,
) -> Option<Vec<u8>> {
    match client
        .get(url)
        .timeout(Duration::from_secs(timeout_segs))
        .send()
        .await
    {
        Ok(resp) => {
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
                        diag.push(format!("HTTP 200 OK ({} KB) -> {}", vec_b.len() / 1024, url));
                        return Some(vec_b);
                    }
                }
                diag.push(format!("HTTP 200 pero no es Excel/ZIP ({}) -> {}", ct, url));
            } else if status.as_u16() == 403 {
                if let Some(vec_b) = intentar_curl_bytes(url, ruta_tmp) {
                    if es_archivo_excel_o_zip(&vec_b) {
                        diag.push(format!(
                            "HTTP 403 -> curl OK ({} KB) -> {}",
                            vec_b.len() / 1024,
                            url
                        ));
                        return Some(vec_b);
                    }
                }
                diag.push(format!("HTTP 403 -> {}", url));
            } else {
                diag.push(format!("HTTP {} -> {}", status.as_u16(), url));
            }
        }
        Err(e) => {
            diag.push(format!("Error red ({}) -> {}", e, url));
        }
    }
    None
}

async fn obtener_bytes_tabulado_estado<F>(
    db_path: &PathBuf,
    cve_ent: &str,
    periodo: i32,
    forzar_redescarga: bool,
    on_step: &F,
) -> Result<Vec<u8>, String>
where
    F: Fn(u8, &str, &str, String) + Send + Sync,
{
    let ent_key = if cve_ent.trim().is_empty() {
        "00"
    } else {
        cve_ent.trim()
    };

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_cpv_tabulados");
    let _ = fs::create_dir_all(&cache_dir);

    if !forzar_redescarga {
        for ext in ["xlsx", "xls", "zip"] {
            let ruta_local = cache_dir.join(format!("cpv_{}_{}.{}", periodo, ent_key, ext));
            if let Ok(b) = fs::read(&ruta_local) {
                if es_archivo_excel_o_zip(&b) {
                    on_step(
                        1,
                        "Verificación de caché local",
                        "OK",
                        format!(
                            "Archivo reutilizado desde disco: {} ({} KB, {})",
                            ruta_local.file_name().unwrap_or_default().to_string_lossy(),
                            b.len() / 1024,
                            describir_firma_bytes(&b)
                        ),
                    );
                    on_step(
                        2,
                        "Descarga de archivo oficial INEGI",
                        "OK",
                        "Omitida (se utilizó la copia local en caché).".to_string(),
                    );
                    return Ok(b);
                }
            }
        }
        on_step(
            1,
            "Verificación de caché local",
            "AVISO",
            format!(
                "Sin copia previa en caché para CPV {} ent {}. Se descargará del INEGI.",
                periodo, ent_key
            ),
        );
    } else {
        for ext in ["xlsx", "xls", "zip"] {
            let _ = fs::remove_file(cache_dir.join(format!("cpv_{}_{}.{}", periodo, ent_key, ext)));
        }
        on_step(
            1,
            "Verificación de caché local",
            "AVISO",
            "Caché local ignorada por opción 'Forzar re-descarga'.".to_string(),
        );
    }

    on_step(
        2,
        "Descarga de archivo oficial INEGI",
        "EN_CURSO",
        format!(
            "Consultando rutas oficiales de Tabulados CPV {} para entidad {}...",
            periodo, ent_key
        ),
    );

    let client = construir_cliente_archivos()?;
    let ruta_tmp = cache_dir.join(format!("cpv_{}_{}.tmp", periodo, ent_key));
    let mut diag = Vec::new();

    for (url, ext) in urls_tabulado_candidatas(ent_key, periodo) {
        if let Some(vec_b) =
            descargar_archivo_si_valido(&client, &url, 45, &ruta_tmp, &mut diag).await
        {
            let ruta_local = cache_dir.join(format!("cpv_{}_{}.{}", periodo, ent_key, ext));
            let _ = fs::write(&ruta_local, &vec_b);
            on_step(
                2,
                "Descarga de archivo oficial INEGI",
                "OK",
                format!(
                    "Descargado ({} KB, {}) desde {} | Guardado en {}",
                    vec_b.len() / 1024,
                    describir_firma_bytes(&vec_b),
                    url,
                    ruta_local.file_name().unwrap_or_default().to_string_lossy()
                ),
            );
            return Ok(vec_b);
        }
    }

    if matches!(periodo, 1990 | 2000) {
        let pagina = format!("https://www.inegi.org.mx/programas/ccpv/{}/", periodo);
        let abrevs = abreviaturas_cpv_historico(ent_key);
        if let Ok(resp) = client
            .get(&pagina)
            .timeout(Duration::from_secs(20))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(html) = resp.text().await {
                    for (url_desc, ext) in extraer_links_tabulados_de_html(&html, abrevs, ent_key) {
                        if let Some(vec_b) =
                            descargar_archivo_si_valido(&client, &url_desc, 45, &ruta_tmp, &mut diag)
                                .await
                        {
                            let ruta_local =
                                cache_dir.join(format!("cpv_{}_{}.{}", periodo, ent_key, ext));
                            let _ = fs::write(&ruta_local, &vec_b);
                            on_step(
                                2,
                                "Descarga de archivo oficial INEGI",
                                "OK",
                                format!(
                                    "Descubierto y descargado ({} KB) desde {}",
                                    vec_b.len() / 1024,
                                    url_desc
                                ),
                            );
                            return Ok(vec_b);
                        }
                    }
                }
            }
        }
    }

    let muestra = diag.iter().take(4).cloned().collect::<Vec<_>>().join(" | ");
    let err = format!(
        "CPV {} ent '{}': sin archivo tabulado disponible ({})",
        periodo, ent_key, muestra
    );
    on_step(2, "Descarga de archivo oficial INEGI", "ERROR", err.clone());
    Err(err)
}

/// Descarga COMPLETA por Estado y Periodo exclusivamente desde los archivos oficiales del INEGI,
/// aplicando validación estricta contra `cat_municipios`.
pub async fn descargar_cpv_estado_por_periodo<F>(
    db_path: &PathBuf,
    cve_ent: &str,
    nom_ent: &str,
    periodo: i32,
    forzar_redescarga: bool,
    on_step: &F,
) -> Result<Vec<RegistroCPV>, String>
where
    F: Fn(u8, &str, &str, String) + Send + Sync,
{
    let ent_key = if cve_ent.trim().is_empty() {
        "00"
    } else {
        cve_ent.trim()
    };

    let bytes =
        obtener_bytes_tabulado_estado(db_path, ent_key, periodo, forzar_redescarga, on_step)
            .await?;

    on_step(
        3,
        "Apertura del libro Excel",
        "EN_CURSO",
        format!(
            "Abriendo {} KB ({})...",
            bytes.len() / 1024,
            describir_firma_bytes(&bytes)
        ),
    );

    let catalogo = cargar_catalogo_nombres_geo(db_path, ent_key, nom_ent);
    let mut nombres_excel: HashMap<String, String> = HashMap::new();
    let mapa = parsear_archivo_tabulado(&bytes, ent_key, &catalogo, &mut nombres_excel, on_step)?;

    let mut salida = Vec::new();
    let mut geos_ok: Vec<String> = Vec::new();
    let mut descartados_catalogo: Vec<String> = Vec::new();
    let mut total_rangos = 0usize;
    let mut total_base = 0usize;

    for (cvegeo, valores) in mapa {
        if ent_key == "00" {
            if cvegeo != "00" {
                continue;
            }
        } else if cvegeo == ent_key {
            // Total estatal siempre permitido
        } else if cvegeo.len() == 5 && cvegeo.starts_with(ent_key) {
            if !es_municipio_valido(&catalogo, &cvegeo) {
                descartados_catalogo.push(cvegeo);
                continue;
            }
        } else {
            continue;
        }

        let cve_mun = if cvegeo.len() == 5 {
            cvegeo[2..5].to_string()
        } else {
            "000".to_string()
        };
        let cve_ent_row = if cvegeo == "00" {
            "00".to_string()
        } else {
            ent_key.to_string()
        };

        let nomgeo = catalogo
            .nombres_por_geo
            .get(&cvegeo)
            .or_else(|| nombres_excel.get(&cvegeo))
            .cloned()
            .unwrap_or_else(|| {
                if cvegeo == "00" {
                    "Total Nacional (Estados Unidos Mexicanos)".to_string()
                } else if cve_mun == "000" {
                    format!("Entidad {} (Total Estatal)", ent_key)
                } else {
                    format!("Municipio {}", cvegeo)
                }
            });

        geos_ok.push(cvegeo.clone());
        for (ind_id, val) in valores {
            if ind_id.starts_with("RANGOS_EDAD:") {
                total_rangos += 1;
            } else {
                total_base += 1;
            }
            salida.push(RegistroCPV {
                cvegeo: cvegeo.clone(),
                cve_ent: cve_ent_row.clone(),
                cve_mun: cve_mun.clone(),
                nomgeo: nomgeo.clone(),
                indicador_nombre: nombre_indicador_cpv(&ind_id),
                indicador_id: ind_id,
                periodo,
                valor: val,
            });
        }
    }

    geos_ok.sort();
    geos_ok.dedup();
    descartados_catalogo.sort();
    descartados_catalogo.dedup();

    if salida.is_empty() {
        let err = format!(
            "CPV {} ent '{}': las hojas se leyeron pero 0 claves oficiales coincidieron con la entidad '{}'.",
            periodo, ent_key, ent_key
        );
        on_step(5, "Mapeo geográfico y armado", "ERROR", err.clone());
        return Err(err);
    }

    let n_muns = geos_ok.iter().filter(|g| g.len() == 5).count();
    let muestra_geos = geos_ok
        .iter()
        .take(6)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let estado_paso5 = if ent_key != "00" && n_muns == 0 {
        "AVISO"
    } else {
        "OK"
    };

    let nota_desc = if descartados_catalogo.is_empty() {
        String::new()
    } else {
        format!(
            " | {} clave(s) fuera de cat_municipios descartadas: [{}]",
            descartados_catalogo.len(),
            descartados_catalogo
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        )
    };

    on_step(
        5,
        "Mapeo geográfico y armado",
        estado_paso5,
        format!(
            "{} locaciones ({} municipios válidos) • {} totales + {} rangos = {} registros | Claves: [{}]{}",
            geos_ok.len(),
            n_muns,
            total_base,
            total_rangos,
            salida.len(),
            muestra_geos,
            nota_desc
        ),
    );

    Ok(salida)
}