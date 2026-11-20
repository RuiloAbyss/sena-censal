use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

const IDS_EDAD_LABORAL: &[&str] = &[
    "1002000067", // 15 - 19
    "1002000070", // 20 - 24
    "1002000073", // 25 - 29
    "1002000076", // 30 - 34
    "1002000079", // 35 - 39
    "1002000082", // 40 - 44
    "1002000085", // 45 - 49
    "1002000088", // 50 - 54
    "1002000091", // 55 - 59
    "1002000094", // 60 - 64
];

fn default_true() -> bool {
    true
}

fn default_modo_padre() -> String {
    "AUTO".to_string()
}

fn default_modo_pte() -> String {
    "PROPIO".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntidadOpcionAnalisis {
    pub cve_ent: String,
    pub nomgeo: String,
    pub total_regiones: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionOpcionAnalisis {
    pub cvegeo: String,
    pub cve_ent: String,
    pub cve_mun: String,
    pub nomgeo: String,
    pub es_estatal: bool,
    pub periodos_cpv: Vec<i32>,
    pub periodos_saic: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndustriaOpcionAnalisis {
    pub periodo: i32,
    pub codigo_scian: String,
    pub descripcion_scian: String,
    pub nivel: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpcionesAnalisis {
    pub entidades: Vec<EntidadOpcionAnalisis>,
    pub regiones: Vec<RegionOpcionAnalisis>,
    pub periodos_saic: Vec<i32>,
    pub industrias: Vec<IndustriaOpcionAnalisis>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudAnalisisCAGR {
    pub cvegeos: Vec<String>,
    pub codigos_scian: Vec<String>,
    pub periodo_economico: i32,
    /// "EDAD_LABORAL" (PTE 15-64), "1002000001" (Total), "1002000002" (Hombres), "1002000003" (Mujeres)
    pub indicador_cpv: String,
    /// Si es true, sincroniza CAGR al año fiscal del censo económico (ej. CE 2024 -> 2023, CE 2004 -> 2003)
    #[serde(default = "default_true")]
    pub usar_anio_fiscal: bool,
    /// "AUTO" (padre inmediato SCIAN, ej. 33993 -> 3399) o "SECTOR_31_33"
    #[serde(default = "default_modo_padre")]
    pub modo_padre_scian: String,
    /// "PROPIO" (PTE de cada región), "ESTATAL" (PTE del estado padre), "NACIONAL" (PTE 00) o "SUMA_SELECCION"
    #[serde(default = "default_modo_pte")]
    pub modo_pte: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilaPoblacionCAGR {
    pub cvegeo: String,
    pub cve_ent: String,
    pub nomgeo: String,
    pub es_estatal: bool,
    pub anio_censo_1: i32,
    pub poblacion_1: f64,
    pub anio_censo_2: i32,
    pub poblacion_2: f64,
    pub cagr_anual_pct: f64,
    pub periodo_objetivo: i32,
    pub poblacion_estimada: f64,
    pub metodo: String,
    pub estatus: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilaEspecializacionCluster {
    pub cvegeo: String,
    pub cve_ent: String,
    pub nomgeo: String,
    pub es_estatal: bool,
    pub codigo_scian: String,
    pub descripcion_scian: String,
    pub codigo_padre: String,
    pub descripcion_padre: String,
    pub periodo_economico: i32,
    pub anio_demografico: i32,
    pub ts: f64,
    pub ti: f64,
    pub es: f64,
    pub ei: f64,
    pub pte: f64,
    pub ks: f64,
    pub ki: f64,
    pub kc: f64,
    pub cumple_kc: bool,
    pub cumple_cul: bool,
    pub es_cluster: bool,
    pub es_confidencial: bool,
    pub datos_completos: bool,
    pub observacion: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoAnalisisCAGR {
    pub periodo_economico: i32,
    pub anio_demografico: i32,
    pub indicador_cpv_label: String,
    pub modo_padre_label: String,
    pub modo_pte_label: String,
    pub regiones_participantes: usize,
    pub regiones_sincronizadas: usize,
    pub regiones_con_advertencia: usize,
    pub poblacion_total_estimada: f64,
    pub total_evaluados: usize,
    pub total_validos: usize,
    pub total_clusters_detectados: usize,
    pub total_descartados_incompletos: usize,
    pub total_unidades_economicas: f64,
    pub total_personal_ocupado: f64,
    pub filas_cagr: Vec<FilaPoblacionCAGR>,
    pub filas_clusters: Vec<FilaEspecializacionCluster>,
}

fn nivel_codigo_scian(cod: &str) -> u8 {
    let c = cod.trim();
    if c == "31-33" || c.len() <= 2 {
        2
    } else {
        c.len().min(6) as u8
    }
}

fn deducir_codigo_padre(codigo: &str, modo_padre: &str) -> String {
    let c = codigo.trim();
    if modo_padre == "SECTOR_31_33" {
        return "31-33".to_string();
    }
    if c == "31-33" || c.len() <= 2 {
        return "31-33".to_string();
    }
    if c.len() == 3 {
        return "31-33".to_string();
    }
    c[0..c.len() - 1].to_string()
}

fn extraer_sufijo_rango(indicador_id: &str) -> Option<&str> {
    if let Some(s) = indicador_id
        .strip_prefix("RANGOS_EDAD:")
        .or_else(|| indicador_id.strip_prefix("RANGOS_EDAD_4:"))
        .or_else(|| indicador_id.strip_prefix("POBLACION_RANGOS_EDAD:"))
    {
        return Some(s.trim());
    }
    if indicador_id.len() == 10 && indicador_id.starts_with("1002000") {
        return Some(indicador_id);
    }
    None
}

fn etiqueta_indicador_cpv(indicador_cpv: &str) -> String {
    match indicador_cpv.trim() {
        "EDAD_LABORAL" => "PTE — Población en edad de trabajar (15 a 64 años)".to_string(),
        "1002000001" => "Población total".to_string(),
        "1002000002" => "Población total hombres".to_string(),
        "1002000003" => "Población total mujeres".to_string(),
        otro => otro.to_string(),
    }
}

fn etiqueta_modo_padre(modo: &str) -> String {
    if modo == "SECTOR_31_33" {
        "Sector 31-33 (Manufactura total)".to_string()
    } else {
        "Industria padre SCIAN inmediata (ej. 33993 → 3399)".to_string()
    }
}

fn etiqueta_modo_pte(modo: &str) -> String {
    match modo {
        "NACIONAL" => "PTE Nacional (00) — referencia macro".to_string(),
        "ESTATAL" => "PTE Estatal — referencia de entidad federativa".to_string(),
        "SUMA_SELECCION" => "PTE Suma de regiones participantes".to_string(),
        _ => "PTE propia de cada región".to_string(),
    }
}

pub fn obtener_opciones_analisis_db(db_path: &PathBuf) -> Result<OpcionesAnalisis, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;

    let mut nombres_ent: HashMap<String, String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT cve_ent, nomgeo FROM cat_entidades") {
        if let Ok(rows) =
            stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        {
            for (k, v) in rows.flatten() {
                nombres_ent.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    nombres_ent
        .entry("00".to_string())
        .or_insert_with(|| "Estados Unidos Mexicanos (Nacional)".to_string());

    let mut mapa_regiones: BTreeMap<
        String,
        (String, String, String, BTreeSet<i32>, BTreeSet<i32>),
    > = BTreeMap::new();

    if let Ok(mut stmt) = conn.prepare(
        "SELECT cvegeo, cve_ent, cve_mun, nomgeo, periodo
         FROM cpv_demografia
         GROUP BY cvegeo, periodo",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i32>(4)?,
            ))
        }) {
            for (cvegeo, cve_ent, cve_mun, nomgeo, per) in rows.flatten() {
                let g = cvegeo.trim().to_string();
                let ent = cve_ent.trim().to_string();
                let mun = cve_mun.trim().to_string();
                let nom = nomgeo.trim().to_string();
                let entry = mapa_regiones.entry(g).or_insert_with(|| {
                    (ent, mun, nom.clone(), BTreeSet::new(), BTreeSet::new())
                });
                if entry.2.is_empty() && !nom.is_empty() {
                    entry.2 = nom;
                }
                entry.3.insert(per);
            }
        }
    }

    let mut periodos_saic_set: BTreeSet<i32> = BTreeSet::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT cvegeo, cve_ent, cve_mun, nomgeo, periodo
         FROM saic_economia
         WHERE codigo_scian = '31-33' OR codigo_scian LIKE '31%' OR codigo_scian LIKE '32%' OR codigo_scian LIKE '33%'
         GROUP BY cvegeo, periodo",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i32>(4)?,
            ))
        }) {
            for (cvegeo, cve_ent, cve_mun, nomgeo, per) in rows.flatten() {
                let g = cvegeo.trim().to_string();
                let ent = cve_ent.trim().to_string();
                let mun = cve_mun.trim().to_string();
                let nom = nomgeo.trim().to_string();
                periodos_saic_set.insert(per);

                let entry = mapa_regiones.entry(g).or_insert_with(|| {
                    (ent, mun, nom.clone(), BTreeSet::new(), BTreeSet::new())
                });
                if entry.2.is_empty() && !nom.is_empty() {
                    entry.2 = nom;
                }
                entry.4.insert(per);
            }
        }
    }

    let mut conteo_por_ent: BTreeMap<String, usize> = BTreeMap::new();
    let mut regiones: Vec<RegionOpcionAnalisis> = Vec::new();

    for (cvegeo, (cve_ent, cve_mun, nomgeo, p_cpv, p_saic)) in mapa_regiones {
        let es_estatal = cvegeo.len() <= 2 || cve_mun == "000" || cve_mun.is_empty();
        *conteo_por_ent.entry(cve_ent.clone()).or_insert(0) += 1;
        regiones.push(RegionOpcionAnalisis {
            cvegeo,
            cve_ent,
            cve_mun,
            nomgeo,
            es_estatal,
            periodos_cpv: p_cpv.into_iter().collect(),
            periodos_saic: p_saic.into_iter().collect(),
        });
    }

    let mut entidades: Vec<EntidadOpcionAnalisis> = Vec::new();
    for (cve_ent, total_regiones) in conteo_por_ent {
        let nom = nombres_ent
            .get(&cve_ent)
            .cloned()
            .unwrap_or_else(|| format!("Entidad {}", cve_ent));
        entidades.push(EntidadOpcionAnalisis {
            cve_ent,
            nomgeo: nom,
            total_regiones,
        });
    }

    let mut industrias_dedup: BTreeMap<(i32, String), String> = BTreeMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT periodo, codigo_scian, MAX(descripcion_scian)
         FROM saic_economia
         WHERE codigo_scian = '31-33' OR codigo_scian LIKE '31%' OR codigo_scian LIKE '32%' OR codigo_scian LIKE '33%'
         GROUP BY periodo, codigo_scian
         ORDER BY periodo DESC, codigo_scian ASC",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i32>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        }) {
            for (per, cod, desc) in rows.flatten() {
                industrias_dedup.insert((per, cod.trim().to_string()), desc.trim().to_string());
            }
        }
    }

    let industrias: Vec<IndustriaOpcionAnalisis> = industrias_dedup
        .into_iter()
        .map(|((periodo, codigo_scian), descripcion_scian)| IndustriaOpcionAnalisis {
            periodo,
            nivel: nivel_codigo_scian(&codigo_scian),
            codigo_scian,
            descripcion_scian,
        })
        .collect();

    let mut periodos_saic: Vec<i32> = periodos_saic_set.into_iter().collect();
    periodos_saic.sort_by(|a, b| b.cmp(a));

    Ok(OpcionesAnalisis {
        entidades,
        regiones,
        periodos_saic,
        industrias,
    })
}

