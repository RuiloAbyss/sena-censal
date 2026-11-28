use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntidadGeo {
    pub cve_ent: String,
    pub nomgeo: String,
    pub nom_abrev: String,
    pub pob_total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MunicipioGeo {
    pub cvegeo: String,
    pub cve_ent: String,
    pub cve_mun: String,
    pub nomgeo: String,
    pub pob_total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DestinoGeo {
    pub cvegeo: String,
    pub cve_ent: String,
    pub cve_mun: String,
    pub nomgeo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemCatalogoScian {
    pub periodo: i32,
    pub codigo_scian: String,
    pub codigo_padre: String,
    pub descripcion_scian: String,
    pub nivel: u8,
    pub indicador_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistroCPV {
    pub cvegeo: String,
    pub cve_ent: String,
    pub cve_mun: String,
    pub nomgeo: String,
    pub indicador_id: String,
    pub indicador_nombre: String,
    pub periodo: i32,
    pub valor: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistroSAIC {
    pub cvegeo: String,
    pub cve_ent: String,
    pub cve_mun: String,
    pub nomgeo: String,
    pub indicador_id: String,
    pub codigo_scian: String,
    pub descripcion_scian: String,
    pub periodo: i32,
    pub valor: f64,
    pub unidades_economicas: f64,
    pub personal_ocupado: f64,
    pub es_confidencial: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumenBD {
    pub entidades_guardadas: usize,
    pub municipios_guardados: usize,
    pub claves_scian_guardadas: usize,
    pub registros_cpv: usize,
    pub registros_saic: usize,
    pub confidenciales_saic: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EstadoDescargas {
    pub llaves_cpv: Vec<String>,
    pub llaves_saic: Vec<String>,
    pub periodos_scian_sincronizados: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParametrosConsultaAnalitica {
    pub modelo: String,
    pub cvegeo_estudio: String,
    pub nomgeo_estudio: String,
    pub cvegeo_referencia: String,
    pub anio_inicial: i32,
    pub anio_final: i32,
    pub nivel_scian_filtro: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilaResultadoAnalitico {
    pub codigo_scian: String,
    pub descripcion_scian: String,
    pub valor_inicial_region: f64,
    pub valor_final_region: f64,
    pub cagr_regional: f64,
    pub lq_inicial: f64,
    pub lq_final: f64,
    pub efecto_nacional: f64,
    pub efecto_sectorial: f64,
    pub efecto_competitivo: f64,
    pub clasificacion: String,
    pub es_confidencial: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoConsultaAnalitica {
    pub poblacion_inicial_region: f64,
    pub poblacion_final_region: f64,
    pub cagr_poblacional: f64,
    pub indice_especializacion_global: f64,
    pub total_actividades_evaluadas: usize,
    pub total_confidenciales: usize,
    pub filas: Vec<FilaResultadoAnalitico>,
}

/// Elimina registros municipales huérfanos (5 dígitos fuera de `cat_municipios`)
/// únicamente para entidades cuyo catálogo municipal ya está sincronizado.
pub fn depurar_huerfanos_cpv_db(conn: &Connection) -> Result<usize> {
    let borrados_cpv = conn.execute(
        "DELETE FROM cpv_demografia
         WHERE LENGTH(cvegeo) = 5
           AND EXISTS (
               SELECT 1 FROM cat_municipios m WHERE m.cve_ent = cpv_demografia.cve_ent
           )
           AND NOT EXISTS (
               SELECT 1 FROM cat_municipios m WHERE m.cvegeo = cpv_demografia.cvegeo
           )",
        [],
    )?;

    let borrados_saic = conn.execute(
        "DELETE FROM saic_economia
         WHERE LENGTH(cvegeo) = 5
           AND EXISTS (
               SELECT 1 FROM cat_municipios m WHERE m.cve_ent = saic_economia.cve_ent
           )
           AND NOT EXISTS (
               SELECT 1 FROM cat_municipios m WHERE m.cvegeo = saic_economia.cvegeo
           )",
        [],
    )?;

    Ok(borrados_cpv + borrados_saic)
}

pub fn init_db(db_path: &PathBuf) -> Result<()> {
    if let Some(parent) = db_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let conn = Connection::open(db_path)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS app_config (
            clave TEXT PRIMARY KEY,
            valor TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS cat_entidades (
            cve_ent TEXT PRIMARY KEY,
            nomgeo TEXT NOT NULL,
            nom_abrev TEXT NOT NULL DEFAULT '',
            pob_total INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS cat_municipios (
            cvegeo TEXT PRIMARY KEY,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nomgeo TEXT NOT NULL,
            pob_total INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS cat_scian (
            periodo INTEGER NOT NULL,
            codigo_scian TEXT NOT NULL,
            codigo_padre TEXT NOT NULL DEFAULT '',
            descripcion_scian TEXT NOT NULL,
            nivel INTEGER NOT NULL DEFAULT 2,
            indicador_id TEXT NOT NULL DEFAULT '5300000018',
            PRIMARY KEY (periodo, codigo_scian)
        );

        CREATE TABLE IF NOT EXISTS cpv_demografia (
            cvegeo TEXT NOT NULL,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nomgeo TEXT NOT NULL,
            indicador_id TEXT NOT NULL,
            indicador_nombre TEXT NOT NULL,
            periodo INTEGER NOT NULL,
            valor REAL NOT NULL DEFAULT 0.0,
            fecha_descarga DATETIME DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (cvegeo, indicador_id, periodo)
        );

        CREATE TABLE IF NOT EXISTS saic_economia (
            cvegeo TEXT NOT NULL,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nomgeo TEXT NOT NULL,
            indicador_id TEXT NOT NULL,
            codigo_scian TEXT NOT NULL,
            descripcion_scian TEXT NOT NULL,
            periodo INTEGER NOT NULL,
            valor REAL NOT NULL DEFAULT 0.0,
            unidades_economicas REAL NOT NULL DEFAULT 0.0,
            personal_ocupado REAL NOT NULL DEFAULT 0.0,
            es_confidencial INTEGER NOT NULL DEFAULT 0,
            fecha_descarga DATETIME DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (cvegeo, codigo_scian, periodo)
        );

        CREATE TABLE IF NOT EXISTS banco_analisis (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            nombre TEXT NOT NULL,
            autor TEXT NOT NULL DEFAULT '',
            descripcion TEXT NOT NULL DEFAULT '',
            config_json TEXT NOT NULL,
            serie_id TEXT NOT NULL DEFAULT '',
            creado_en DATETIME DEFAULT (datetime('now', 'localtime')),
            actualizado_en DATETIME DEFAULT (datetime('now', 'localtime'))
        );

        CREATE INDEX IF NOT EXISTS idx_cpv_ent_per ON cpv_demografia(cve_ent, periodo);
        CREATE INDEX IF NOT EXISTS idx_saic_ent_per ON saic_economia(cve_ent, periodo);
        ",
    )?;

    let _ = conn.execute(
        "ALTER TABLE saic_economia ADD COLUMN unidades_economicas REAL NOT NULL DEFAULT 0.0",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE saic_economia ADD COLUMN personal_ocupado REAL NOT NULL DEFAULT 0.0",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE banco_analisis ADD COLUMN serie_id TEXT NOT NULL DEFAULT ''",
        [],
    );

    // Saneamiento automático de claves municipales inválidas al arrancar
    let _ = depurar_huerfanos_cpv_db(&conn);
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");

    Ok(())
}

// === CONFIGURACIÓN ===

pub fn leer_config_db(db_path: &PathBuf, clave: &str) -> Option<String> {
    let conn = Connection::open(db_path).ok()?;
    conn.query_row(
        "SELECT valor FROM app_config WHERE clave = ?1",
        params![clave],
        |r| r.get::<_, String>(0),
    )
    .ok()
}

pub fn guardar_config_db(db_path: &PathBuf, clave: &str, valor: &str) -> Result<()> {
    let conn = Connection::open(db_path)?;
    conn.execute(
        "INSERT INTO app_config (clave, valor) VALUES (?1, ?2)
         ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
        params![clave, valor],
    )?;
    Ok(())
}

// === CATÁLOGOS GEOGRÁFICOS Y SCIAN ===

pub fn guardar_entidades_db(db_path: &PathBuf, entidades: &[EntidadGeo]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    let tx = conn.transaction()?;
    let mut n = 0;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO cat_entidades (cve_ent, nomgeo, nom_abrev, pob_total)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(cve_ent) DO UPDATE SET
                nomgeo = excluded.nomgeo,
                nom_abrev = excluded.nom_abrev,
                pob_total = excluded.pob_total",
        )?;
        for e in entidades {
            stmt.execute(params![e.cve_ent, e.nomgeo, e.nom_abrev, e.pob_total])?;
            n += 1;
        }
    }
    tx.commit()?;
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    Ok(n)
}

pub fn leer_entidades_db(db_path: &PathBuf) -> Result<Vec<EntidadGeo>> {
    let conn = Connection::open(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT cve_ent, nomgeo, nom_abrev, pob_total FROM cat_entidades ORDER BY cve_ent ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(EntidadGeo {
            cve_ent: r.get(0)?,
            nomgeo: r.get(1)?,
            nom_abrev: r.get(2)?,
            pob_total: r.get(3)?,
        })
    })?;
    let mut lista = Vec::new();
    for r in rows {
        lista.push(r?);
    }
    Ok(lista)
}

pub fn guardar_municipios_db(db_path: &PathBuf, municipios: &[MunicipioGeo]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    let tx = conn.transaction()?;
    let mut n = 0;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO cat_municipios (cvegeo, cve_ent, cve_mun, nomgeo, pob_total)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(cvegeo) DO UPDATE SET
                cve_ent = excluded.cve_ent,
                cve_mun = excluded.cve_mun,
                nomgeo = excluded.nomgeo,
                pob_total = excluded.pob_total",
        )?;
        for m in municipios {
            stmt.execute(params![m.cvegeo, m.cve_ent, m.cve_mun, m.nomgeo, m.pob_total])?;
            n += 1;
        }
    }
    tx.commit()?;
    let _ = depurar_huerfanos_cpv_db(&conn);
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    Ok(n)
}

pub fn leer_municipios_por_entidad_db(
    db_path: &PathBuf,
    cve_ent: &str,
) -> Result<Vec<MunicipioGeo>> {
    let conn = Connection::open(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT cvegeo, cve_ent, cve_mun, nomgeo, pob_total
         FROM cat_municipios
         WHERE cve_ent = ?1
         ORDER BY cve_mun ASC",
    )?;
    let rows = stmt.query_map(params![cve_ent], |r| {
        Ok(MunicipioGeo {
            cvegeo: r.get(0)?,
            cve_ent: r.get(1)?,
            cve_mun: r.get(2)?,
            nomgeo: r.get(3)?,
            pob_total: r.get(4)?,
        })
    })?;
    let mut lista = Vec::new();
    for r in rows {
        lista.push(r?);
    }
    Ok(lista)
}

pub fn guardar_catalogo_scian_db(db_path: &PathBuf, items: &[ItemCatalogoScian]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    let tx = conn.transaction()?;
    let mut n = 0;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO cat_scian (periodo, codigo_scian, codigo_padre, descripcion_scian, nivel, indicador_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(periodo, codigo_scian) DO UPDATE SET
                codigo_padre = excluded.codigo_padre,
                descripcion_scian = excluded.descripcion_scian,
                nivel = excluded.nivel,
                indicador_id = excluded.indicador_id",
        )?;
        for it in items {
            stmt.execute(params![
                it.periodo,
                it.codigo_scian,
                it.codigo_padre,
                it.descripcion_scian,
                it.nivel,
                it.indicador_id
            ])?;
            n += 1;
        }
    }
    tx.commit()?;
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    Ok(n)
}

pub fn leer_catalogo_scian_por_periodo_db(
    db_path: &PathBuf,
    periodo: i32,
) -> Result<Vec<ItemCatalogoScian>> {
    let conn = Connection::open(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT periodo, codigo_scian, codigo_padre, descripcion_scian, nivel, indicador_id
         FROM cat_scian
         WHERE periodo = ?1
           AND (codigo_scian = '31-33' OR codigo_scian LIKE '31%' OR codigo_scian LIKE '32%' OR codigo_scian LIKE '33%')
         ORDER BY codigo_scian ASC",
    )?;
    let rows = stmt.query_map(params![periodo], |r| {
        Ok(ItemCatalogoScian {
            periodo: r.get(0)?,
            codigo_scian: r.get(1)?,
            codigo_padre: r.get(2)?,
            descripcion_scian: r.get(3)?,
            nivel: r.get(4)?,
            indicador_id: r.get(5)?,
        })
    })?;
    let mut lista = Vec::new();
    for r in rows {
        lista.push(r?);
    }
    Ok(lista)
}

// === INSERCIÓN DE LOTES CPV Y SAIC ===

pub fn insertar_lote_cpv(db_path: &PathBuf, lote: &[RegistroCPV]) -> Result<usize> {
    if lote.is_empty() {
        return Ok(0);
    }
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(15))?;
    let tx = conn.transaction()?;
    let mut insertados = 0;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO cpv_demografia (
                cvegeo, cve_ent, cve_mun, nomgeo, indicador_id, indicador_nombre, periodo, valor, fecha_descarga
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, CURRENT_TIMESTAMP)
             ON CONFLICT(cvegeo, indicador_id, periodo) DO UPDATE SET
                nomgeo = excluded.nomgeo,
                indicador_nombre = excluded.indicador_nombre,
                valor = excluded.valor,
                fecha_descarga = CURRENT_TIMESTAMP",
        )?;
        for r in lote {
            stmt.execute(params![
                r.cvegeo.trim(),
                r.cve_ent.trim(),
                r.cve_mun.trim(),
                r.nomgeo.trim(),
                r.indicador_id.trim(),
                r.indicador_nombre.trim(),
                r.periodo,
                r.valor
            ])?;
            insertados += 1;
        }
    }
    tx.commit()?;
    let _ = depurar_huerfanos_cpv_db(&conn);
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    Ok(insertados)
}

pub fn insertar_lote_saic(db_path: &PathBuf, lote: &[RegistroSAIC]) -> Result<usize> {
    if lote.is_empty() {
        return Ok(0);
    }
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(15))?;
    let tx = conn.transaction()?;
    let mut insertados = 0;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO saic_economia (
                cvegeo, cve_ent, cve_mun, nomgeo, indicador_id,
                codigo_scian, descripcion_scian, periodo, valor,
                unidades_economicas, personal_ocupado, es_confidencial, fecha_descarga
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, CURRENT_TIMESTAMP)
             ON CONFLICT(cvegeo, codigo_scian, periodo) DO UPDATE SET
                nomgeo = excluded.nomgeo,
                indicador_id = excluded.indicador_id,
                descripcion_scian = excluded.descripcion_scian,
                valor = excluded.valor,
                unidades_economicas = excluded.unidades_economicas,
                personal_ocupado = excluded.personal_ocupado,
                es_confidencial = excluded.es_confidencial,
                fecha_descarga = CURRENT_TIMESTAMP",
        )?;
        for r in lote {
            stmt.execute(params![
                r.cvegeo.trim(),
                r.cve_ent.trim(),
                r.cve_mun.trim(),
                r.nomgeo.trim(),
                r.indicador_id.trim(),
                r.codigo_scian.trim(),
                r.descripcion_scian.trim(),
                r.periodo,
                r.valor,
                r.unidades_economicas,
                r.personal_ocupado,
                if r.es_confidencial { 1 } else { 0 }
            ])?;
            insertados += 1;
        }
    }
    tx.commit()?;
    let _ = depurar_huerfanos_cpv_db(&conn);
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    Ok(insertados)
}

