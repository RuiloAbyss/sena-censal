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
    /// "1002000001" (Total), "1002000002" (Hombres), "1002000003" (Mujeres) o "EDAD_LABORAL"
    pub indicador_cpv: String,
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
pub struct FilaMatrizAnalisis {
    pub cvegeo: String,
    pub cve_ent: String,
    pub nomgeo: String,
    pub codigo_scian: String,
    pub descripcion_scian: String,
    pub periodo_economico: i32,
    pub poblacion_estimada: f64,
    pub cagr_anual_pct: f64,
    pub unidades_economicas: f64,
    pub personal_ocupado: f64,
    pub po_por_mil_hab: f64,
    pub es_confidencial: bool,
    pub tiene_dato_saic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoAnalisisCAGR {
    pub periodo_economico: i32,
    pub indicador_cpv_label: String,
    pub regiones_participantes: usize,
    pub regiones_sincronizadas: usize,
    pub regiones_con_advertencia: usize,
    pub poblacion_total_estimada: f64,
    pub total_unidades_economicas: f64,
    pub total_personal_ocupado: f64,
    pub filas_cagr: Vec<FilaPoblacionCAGR>,
    pub filas_matriz: Vec<FilaMatrizAnalisis>,
}

fn nivel_codigo_scian(cod: &str) -> u8 {
    let c = cod.trim();
    if c == "31-33" || c.len() <= 2 {
        2
    } else {
        c.len().min(6) as u8
    }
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
        "1002000001" => "Población total".to_string(),
        "1002000002" => "Población total hombres".to_string(),
        "1002000003" => "Población total mujeres".to_string(),
        "EDAD_LABORAL" => "Población en edad laboral (15 a 64 años)".to_string(),
        otro => otro.to_string(),
    }
}