fn obtener_serie_poblacion(
    conn: &Connection,
    cvegeo: &str,
    indicador_cpv: &str,
) -> (String, String, bool, BTreeMap<i32, f64>) {
    let mut nomgeo = String::new();
    let mut cve_ent = if cvegeo.len() >= 2 {
        cvegeo[0..2].to_string()
    } else {
        cvegeo.to_string()
    };
    let mut es_estatal = cvegeo.len() <= 2;
    let mut serie: BTreeMap<i32, f64> = BTreeMap::new();

    if indicador_cpv == "EDAD_LABORAL" {
        let set_lab: HashSet<&str> = IDS_EDAD_LABORAL.iter().copied().collect();
        let mut por_periodo: BTreeMap<i32, HashMap<String, f64>> = BTreeMap::new();

        if let Ok(mut stmt) = conn.prepare(
            "SELECT cve_ent, cve_mun, nomgeo, indicador_id, periodo, valor
             FROM cpv_demografia
             WHERE cvegeo = ?1",
        ) {
            if let Ok(rows) = stmt.query_map(params![cvegeo], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i32>(4)?,
                    r.get::<_, f64>(5)?,
                ))
            }) {
                for (ent, mun, nom, ind_id, per, val) in rows.flatten() {
                    if nomgeo.is_empty() && !nom.trim().is_empty() {
                        nomgeo = nom.trim().to_string();
                        cve_ent = ent.trim().to_string();
                        es_estatal = cvegeo.len() <= 2 || mun.trim() == "000";
                    }
                    if let Some(suf) = extraer_sufijo_rango(&ind_id) {
                        if set_lab.contains(suf) && val > 0.0 {
                            por_periodo
                                .entry(per)
                                .or_default()
                                .insert(suf.to_string(), val);
                        }
                    }
                }
            }
        }

        for (per, mapa_rangos) in por_periodo {
            let suma: f64 = mapa_rangos.values().sum();
            if suma > 0.0 {
                serie.insert(per, suma);
            }
        }
    } else if let Ok(mut stmt) = conn.prepare(
        "SELECT cve_ent, cve_mun, nomgeo, periodo, valor
         FROM cpv_demografia
         WHERE cvegeo = ?1 AND indicador_id = ?2
         ORDER BY periodo ASC",
    ) {
        if let Ok(rows) = stmt.query_map(params![cvegeo, indicador_cpv], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i32>(3)?,
                r.get::<_, f64>(4)?,
            ))
        }) {
            for (ent, mun, nom, per, val) in rows.flatten() {
                if nomgeo.is_empty() && !nom.trim().is_empty() {
                    nomgeo = nom.trim().to_string();
                    cve_ent = ent.trim().to_string();
                    es_estatal = cvegeo.len() <= 2 || mun.trim() == "000";
                }
                if val > 0.0 {
                    serie.insert(per, val);
                }
            }
        }
    }

    if nomgeo.is_empty() {
        if let Ok((ent, mun, nom)) = conn.query_row(
            "SELECT cve_ent, cve_mun, nomgeo FROM saic_economia WHERE cvegeo = ?1 LIMIT 1",
            params![cvegeo],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        ) {
            cve_ent = ent.trim().to_string();
            es_estatal = cvegeo.len() <= 2 || mun.trim() == "000";
            nomgeo = nom.trim().to_string();
        }
    }
    if nomgeo.is_empty() {
        if cvegeo == "00" {
            nomgeo = "Estados Unidos Mexicanos (Nacional)".to_string();
            es_estatal = true;
        } else if let Ok(nom) = conn.query_row(
            "SELECT nomgeo FROM cat_municipios WHERE cvegeo = ?1 LIMIT 1",
            params![cvegeo],
            |r| r.get::<_, String>(0),
        ) {
            nomgeo = nom;
            es_estatal = false;
        } else if let Ok(nom) = conn.query_row(
            "SELECT nomgeo FROM cat_entidades WHERE cve_ent = ?1 LIMIT 1",
            params![cvegeo],
            |r| r.get::<_, String>(0),
        ) {
            nomgeo = nom;
            es_estatal = true;
        } else {
            nomgeo = format!("Región {}", cvegeo);
        }
    }

    (cve_ent, nomgeo, es_estatal, serie)
}