// === CONSULTAS DINÁMICAS POR TABLA ===

fn extraer_id_numerico_rango(indicador_id: &str) -> Option<&str> {
    if let Some(suf) = indicador_id
        .strip_prefix("RANGOS_EDAD:")
        .or_else(|| indicador_id.strip_prefix("RANGOS_EDAD_4:"))
        .or_else(|| indicador_id.strip_prefix("POBLACION_RANGOS_EDAD:"))
    {
        return Some(suf.trim());
    }
    if indicador_id.len() == 10
        && indicador_id.starts_with("1002000")
        && !matches!(indicador_id, "1002000001" | "1002000002" | "1002000003")
    {
        return Some(indicador_id);
    }
    None
}

pub fn consultar_cpv_dinamico_db(
    db_path: &PathBuf,
    cve_ent: &str,
    cvegeos_filtro: &[String],
    periodos_filtro: &[i32],
    indicadores_filtro: &[String],
) -> Result<Vec<RegistroCPV>> {
    let conn = Connection::open(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT cvegeo, cve_ent, cve_mun, nomgeo, indicador_id, indicador_nombre, periodo, valor
         FROM cpv_demografia
         WHERE (?1 = '' OR cve_ent = ?1 OR cvegeo = ?1)
         ORDER BY cvegeo ASC, periodo DESC, indicador_id ASC",
    )?;

    let ent_param = if cve_ent == "00" { "00" } else { cve_ent };
    let rows = stmt.query_map(params![ent_param], |r| {
        Ok(RegistroCPV {
            cvegeo: r.get(0)?,
            cve_ent: r.get(1)?,
            cve_mun: r.get(2)?,
            nomgeo: r.get(3)?,
            indicador_id: r.get(4)?,
            indicador_nombre: r.get(5)?,
            periodo: r.get(6)?,
            valor: r.get(7)?,
        })
    })?;

    let set_geo: HashSet<&str> = cvegeos_filtro.iter().map(|s| s.as_str()).collect();
    let set_per: HashSet<i32> = periodos_filtro.iter().copied().collect();
    let set_ind: HashSet<&str> = indicadores_filtro.iter().map(|s| s.as_str()).collect();

    let pide_todos_rangos = set_ind.contains("POBLACION_RANGOS_EDAD")
        || set_ind.contains("RANGOS_EDAD")
        || set_ind.contains("RANGOS_EDAD_4");

    let rangos_especificos: HashSet<&str> = indicadores_filtro
        .iter()
        .filter_map(|s| extraer_id_numerico_rango(s))
        .collect();

    let mut lista = Vec::new();
    for r in rows.flatten() {
        if !set_geo.is_empty() && !set_geo.contains(r.cvegeo.as_str()) {
            continue;
        }
        if !set_per.is_empty() && !set_per.contains(&r.periodo) {
            continue;
        }
        if !set_ind.is_empty() {
            let coincide_directo = set_ind.contains(r.indicador_id.as_str());
            let id_rango_fila = extraer_id_numerico_rango(r.indicador_id.as_str());
            let coincide_todos_rangos = pide_todos_rangos && id_rango_fila.is_some();
            let coincide_rango_especifico = id_rango_fila
                .map(|rid| rangos_especificos.contains(rid))
                .unwrap_or(false);

            if !coincide_directo && !coincide_todos_rangos && !coincide_rango_especifico {
                continue;
            }
        }
        lista.push(r);
    }
    Ok(lista)
}

