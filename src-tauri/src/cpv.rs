use crate::config::obtener_token_inegi;
use crate::db::{DestinoGeo, RegistroCPV};
use calamine::{open_workbook_auto_from_rs, Data, Reader};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, REFERER};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Cursor;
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

/// Mapa parseado desde el tabulado oficial del INEGI:
/// cvegeo -> (indicador_id -> valor)
/// Donde indicador_id es "1002000001", "1002000002", "1002000003" o "RANGOS_EDAD:<id>"
type MapaTabuladoEntidad = HashMap<String, HashMap<String, f64>>;

/// Respaldo BISE por cvegeo: indicador_id -> Vec<(anio, valor)>
type MapaBiseGeo = HashMap<String, Vec<(i32, f64)>>;

static CACHE_TABULADO: OnceLock<Mutex<HashMap<(String, i32), MapaTabuladoEntidad>>> =
    OnceLock::new();
static CACHE_BISE_GEO: OnceLock<Mutex<HashMap<String, MapaBiseGeo>>> = OnceLock::new();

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

/// Normaliza texto colapsando saltos de línea, tabuladores y espacios no separables (\u{00A0})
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

fn es_archivo_excel_valido(bytes: &[u8]) -> bool {
    bytes.len() > 512
        && (bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]))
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
        .timeout(Duration::from_secs(60))
        .user_agent(CHROME_UA)
        .default_headers(headers)
        .build()
        .map_err(|e| format!("Error inicializando cliente HTTP CPV: {}", e))
}

fn intentar_curl_archivo(url: &str, ruta_tmp: &PathBuf) -> Option<Vec<u8>> {
    let ruta_str = ruta_tmp.to_str()?;
    let status = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "60",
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
            }
        }
        _ => {}
    }

    urls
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
            if limpio.is_empty() || limpio == "*" || limpio.eq_ignore_ascii_case("N/D") {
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
    let n = digitos.parse::<u32>().ok()?;
    if n <= 32 {
        Some(format!("{:02}", n))
    } else {
        None
    }
}