fn calcular_cagr_region(
    cvegeo: &str,
    cve_ent: String,
    nomgeo: String,
    es_estatal: bool,
    serie: &BTreeMap<i32, f64>,
    periodo_objetivo: i32,
) -> FilaPoblacionCAGR {
    if serie.is_empty() {
        return FilaPoblacionCAGR {
            cvegeo: cvegeo.to_string(),
            cve_ent,
            nomgeo,
            es_estatal,
            anio_censo_1: 0,
            poblacion_1: 0.0,
            anio_censo_2: 0,
            poblacion_2: 0.0,
            cagr_anual_pct: 0.0,
            periodo_objetivo,
            poblacion_estimada: 0.0,
            metodo: "Sin CPV".to_string(),
            estatus: "Sin datos CPV descargados".to_string(),
        };
    }

    if serie.len() == 1 {
        let (&t1, &p1) = serie.iter().next().unwrap();
        return FilaPoblacionCAGR {
            cvegeo: cvegeo.to_string(),
            cve_ent,
            nomgeo,
            es_estatal,
            anio_censo_1: t1,
            poblacion_1: p1,
            anio_censo_2: t1,
            poblacion_2: p1,
            cagr_anual_pct: 0.0,
            periodo_objetivo,
            poblacion_estimada: p1,
            metodo: "Base única (sin CAGR)".to_string(),
            estatus: "Requiere al menos 2 censos CPV".to_string(),
        };
    }

    let mut ordenados: Vec<(i32, f64)> = serie.iter().map(|(&a, &v)| (a, v)).collect();
    ordenados.sort_by(|a, b| {
        let da = (a.0 - periodo_objetivo).abs();
        let db = (b.0 - periodo_objetivo).abs();
        da.cmp(&db).then_with(|| a.0.cmp(&b.0))
    });

    let mut par = [ordenados[0], ordenados[1]];
    if par[0].0 > par[1].0 {
        par.swap(0, 1);
    }
    let (t1, p1) = par[0];
    let (t2, p2) = par[1];

    let n_anios = (t2 - t1) as f64;
    let r = if p1 > 0.0 && p2 > 0.0 && n_anios > 0.0 {
        (p2 / p1).powf(1.0 / n_anios) - 1.0
    } else {
        0.0
    };

    let delta_obj = (periodo_objetivo - t1) as f64;
    let pob_est_raw = p1 * (1.0 + r).powf(delta_obj);
    let poblacion_estimada = if pob_est_raw.is_finite() && pob_est_raw > 0.0 {
        pob_est_raw
    } else {
        0.0
    };

    let metodo = if periodo_objetivo == t1 || periodo_objetivo == t2 {
        "Dato censal exacto".to_string()
    } else if periodo_objetivo > t1 && periodo_objetivo < t2 {
        "Interpolación CAGR".to_string()
    } else if periodo_objetivo > t2 {
        "Extrapolación proyectada CAGR".to_string()
    } else {
        "Extrapolación retrospectiva CAGR".to_string()
    };

    FilaPoblacionCAGR {
        cvegeo: cvegeo.to_string(),
        cve_ent,
        nomgeo,
        es_estatal,
        anio_censo_1: t1,
        poblacion_1: p1,
        anio_censo_2: t2,
        poblacion_2: p2,
        cagr_anual_pct: r * 100.0,
        periodo_objetivo,
        poblacion_estimada,
        metodo,
        estatus: "Sincronizado".to_string(),
    }
}