pub fn consultar_saic_dinamico_db(
    db_path: &PathBuf,
    cve_ent: &str,
    cvegeos_filtro: &[String],
    periodo: i32,
    codigos_scian_filtro: &[String],
    nivel_scian: usize,
) -> Result<Vec<RegistroSAIC>> {
    let conn = Connection::open(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT cvegeo, cve_ent, cve_mun, nomgeo, indicador_id, codigo_scian, descripcion_scian,
                periodo, valor, unidades_economicas, personal_ocupado, es_confidencial
         FROM saic_economia
         WHERE (?1 = '' OR cve_ent = ?1 OR cvegeo = ?1)
           AND (?2 = 0 OR periodo = ?2)
           AND (codigo_scian = '31-33' OR codigo_scian LIKE '31%' OR codigo_scian LIKE '32%' OR codigo_scian LIKE '33%')
         ORDER BY cvegeo ASC, codigo_scian ASC",
    )?;

    let ent_param = if cve_ent == "00" { "00" } else { cve_ent };
    let rows = stmt.query_map(params![ent_param, periodo], |r| {
        Ok(RegistroSAIC {
            cvegeo: r.get(0)?,
            cve_ent: r.get(1)?,
            cve_mun: r.get(2)?,
            nomgeo: r.get(3)?,
            indicador_id: r.get(4)?,
            codigo_scian: r.get(5)?,
            descripcion_scian: r.get(6)?,
            periodo: r.get(7)?,
            valor: r.get(8)?,
            unidades_economicas: r.get(9)?,
            personal_ocupado: r.get(10)?,
            es_confidencial: r.get::<_, i32>(11)? == 1,
        })
    })?;

    let set_geo: HashSet<&str> = cvegeos_filtro.iter().map(|s| s.as_str()).collect();
    let set_scian: HashSet<&str> = codigos_scian_filtro.iter().map(|s| s.as_str()).collect();

    let mut lista = Vec::new();
    for r in rows.flatten() {
        if !set_geo.is_empty() && !set_geo.contains(r.cvegeo.as_str()) {
            continue;
        }
        if !set_scian.is_empty() && !set_scian.contains(r.codigo_scian.as_str()) {
            continue;
        }
        if nivel_scian > 0 {
            let len_cod = if r.codigo_scian == "31-33" {
                2
            } else {
                r.codigo_scian.len()
            };
            if len_cod != nivel_scian {
                continue;
            }
        }
        lista.push(r);
    }
    Ok(lista)
}