/// Obtiene los estados, municipios, periodos SAIC e industrias 31-33 disponibles en SQLite
/// para poblar los filtros de la sección de Análisis.
pub fn obtener_opciones_analisis_db(db_path: &PathBuf) -> Result<OpcionesAnalisis, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;

    // 1. Nombres de entidades desde cat_entidades
    let mut nombres_ent: HashMap<String, String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT cve_ent, nomgeo FROM cat_entidades") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        {
            for (k, v) in rows.flatten() {
                nombres_ent.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    nombres_ent
        .entry("00".to_string())
        .or_insert_with(|| "Estados Unidos Mexicanos (Nacional)".to_string());

    // 2. Acumular regiones presentes en CPV y/o SAIC
    // cvegeo -> (cve_ent, cve_mun, nomgeo, periodos_cpv, periodos_saic)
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

    // 3. Industrias 31-33 disponibles por periodo en saic_economia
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

/// Obtiene la serie histórica de población {(anio -> valor)} para un `cvegeo`
/// según el indicador demográfico elegido.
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
        // periodo -> (id_10_digitos -> valor) para evitar duplicados entre RANGOS_EDAD y RANGOS_EDAD_4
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

    // Respaldar nombre desde saic_economia o catálogos si no había registros CPV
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
        if let Ok(nom) = conn.query_row(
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

/// Selecciona los 2 censos CPV más cercanos al periodo económico objetivo y aplica CAGR geométrico:
/// r = (P2 / P1)^(1 / (t2 - t1)) - 1
/// P_est(t_CE) = P1 * (1 + r)^(t_CE - t1)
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

    // Ordenar todos los censos disponibles por cercanía al periodo económico
    let mut ordenados: Vec<(i32, f64)> = serie.iter().map(|(&a, &v)| (a, v)).collect();
    ordenados.sort_by(|a, b| {
        let da = (a.0 - periodo_objetivo).abs();
        let db = (b.0 - periodo_objetivo).abs();
        da.cmp(&db).then_with(|| a.0.cmp(&b.0))
    });

    // Tomar los 2 más próximos y ordenarlos cronológicamente (t1 < t2)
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

/// Ejecuta el Paso 1 del Análisis Regional:
/// 1) Sincroniza la población de cada estado/municipio participante al año económico mediante CAGR.
/// 2) Cruza la población sincronizada con las industrias SCIAN seleccionadas para ese periodo.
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
        "1002000001"
    } else {
        sol.indicador_cpv.trim()
    };

    // Deduplicar destinos y códigos manteniendo orden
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

    // 1. Calcular CAGR poblacional para cada región participante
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
            sol.periodo_economico,
        );
        mapa_cagr_por_geo.insert(cvegeo.clone(), fila.clone());
        filas_cagr.push(fila);
    }

    // 2. Cargar descripciones SCIAN y datos económicos del periodo seleccionado
    let mut desc_scian: HashMap<String, String> = HashMap::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT codigo_scian, descripcion_scian FROM cat_scian WHERE periodo = ?1",
    ) {
        if let Ok(rows) =
            stmt.query_map(params![sol.periodo_economico], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
        {
            for (c, d) in rows.flatten() {
                desc_scian.insert(c.trim().to_string(), d.trim().to_string());
            }
        }
    }

    // (cvegeo, codigo_scian) -> (descripcion, ue, po, es_confidencial)
    let mut mapa_saic: HashMap<(String, String), (String, f64, f64, bool)> = HashMap::new();
    let set_geo: HashSet<&str> = cvegeos_unicos.iter().map(|s| s.as_str()).collect();
    let set_cod: HashSet<&str> = codigos_unicos.iter().map(|s| s.as_str()).collect();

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
                if set_geo.contains(g) && set_cod.contains(c) {
                    let d = desc.trim().to_string();
                    if !d.is_empty() {
                        desc_scian.entry(c.to_string()).or_insert_with(|| d.clone());
                    }
                    mapa_saic.insert((g.to_string(), c.to_string()), (d, ue, po, conf));
                }
            }
        }
    }

    // 3. Construir matriz integrada (Región participante × Industria SCIAN)
    let mut filas_matriz = Vec::new();
    let mut total_ue = 0.0;
    let mut total_po = 0.0;

    for cvegeo in &cvegeos_unicos {
        let Some(info_cagr) = mapa_cagr_por_geo.get(cvegeo) else {
            continue;
        };

        for cod in &codigos_unicos {
            let (desc, ue, po, es_conf, tiene_dato_saic) =
                if let Some((d, u, p, cf)) = mapa_saic.get(&(cvegeo.clone(), cod.clone())) {
                    (d.clone(), *u, *p, *cf, true)
                } else {
                    let d = desc_scian
                        .get(cod)
                        .cloned()
                        .unwrap_or_else(|| format!("Actividad SCIAN {}", cod));
                    (d, 0.0, 0.0, false, false)
                };

            total_ue += ue;
            total_po += po;

            let po_por_mil_hab = if info_cagr.poblacion_estimada > 0.0 && po > 0.0 {
                (po / info_cagr.poblacion_estimada) * 1000.0
            } else {
                0.0
            };

            filas_matriz.push(FilaMatrizAnalisis {
                cvegeo: cvegeo.clone(),
                cve_ent: info_cagr.cve_ent.clone(),
                nomgeo: info_cagr.nomgeo.clone(),
                codigo_scian: cod.clone(),
                descripcion_scian: desc,
                periodo_economico: sol.periodo_economico,
                poblacion_estimada: info_cagr.poblacion_estimada,
                cagr_anual_pct: info_cagr.cagr_anual_pct,
                unidades_economicas: ue,
                personal_ocupado: po,
                po_por_mil_hab,
                es_confidencial: es_conf,
                tiene_dato_saic,
            });
        }
    }

    let regiones_sincronizadas = filas_cagr
        .iter()
        .filter(|f| f.estatus == "Sincronizado")
        .count();
    let regiones_con_advertencia = filas_cagr.len().saturating_sub(regiones_sincronizadas);
    let poblacion_total_estimada: f64 = filas_cagr.iter().map(|f| f.poblacion_estimada).sum();

    Ok(ResultadoAnalisisCAGR {
        periodo_economico: sol.periodo_economico,
        indicador_cpv_label: etiqueta_indicador_cpv(indicador_cpv),
        regiones_participantes: filas_cagr.len(),
        regiones_sincronizadas,
        regiones_con_advertencia,
        poblacion_total_estimada,
        total_unidades_economicas: total_ue,
        total_personal_ocupado: total_po,
        filas_cagr,
        filas_matriz,
    })
}