fn extraer_clave_municipio(texto: &str, ent_actual: &str) -> Option<String> {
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

/// Clasifica la etiqueta de edad del Excel oficial a su clave canónica:
/// - "Total" / "Total 1/" -> Some("TOTAL")
/// - "00-04 años" / "0 a 4 años" -> Some("RANGOS_EDAD:1002000058")
/// - "100 años y más" -> Some("RANGOS_EDAD:1002000118")
fn clasificar_grupo_edad(etiqueta: &str) -> Option<&'static str> {
    let norm = normalizar_texto(etiqueta);
    if norm.is_empty()
        || norm.contains("no especificado")
        || norm.contains("nota")
        || norm.contains("fuente")
        || norm.contains("censo")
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

    // Quitar posibles marcas de nota al pie al final (ej. "1/", "2/")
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

fn es_fila_de_datos(row: &[Data], c_edad: usize) -> bool {
    let tiene_num_der = row
        .iter()
        .skip(c_edad + 1)
        .take(5)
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

/// Parsea una hoja individual de un Excel de Tabulados del INEGI.
/// Devuelve `(mapa_extraido, tiene_col_municipio, tiene_col_tam_loc)`
fn parsear_hoja_tabulado(
    filas: &[&[Data]],
    cve_ent_esperada: &str,
) -> Option<(MapaTabuladoEntidad, bool, bool)> {
    if filas.len() < 8 {
        return None;
    }

    let mut fila_header: Option<usize> = None;
    let mut fila_inicio_datos: usize = 0;
    let mut col_ent: Option<usize> = None;
    let mut col_mun: Option<usize> = None;
    let mut col_edad: Option<usize> = None;
    let mut col_tam_loc: Option<usize> = None;
    let mut col_tot: Option<usize> = None;
    let mut col_hom: Option<usize> = None;
    let mut col_muj: Option<usize> = None;

    let limite = filas.len().min(20);
    for r in 0..limite {
        let textos_r: Vec<String> = filas[r]
            .iter()
            .map(|c| normalizar_texto(&celda_a_texto(c)))
            .collect();

        // Ignorar filas de título del documento (suelen tener solo 1 celda no vacía o frases largas)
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
                && !t.contains("edad desplegada")
                && !t.contains("edad simple")
                && (t.contains("quinquenal") || t.contains("grupos de edad") || t == "edad")
        });

        let Some(c_e) = idx_edad else {
            continue;
        };

        // Determinar cuántas filas componen el bloque de encabezado (1, 2 o 3 filas por celdas combinadas)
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
            {
                continue;
            }

            if c < c_e {
                if c_ent.is_none() && comb.contains("entidad") {
                    c_ent = Some(c);
                } else if c_mun.is_none()
                    && (comb.contains("municipio") || comb.contains("demarcacion"))
                {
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

        col_edad = Some(c_e);
        col_ent = c_ent;
        col_mun = c_mun;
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
    let mut tam_loc_actual = "total".to_string();

    for row in filas.iter().skip(fila_inicio_datos) {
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
                } else if let Some(cl) = extraer_clave_municipio(&txt_m, &ent_actual) {
                    mun_actual = cl;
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

        let cvegeo = if ent_actual == "00" {
            "00".to_string()
        } else if col_mun.is_none() || mun_actual == "000" {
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
        Some((mapa, col_mun.is_some(), col_tam_loc.is_some()))
    }
}

/// Evalúa TODAS las hojas del Excel oficial (.xlsx o .xls) y elige automáticamente
/// la hoja que contiene el desglose municipal + los 21 grupos quinquenales de edad.
fn parsear_excel_tabulado(
    bytes: &[u8],
    cve_ent_esperada: &str,
) -> Result<MapaTabuladoEntidad, String> {
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes.to_vec()))
        .map_err(|e| format!("No se pudo abrir el Excel del INEGI: {}", e))?;

    let hojas = workbook.sheet_names();
    let mut mejor_puntaje: usize = 0;
    let mut mejor_mapa: Option<MapaTabuladoEntidad> = None;

    for nombre_hoja in hojas {
        let low = normalizar_texto(&nombre_hoja);
        if low.contains("indice") || low.contains("nota") || low.contains("glosario") {
            continue;
        }

        let Ok(range) = workbook.worksheet_range(&nombre_hoja) else {
            continue;
        };
        let filas: Vec<&[Data]> = range.rows().collect();

        if let Some((mapa_hoja, tiene_mun, tiene_tam)) =
            parsear_hoja_tabulado(&filas, cve_ent_esperada)
        {
            let total_rangos: usize = mapa_hoja
                .values()
                .map(|m| m.keys().filter(|k| k.starts_with("RANGOS_EDAD:")).count())
                .sum();
            let total_muns: usize = mapa_hoja.keys().filter(|k| k.len() == 5).count();

            // Priorizar hojas con desglose municipal y rangos quinquenales completos (sin tamaño de localidad)
            let mut puntaje = total_rangos * 10 + total_muns * 1000;
            if tiene_mun && cve_ent_esperada != "00" {
                puntaje += 5000;
            }
            if !tiene_tam {
                puntaje += 500;
            }

            if puntaje > mejor_puntaje && total_rangos > 0 {
                mejor_puntaje = puntaje;
                mejor_mapa = Some(mapa_hoja);
            }
        }
    }

    mejor_mapa.ok_or_else(|| {
        "No se encontró ninguna hoja con grupos quinquenales de edad en el Excel del INEGI.".into()
    })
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
        if let Some(m) = guard.get(&llave) {
            return Some(m.clone());
        }
    }

    let urls = urls_tabulado_candidatas(&ent_key, periodo);
    if urls.is_empty() {
        return None;
    }

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_cpv_tabulados");
    let _ = fs::create_dir_all(&cache_dir);

    let mut bytes_excel: Option<Vec<u8>> = None;
    for ext in ["xlsx", "xls"] {
        let ruta_local = cache_dir.join(format!("cpv_{}_{}.{}", periodo, ent_key, ext));
        if let Ok(b) = fs::read(&ruta_local) {
            if es_archivo_excel_valido(&b) {
                bytes_excel = Some(b);
                break;
            }
        }
    }

    if bytes_excel.is_none() {
        let ruta_tmp = cache_dir.join(format!("cpv_{}_{}.tmp", periodo, ent_key));
        for (url, ext) in urls {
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
                        if es_archivo_excel_valido(&vec_b) {
                            let ruta_local =
                                cache_dir.join(format!("cpv_{}_{}.{}", periodo, ent_key, ext));
                            let _ = fs::write(&ruta_local, &vec_b);
                            bytes_excel = Some(vec_b);
                            break;
                        }
                    }
                } else if status.as_u16() == 403 {
                    if let Some(vec_b) = intentar_curl_archivo(&url, &ruta_tmp) {
                        if es_archivo_excel_valido(&vec_b) {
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

    let bytes = bytes_excel?;
    let mapa = parsear_excel_tabulado(&bytes, &ent_key).ok()?;

    if let Ok(mut guard) = cache.lock() {
        guard.insert(llave, mapa.clone());
    }

    Some(mapa)
}

// =============================================================================
// RESPALDO BISE 2.0 (PARA 1990 / 2000 O CUALQUIER PERIODO SIN EXCEL TABULADO)
// =============================================================================

fn normalizar_geo_bise(cvegeo: &str) -> &str {
    let limpio = cvegeo.trim();
    if limpio == "00" || limpio.is_empty() {
        "0"
    } else {
        limpio
    }
}

fn parsear_valor_obs(obs: &Value) -> Option<f64> {
    let v = obs.get("OBS_VALUE")?;
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if let Some(s) = v.as_str() {
        return s.trim().replace(',', "").parse::<f64>().ok();
    }
    None
}

fn parsear_anio_obs(obs: &Value) -> Option<i32> {
    let tp = obs.get("TIME_PERIOD")?;
    if let Some(n) = tp.as_i64() {
        return Some(n as i32);
    }
    if let Some(s) = tp.as_str() {
        return s.trim().split('/').next().unwrap_or("").parse::<i32>().ok();
    }
    None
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
            if let Some(obs_arr) = serie.get("OBSERVATIONS").and_then(|o| o.as_array()) {
                let mut vec_obs = Vec::new();
                for obs in obs_arr {
                    if let Some(anio) = parsear_anio_obs(obs) {
                        if anio % 10 != 5 {
                            if let Some(val) = parsear_valor_obs(obs) {
                                vec_obs.push((anio, val));
                            }
                        }
                    }
                }
                if !vec_obs.is_empty() {
                    destino_mapa.insert(ind_id, vec_obs);
                    cargadas += 1;
                }
            }
        }
    }
    cargadas
}

async fn consultar_chunk_bise(
    client: &reqwest::Client,
    ids: &[&str],
    geo_bise: &str,
    token: &str,
    mapa: &mut MapaBiseGeo,
) -> Result<usize, String> {
    let ids_csv = ids.join(",");
    for solo_reciente in ["false", "true"] {
        let url = format!(
            "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/{}/es/{}/{}/BISE/2.0/{}?type=json",
            ids_csv, geo_bise, solo_reciente, token
        );
        if let Ok(resp) = client
            .get(&url)
            .timeout(Duration::from_secs(15))
            .send()
            .await
        {
            if resp.status().as_u16() == 401 {
                return Err("Token BISE inválido o no autorizado (HTTP 401).".into());
            }
            if resp.status().is_success() {
                if let Ok(body) = resp.text().await {
                    let n = absorber_json_bise(&body, mapa);
                    if n > 0 {
                        return Ok(n);
                    }
                }
            }
        }
    }
    Ok(0)
}

async fn consultar_bise_rapido(
    db_path: &PathBuf,
    client: &reqwest::Client,
    cvegeo: &str,
    ids_bise: &[String],
    token: &str,
) -> Result<MapaBiseGeo, String> {
    let llave = cvegeo.trim().to_string();
    let cache = CACHE_BISE_GEO.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(m) = guard.get(&llave) {
            if ids_bise.iter().all(|id| m.contains_key(id)) {
                return Ok(m.clone());
            }
        }
    }

    let cache_dir = db_path
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .join("cache_cpv_bise");
    let _ = fs::create_dir_all(&cache_dir);
    let ruta_json = cache_dir.join(format!("geo_{}.json", llave));

    let mut mapa: MapaBiseGeo = fs::read_to_string(&ruta_json)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();

    let faltantes: Vec<&str> = ids_bise
        .iter()
        .map(|s| s.as_str())
        .filter(|id| !mapa.contains_key(*id))
        .collect();

    if !faltantes.is_empty() {
        let geo_bise = normalizar_geo_bise(&llave);
        for chunk in faltantes.chunks(8) {
            let cargadas = consultar_chunk_bise(client, chunk, geo_bise, token, &mut mapa).await?;
            if cargadas == 0 && chunk.len() > 1 {
                for &single_id in chunk {
                    let _ =
                        consultar_chunk_bise(client, &[single_id], geo_bise, token, &mut mapa)
                            .await?;
                }
            }
        }

        if !mapa.is_empty() {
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
// PRECARGA ÚNICA Y DESCARGA EN LOTE POR DESTINO
// =============================================================================

pub async fn precargar_cpv_para_solicitud(
    db_path: &PathBuf,
    solicitud: &SolicitudDescargaCPV,
) -> Result<(), String> {
    let client = construir_cliente_cpv()?;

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
            if per == 2020 || per == 2010 {
                let _ = obtener_tabulado_estado(db_path, &client, ent, per).await;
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

    let client = construir_cliente_cpv()?;
    let ent_key = if destino.cvegeo == "00" || destino.cve_ent.trim().is_empty() {
        "00"
    } else {
        destino.cve_ent.trim()
    };

    // Expandir únicamente los indicadores exactamente solicitados usando el prefijo moderno RANGOS_EDAD:<id>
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
                    pedidos.push((id_comp, r_limpio.to_string(), nombre_oficial_rango(r_limpio)));
                }
            }
        } else if !id.is_empty() && vistos.insert(id.to_string()) {
            pedidos.push((id.to_string(), id.to_string(), ind.descripcion.clone()));
        }
    }

    let mut salida_mapa: HashMap<(String, i32), RegistroCPV> = HashMap::new();
    let mut periodos_faltantes: HashSet<i32> = HashSet::new();

    // 1. Lectura instantánea desde Tabulados Oficiales en caché (2020 y 2010)
    for &per in periodos_filtro {
        let mut completo_este_anio = false;
        if let Some(mapa_tab) = obtener_tabulado_estado(db_path, &client, ent_key, per).await {
            if let Some(mapa_geo) = mapa_tab.get(&destino.cvegeo) {
                let mut encontrados = 0usize;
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
                if encontrados > 0 {
                    completo_este_anio = true;
                }
            }
        }

        if !completo_este_anio {
            periodos_faltantes.insert(per);
        }
    }

    // 2. Respaldo BISE 2.0 únicamente para años sin tabulado (1990, 2000) o si faltó algún dato
    if !periodos_faltantes.is_empty() {
        if let Ok(token) = obtener_token_inegi(db_path) {
            let ids_bise: Vec<String> = pedidos.iter().map(|(_, b, _)| b.clone()).collect();
            let mapa_bise =
                consultar_bise_rapido(db_path, &client, &destino.cvegeo, &ids_bise, &token).await?;

            for (id_guardado, id_bise, desc) in &pedidos {
                if let Some(serie) = mapa_bise.get(id_bise) {
                    for &(anio, val) in serie {
                        if periodos_faltantes.contains(&anio) {
                            salida_mapa.insert(
                                (id_guardado.clone(), anio),
                                RegistroCPV {
                                    cvegeo: destino.cvegeo.clone(),
                                    cve_ent: destino.cve_ent.clone(),
                                    cve_mun: destino.cve_mun.clone(),
                                    nomgeo: destino.nomgeo.clone(),
                                    indicador_id: id_guardado.clone(),
                                    indicador_nombre: desc.clone(),
                                    periodo: anio,
                                    valor: val,
                                },
                            );
                        }
                    }
                }
            }
        }
    }

    Ok(salida_mapa.into_values().collect())
}