// === CONSULTA ANALÍTICA REGIONAL (CAGR, LQ, KRUGMAN, SHIFT-SHARE) ===

pub fn ejecutar_consulta_analitica_db(
    db_path: &PathBuf,
    p: ParametrosConsultaAnalitica,
) -> Result<ResultadoConsultaAnalitica> {
    let conn = Connection::open(db_path)?;
    let n_anios = (p.anio_final - p.anio_inicial).max(1) as f64;

    let pob_ini: f64 = conn
        .query_row(
            "SELECT valor FROM cpv_demografia
             WHERE cvegeo = ?1 AND indicador_id = '1002000001'
             ORDER BY ABS(periodo - ?2) ASC LIMIT 1",
            params![p.cvegeo_estudio, p.anio_inicial],
            |r| r.get(0),
        )
        .unwrap_or(0.0);

    let pob_fin: f64 = conn
        .query_row(
            "SELECT valor FROM cpv_demografia
             WHERE cvegeo = ?1 AND indicador_id = '1002000001'
             ORDER BY ABS(periodo - ?2) ASC LIMIT 1",
            params![p.cvegeo_estudio, p.anio_final],
            |r| r.get(0),
        )
        .unwrap_or(0.0);

    let cagr_pob = if pob_ini > 0.0 && pob_fin > 0.0 {
        ((pob_fin / pob_ini).powf(1.0 / n_anios) - 1.0) * 100.0
    } else {
        0.0
    };

    let mut reg_ini: BTreeMap<String, (String, f64, bool)> = BTreeMap::new();
    let mut reg_fin: BTreeMap<String, (String, f64, bool)> = BTreeMap::new();
    let mut ref_ini: HashMap<String, f64> = HashMap::new();
    let mut ref_fin: HashMap<String, f64> = HashMap::new();

    {
        let mut stmt = conn.prepare(
            "SELECT cvegeo, codigo_scian, descripcion_scian, periodo, valor, es_confidencial
             FROM saic_economia
             WHERE cvegeo IN (?1, ?2)
               AND periodo IN (?3, ?4)
               AND (codigo_scian = '31-33' OR codigo_scian LIKE '31%' OR codigo_scian LIKE '32%' OR codigo_scian LIKE '33%')",
        )?;
        let rows = stmt.query_map(
            params![
                p.cvegeo_estudio,
                p.cvegeo_referencia,
                p.anio_inicial,
                p.anio_final
            ],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i32>(3)?,
                    r.get::<_, f64>(4)?,
                    r.get::<_, i32>(5)? == 1,
                ))
            },
        )?;

        for item in rows.flatten() {
            let (geo, cod, desc, per, val, conf) = item;
            if p.nivel_scian_filtro > 0 {
                let len_c = if cod == "31-33" { 2 } else { cod.len() };
                if len_c != p.nivel_scian_filtro {
                    continue;
                }
            }

            if geo == p.cvegeo_estudio {
                if per == p.anio_inicial {
                    reg_ini.insert(cod, (desc, val, conf));
                } else if per == p.anio_final {
                    reg_fin.insert(cod, (desc, val, conf));
                }
            } else if geo == p.cvegeo_referencia {
                if per == p.anio_inicial {
                    ref_ini.insert(cod, val);
                } else if per == p.anio_final {
                    ref_fin.insert(cod, val);
                }
            }
        }
    }

    let tot_reg_ini: f64 = reg_ini.values().map(|v| v.1).sum::<f64>().max(1.0);
    let tot_reg_fin: f64 = reg_fin.values().map(|v| v.1).sum::<f64>().max(1.0);
    let tot_ref_ini: f64 = ref_ini.values().sum::<f64>().max(1.0);
    let tot_ref_fin: f64 = ref_fin.values().sum::<f64>().max(1.0);
    let tasa_nac_global = (tot_ref_fin - tot_ref_ini) / tot_ref_ini;

    let mut todas_claves: Vec<String> = reg_ini.keys().chain(reg_fin.keys()).cloned().collect();
    todas_claves.sort();
    todas_claves.dedup();

    let mut filas = Vec::new();
    let mut krugman_sum = 0.0;
    let mut total_conf = 0;

    for cod in todas_claves {
        let (desc_i, val_ri, conf_i) = reg_ini
            .get(&cod)
            .cloned()
            .unwrap_or((String::new(), 0.0, false));
        let (desc_f, val_rf, conf_f) = reg_fin
            .get(&cod)
            .cloned()
            .unwrap_or((desc_i.clone(), 0.0, false));

        let desc = if !desc_f.is_empty() { desc_f } else { desc_i };
        let es_conf = conf_i || conf_f;
        if es_conf {
            total_conf += 1;
        }

        let val_ni = *ref_ini.get(&cod).unwrap_or(&0.0);
        let val_nf = *ref_fin.get(&cod).unwrap_or(&0.0);

        let part_ri = val_ri / tot_reg_ini;
        let part_rf = val_rf / tot_reg_fin;
        let part_ni = (val_ni / tot_ref_ini).max(1e-9);
        let part_nf = (val_nf / tot_ref_fin).max(1e-9);

        let lq_ini = if val_ni > 0.0 { part_ri / part_ni } else { 0.0 };
        let lq_fin = if val_nf > 0.0 { part_rf / part_nf } else { 0.0 };

        krugman_sum += (part_rf - (val_nf / tot_ref_fin)).abs();

        let cagr_reg = if val_ri > 0.0 && val_rf > 0.0 {
            ((val_rf / val_ri).powf(1.0 / n_anios) - 1.0) * 100.0
        } else {
            0.0
        };

        let tasa_sec_nac = if val_ni > 0.0 {
            (val_nf - val_ni) / val_ni
        } else {
            0.0
        };
        let ef_nac = val_ri * tasa_nac_global;
        let ef_sec = val_ri * (tasa_sec_nac - tasa_nac_global);
        let ef_comp = (val_rf - val_ri) - (ef_nac + ef_sec);

        let clasificacion = if lq_fin >= 1.25 && ef_comp > 0.0 {
            "Clúster Líder / Especializado y Competitivo".to_string()
        } else if lq_fin >= 1.0 {
            "Especialización Regional Consolidada".to_string()
        } else if ef_comp > 0.0 {
            "Actividad Emergente en Expansión".to_string()
        } else {
            "Actividad Local / No Especializada".to_string()
        };

        filas.push(FilaResultadoAnalitico {
            codigo_scian: cod,
            descripcion_scian: desc,
            valor_inicial_region: val_ri,
            valor_final_region: val_rf,
            cagr_regional: cagr_reg,
            lq_inicial: lq_ini,
            lq_final: lq_fin,
            efecto_nacional: ef_nac,
            efecto_sectorial: ef_sec,
            efecto_competitivo: ef_comp,
            clasificacion,
            es_confidencial: es_conf,
        });
    }

    Ok(ResultadoConsultaAnalitica {
        poblacion_inicial_region: pob_ini,
        poblacion_final_region: pob_fin,
        cagr_poblacional: cagr_pob,
        indice_especializacion_global: 0.5 * krugman_sum,
        total_actividades_evaluadas: filas.len(),
        total_confidenciales: total_conf,
        filas,
    })
}