/// Ejecuta el modelo completo de Especialización Regional y Detección de Clústeres:
/// 1) Sincronización temporal CAGR de la PTE / población al año del censo económico.
/// 2) Cálculo de los 3 cocientes (Fregoso Jasso, 2012):
///    - Ks (CULS) = Ts / Es
///    - Ki (CULI) = Ti / Ei
///    - Kc (CC)   = (Ts / Ti) / (Ti / PTE)
/// 3) Auditoría y validación positiva de clúster: Kc > 1 y Ks > Ki.
pub fn ejecutar_analisis_cagr_db(
    db_path: &PathBuf,
    sol: SolicitudAnalisisCAGR,
) -> Result<ResultadoAnalisisCAGR, String> {
    if sol.cvegeos.is_empty() {
        return Err("Selecciona al menos un estado o municipio participante.".into());
    }
    if sol.codigos_scian.is_empty() {
        return Err("Selecciona al menos una industria SCIAN para el análisis.".into());
    }
    if sol.periodo_economico <= 0 {
        return Err("Selecciona un periodo económico válido.".into());
    }

    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let indicador_cpv = if sol.indicador_cpv.trim().is_empty() {
        "EDAD_LABORAL"
    } else {
        sol.indicador_cpv.trim()
    };
    let modo_padre = if sol.modo_padre_scian.trim().is_empty() {
        "AUTO"
    } else {
        sol.modo_padre_scian.trim()
    };
    let modo_pte = if sol.modo_pte.trim().is_empty() {
        "PROPIO"
    } else {
        sol.modo_pte.trim()
    };

    let anio_demografico = if sol.usar_anio_fiscal {
        sol.periodo_economico - 1
    } else {
        sol.periodo_economico
    };

    let mut cvegeos_unicos = Vec::new();
    let mut vistos_geo = HashSet::new();
    for g in &sol.cvegeos {
        let limpio = g.trim().to_string();
        if !limpio.is_empty() && vistos_geo.insert(limpio.clone()) {
            cvegeos_unicos.push(limpio);
        }
    }

    let mut codigos_unicos = Vec::new();
    let mut vistos_cod = HashSet::new();
    for c in &sol.codigos_scian {
        let limpio = c.trim().to_string();
        if !limpio.is_empty() && vistos_cod.insert(limpio.clone()) {
            codigos_unicos.push(limpio);
        }
    }

    // 1. Sincronizar población (CAGR) para cada región participante
    let mut filas_cagr = Vec::with_capacity(cvegeos_unicos.len());
    let mut mapa_cagr_por_geo: HashMap<String, FilaPoblacionCAGR> = HashMap::new();

    for cvegeo in &cvegeos_unicos {
        let (cve_ent, nomgeo, es_estatal, serie) =
            obtener_serie_poblacion(&conn, cvegeo, indicador_cpv);
        let fila = calcular_cagr_region(
            cvegeo,
            cve_ent,
            nomgeo,
            es_estatal,
            &serie,
            anio_demografico,
        );
        mapa_cagr_por_geo.insert(cvegeo.clone(), fila.clone());
        filas_cagr.push(fila);
    }

    // Calcular referencias auxiliares de PTE si el usuario eligió NACIONAL o ESTATAL
    let pte_nacional_ref: f64 = if modo_pte == "NACIONAL" {
        let (ent, nom, es_est, serie) = obtener_serie_poblacion(&conn, "00", indicador_cpv);
        calcular_cagr_region("00", ent, nom, es_est, &serie, anio_demografico).poblacion_estimada
    } else {
        0.0
    };

    let mut pte_estatal_ref: HashMap<String, f64> = HashMap::new();
    if modo_pte == "ESTATAL" {
        let ents_unicas: HashSet<String> = filas_cagr.iter().map(|f| f.cve_ent.clone()).collect();
        for ent_key in ents_unicas {
            let (ent, nom, es_est, serie) =
                obtener_serie_poblacion(&conn, &ent_key, indicador_cpv);
            let est_val = calcular_cagr_region(&ent_key, ent, nom, es_est, &serie, anio_demografico)
                .poblacion_estimada;
            pte_estatal_ref.insert(ent_key, est_val);
        }
    }

    let poblacion_total_estimada: f64 = filas_cagr.iter().map(|f| f.poblacion_estimada).sum();

    // 2. Identificar claves SCIAN necesarias (objetivos + sus industrias padre)
    let mut codigos_necesarios: HashSet<String> = HashSet::new();
    for cod in &codigos_unicos {
        codigos_necesarios.insert(cod.clone());
        codigos_necesarios.insert(deducir_codigo_padre(cod, modo_padre));
    }

    let mut desc_scian: HashMap<String, String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT codigo_scian, descripcion_scian FROM cat_scian WHERE periodo = ?1",
    ) {
        if let Ok(rows) = stmt.query_map(params![sol.periodo_economico], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        }) {
            for (c, d) in rows.flatten() {
                desc_scian.insert(c.trim().to_string(), d.trim().to_string());
            }
        }
    }

    // (cvegeo, codigo_scian) -> (descripcion, ue, po, es_confidencial)
    let mut mapa_saic: HashMap<(String, String), (String, f64, f64, bool)> = HashMap::new();
    let set_geo: HashSet<&str> = cvegeos_unicos.iter().map(|s| s.as_str()).collect();

    if let Ok(mut stmt) = conn.prepare(
        "SELECT cvegeo, codigo_scian, descripcion_scian, unidades_economicas, personal_ocupado, es_confidencial
         FROM saic_economia
         WHERE periodo = ?1",
    ) {
        if let Ok(rows) = stmt.query_map(params![sol.periodo_economico], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, i32>(5)? == 1,
            ))
        }) {
            for (geo, cod, desc, ue, po, conf) in rows.flatten() {
                let g = geo.trim();
                let c = cod.trim();
                if set_geo.contains(g) && codigos_necesarios.contains(c) {
                    let d = desc.trim().to_string();
                    if !d.is_empty() {
                        desc_scian.entry(c.to_string()).or_insert_with(|| d.clone());
                    }
                    mapa_saic.insert((g.to_string(), c.to_string()), (d, ue, po, conf));
                }
            }
        }
    }

    // 3. Ejecutar el cálculo de los 3 cocientes (Ks, Ki, Kc) y validación de clúster
    let mut filas_clusters = Vec::new();
    let mut total_ue = 0.0;
    let mut total_po = 0.0;
    let mut total_validos = 0usize;
    let mut total_clusters_detectados = 0usize;
    let mut total_descartados = 0usize;

    for cvegeo in &cvegeos_unicos {
        let Some(info_cagr) = mapa_cagr_por_geo.get(cvegeo) else {
            continue;
        };

        let pte_aplicada = match modo_pte {
            "NACIONAL" => pte_nacional_ref,
            "ESTATAL" => *pte_estatal_ref.get(&info_cagr.cve_ent).unwrap_or(&0.0),
            "SUMA_SELECCION" => poblacion_total_estimada,
            _ => info_cagr.poblacion_estimada,
        };

        for cod in &codigos_unicos {
            let cod_padre = deducir_codigo_padre(cod, modo_padre);
            let dato_sector = mapa_saic.get(&(cvegeo.clone(), cod.clone()));
            let dato_padre = mapa_saic.get(&(cvegeo.clone(), cod_padre.clone()));

            let (desc_sector, es, ts, conf_s) = match dato_sector {
                Some((d, ue, po, cf)) => (d.clone(), *ue, *po, *cf),
                None => (
                    desc_scian
                        .get(cod)
                        .cloned()
                        .unwrap_or_else(|| format!("Actividad SCIAN {}", cod)),
                    0.0,
                    0.0,
                    false,
                ),
            };

            let (desc_padre, ei, ti, conf_i) = match dato_padre {
                Some((d, ue, po, cf)) => (d.clone(), *ue, *po, *cf),
                None => (
                    desc_scian
                        .get(&cod_padre)
                        .cloned()
                        .unwrap_or_else(|| format!("Industria padre {}", cod_padre)),
                    0.0,
                    0.0,
                    false,
                ),
            };

            total_ue += es;
            total_po += ts;

            let es_confidencial = conf_s || conf_i;

            // Fase III: Auditoría y validación de datos completos
            let (datos_completos, observacion_incompleto) = if es_confidencial {
                (false, "Reservado Art. 38 (LSNIEG)".to_string())
            } else if dato_sector.is_none() || ts <= 0.0 || es <= 0.0 {
                (false, format!("Sin actividad registrada en {}", cod))
            } else if dato_padre.is_none() || ti <= 0.0 || ei <= 0.0 {
                (
                    false,
                    format!("Falta industria padre {} en SQLite", cod_padre),
                )
            } else if pte_aplicada <= 0.0 {
                let msg = match modo_pte {
                    "NACIONAL" => "Falta CPV Nacional (00) en SQLite".to_string(),
                    "ESTATAL" => format!("Falta CPV Estatal ({}) en SQLite", info_cagr.cve_ent),
                    _ => "Falta población CPV (PTE) en SQLite".to_string(),
                };
                (false, msg)
            } else {
                (true, String::new())
            };

            let ks = if es > 0.0 { ts / es } else { 0.0 };
            let ki = if ei > 0.0 { ti / ei } else { 0.0 };

            let (kc, cumple_kc, cumple_cul, es_cluster, observacion) = if datos_completos {
                total_validos += 1;
                // Ecuación [13]: CC = (TTS / TTI) / (TTI / PTE)
                let num = ts / ti;
                let den = ti / pte_aplicada;
                let kc_val = if den > 0.0 { num / den } else { 0.0 };
                let ok_kc = kc_val > 1.0;
                // Ecuación [14]: CULS > CULI (Ks > Ki)
                let ok_cul = ks > ki;
                let ok_cluster = ok_kc && ok_cul;

                if ok_cluster {
                    total_clusters_detectados += 1;
                }

                let obs = if ok_cluster {
                    "Clúster detectado (Kc > 1 y Ks > Ki)".to_string()
                } else if !ok_kc && !ok_cul {
                    "No cumple Kc > 1 ni Ks > Ki".to_string()
                } else if !ok_kc {
                    "No cumple Kc > 1".to_string()
                } else {
                    "No cumple Ks > Ki (escala menor a industria padre)".to_string()
                };

                (kc_val, ok_kc, ok_cul, ok_cluster, obs)
            } else {
                total_descartados += 1;
                (0.0, false, false, false, observacion_incompleto)
            };

            filas_clusters.push(FilaEspecializacionCluster {
                cvegeo: cvegeo.clone(),
                cve_ent: info_cagr.cve_ent.clone(),
                nomgeo: info_cagr.nomgeo.clone(),
                es_estatal: info_cagr.es_estatal,
                codigo_scian: cod.clone(),
                descripcion_scian: desc_sector,
                codigo_padre: cod_padre,
                descripcion_padre: desc_padre,
                periodo_economico: sol.periodo_economico,
                anio_demografico,
                ts,
                ti,
                es,
                ei,
                pte: pte_aplicada,
                ks,
                ki,
                kc,
                cumple_kc,
                cumple_cul,
                es_cluster,
                es_confidencial,
                datos_completos,
                observacion,
            });
        }
    }

    // Ordenar mostrando primero los clústeres positivos por orden geográfico
    filas_clusters.sort_by(|a, b| {
        b.es_cluster
            .cmp(&a.es_cluster)
            .then_with(|| b.datos_completos.cmp(&a.datos_completos))
            .then_with(|| a.codigo_scian.cmp(&b.codigo_scian))
            .then_with(|| a.nomgeo.cmp(&b.nomgeo))
    });

    let regiones_sincronizadas = filas_cagr
        .iter()
        .filter(|f| f.estatus == "Sincronizado")
        .count();
    let regiones_con_advertencia = filas_cagr.len().saturating_sub(regiones_sincronizadas);

    Ok(ResultadoAnalisisCAGR {
        periodo_economico: sol.periodo_economico,
        anio_demografico,
        indicador_cpv_label: etiqueta_indicador_cpv(indicador_cpv),
        modo_padre_label: etiqueta_modo_padre(modo_padre),
        modo_pte_label: etiqueta_modo_pte(modo_pte),
        regiones_participantes: filas_cagr.len(),
        regiones_sincronizadas,
        regiones_con_advertencia,
        poblacion_total_estimada,
        total_evaluados: filas_clusters.len(),
        total_validos,
        total_clusters_detectados,
        total_descartados_incompletos: total_descartados,
        total_unidades_economicas: total_ue,
        total_personal_ocupado: total_po,
        filas_cagr,
        filas_clusters,
    })
}