// === RESUMEN HUD Y LIMPIEZA ===

pub fn obtener_resumen_bd(db_path: &PathBuf) -> Result<ResumenBD> {
    let conn = Connection::open(db_path)?;
    let entidades_guardadas: usize = conn
        .query_row("SELECT COUNT(*) FROM cat_entidades", [], |r| r.get(0))
        .unwrap_or(0);
    let municipios_guardados: usize = conn
        .query_row("SELECT COUNT(*) FROM cat_municipios", [], |r| r.get(0))
        .unwrap_or(0);
    let claves_scian_guardadas: usize = conn
        .query_row("SELECT COUNT(*) FROM cat_scian", [], |r| r.get(0))
        .unwrap_or(0);
    let registros_cpv: usize = conn
        .query_row("SELECT COUNT(*) FROM cpv_demografia", [], |r| r.get(0))
        .unwrap_or(0);
    let registros_saic: usize = conn
        .query_row("SELECT COUNT(*) FROM saic_economia", [], |r| r.get(0))
        .unwrap_or(0);
    let confidenciales_saic: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM saic_economia WHERE es_confidencial = 1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    Ok(ResumenBD {
        entidades_guardadas,
        municipios_guardados,
        claves_scian_guardadas,
        registros_cpv,
        registros_saic,
        confidenciales_saic,
    })
}

pub fn obtener_estado_descargas_db(db_path: &PathBuf) -> Result<EstadoDescargas> {
    let conn = Connection::open(db_path)?;

    let mut llaves_cpv = Vec::new();
    if let Ok(mut stmt) = conn
        .prepare("SELECT DISTINCT cvegeo || '|' || indicador_id || '|' || periodo FROM cpv_demografia")
    {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
            for k in rows.flatten() {
                llaves_cpv.push(k);
            }
        }
    }

    let mut llaves_saic = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT DISTINCT cvegeo || '|' || codigo_scian || '|' || periodo
         FROM saic_economia
         WHERE codigo_scian = '31-33' OR codigo_scian LIKE '31%' OR codigo_scian LIKE '32%' OR codigo_scian LIKE '33%'",
    ) {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
            for k in rows.flatten() {
                llaves_saic.push(k);
            }
        }
    }

    let mut periodos_scian_sincronizados = Vec::new();
    if let Ok(mut stmt) =
        conn.prepare("SELECT DISTINCT periodo FROM cat_scian ORDER BY periodo ASC")
    {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, i32>(0)) {
            for p in rows.flatten() {
                periodos_scian_sincronizados.push(p);
            }
        }
    }

    Ok(EstadoDescargas {
        llaves_cpv,
        llaves_saic,
        periodos_scian_sincronizados,
    })
}

pub fn limpiar_datos_por_estado_db(db_path: &PathBuf, cve_ent: &str) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    let tx = conn.transaction()?;
    let borrados_cpv = tx.execute(
        "DELETE FROM cpv_demografia WHERE cve_ent = ?1 OR cvegeo = ?1",
        params![cve_ent],
    )?;
    let borrados_saic = tx.execute(
        "DELETE FROM saic_economia WHERE cve_ent = ?1 OR cvegeo = ?1",
        params![cve_ent],
    )?;
    tx.commit()?;
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    Ok(borrados_cpv + borrados_saic)
}

pub fn limpiar_datos_por_municipio_db(db_path: &PathBuf, cvegeo: &str) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    let tx = conn.transaction()?;
    let borrados_cpv = tx.execute(
        "DELETE FROM cpv_demografia WHERE cvegeo = ?1",
        params![cvegeo],
    )?;
    let borrados_saic = tx.execute(
        "DELETE FROM saic_economia WHERE cvegeo = ?1",
        params![cvegeo],
    )?;
    tx.commit()?;
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    Ok(borrados_cpv + borrados_saic)
}

pub fn limpiar_base_datos_total_db(
    db_path: &PathBuf,
    incluir_catalogos_geo_y_scian: bool,
) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    conn.execute_batch("PRAGMA foreign_keys = OFF;")?;

    let tx = conn.transaction()?;
    let mut total = 0;
    total += tx.execute("DELETE FROM cpv_demografia", [])?;
    total += tx.execute("DELETE FROM saic_economia", [])?;

    if incluir_catalogos_geo_y_scian {
        total += tx.execute("DELETE FROM cat_scian", [])?;
        total += tx.execute("DELETE FROM cat_municipios", [])?;
        total += tx.execute("DELETE FROM cat_entidades", [])?;
    }

    tx.commit()?;
    let _ = conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA wal_checkpoint(TRUNCATE);");
    Ok(total)
}