use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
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
    pub es_confidencial: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumenBD {
    pub entidades_guardadas: i64,
    pub municipios_guardados: i64,
    pub claves_scian_guardadas: i64,
    pub registros_cpv: i64,
    pub registros_saic: i64,
    pub confidenciales_saic: i64,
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
    pub parametros: ParametrosConsultaAnalitica,
    pub poblacion_inicial_region: f64,
    pub poblacion_final_region: f64,
    pub cagr_poblacional: f64,
    pub indice_especializacion_global: f64,
    pub total_actividades_evaluadas: usize,
    pub total_confidenciales: usize,
    pub filas: Vec<FilaResultadoAnalitico>,
}

pub fn init_db(db_path: &PathBuf) -> Result<()> {
    if let Some(parent) = db_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent).expect("No se pudo crear el directorio de SQLite");
        }
    }

    let conn = Connection::open(db_path)?;

    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA foreign_keys = OFF;
        ",
    )?;

    let esquema_valido: bool = conn
        .prepare("SELECT periodo, codigo_scian FROM cat_scian LIMIT 1")
        .is_ok()
        && conn
            .prepare("SELECT cvegeo, codigo_scian, periodo, valor FROM saic_economia LIMIT 1")
            .is_ok()
        && conn
            .prepare("SELECT clave, valor FROM sys_config LIMIT 1")
            .is_ok();

    if !esquema_valido {
        conn.execute_batch(
            "
            DROP TABLE IF EXISTS saic_economia;
            DROP TABLE IF EXISTS cat_scian;
            DROP TABLE IF EXISTS sys_config;
            ",
        )?;
    }

    conn.execute_batch(
        "
        -- Tabla de configuración y credenciales gestionadas 100% por el sistema
        CREATE TABLE IF NOT EXISTS sys_config (
            clave TEXT PRIMARY KEY,
            valor TEXT NOT NULL,
            fecha_actualizacion DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS cat_entidades (
            cve_ent TEXT PRIMARY KEY,
            nomgeo TEXT NOT NULL,
            nom_abrev TEXT NOT NULL,
            pob_total INTEGER DEFAULT 0,
            fecha_sincronizacion DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        CREATE TABLE IF NOT EXISTS cat_municipios (
            cvegeo TEXT PRIMARY KEY,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nomgeo TEXT NOT NULL,
            pob_total INTEGER DEFAULT 0,
            fecha_sincronizacion DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY(cve_ent) REFERENCES cat_entidades(cve_ent)
        );

        CREATE TABLE IF NOT EXISTS cat_scian (
            periodo INTEGER NOT NULL,
            codigo_scian TEXT NOT NULL,
            codigo_padre TEXT NOT NULL,
            descripcion_scian TEXT NOT NULL,
            nivel INTEGER NOT NULL,
            indicador_id TEXT NOT NULL,
            fecha_sincronizacion DATETIME DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (periodo, codigo_scian)
        );

        CREATE TABLE IF NOT EXISTS cpv_demografia (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            cvegeo TEXT NOT NULL,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nomgeo TEXT NOT NULL,
            indicador_id TEXT NOT NULL,
            indicador_nombre TEXT NOT NULL,
            periodo INTEGER NOT NULL,
            valor REAL NOT NULL,
            fecha_descarga DATETIME DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(cvegeo, indicador_id, periodo)
        );

        CREATE TABLE IF NOT EXISTS saic_economia (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            cvegeo TEXT NOT NULL,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nomgeo TEXT NOT NULL,
            indicador_id TEXT NOT NULL,
            codigo_scian TEXT NOT NULL,
            descripcion_scian TEXT NOT NULL,
            periodo INTEGER NOT NULL,
            valor REAL NOT NULL,
            es_confidencial INTEGER DEFAULT 0,
            fecha_descarga DATETIME DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(cvegeo, codigo_scian, periodo)
        );

        CREATE INDEX IF NOT EXISTS idx_mun_ent ON cat_municipios(cve_ent);
        CREATE INDEX IF NOT EXISTS idx_scian_periodo ON cat_scian(periodo, codigo_padre);
        CREATE INDEX IF NOT EXISTS idx_cpv_busqueda ON cpv_demografia(cvegeo, periodo, indicador_id);
        CREATE INDEX IF NOT EXISTS idx_saic_busqueda ON saic_economia(cvegeo, periodo, codigo_scian);

        PRAGMA foreign_keys = ON;
        ",
    )?;

    Ok(())
}

// === GESTIÓN INTERNA DEL UUID / TOKEN EN SQLITE ===

pub fn leer_config_db(db_path: &PathBuf, clave: &str) -> Option<String> {
    if let Ok(conn) = Connection::open(db_path) {
        let mut stmt = conn.prepare("SELECT valor FROM sys_config WHERE clave = ?1").ok()?;
        let res: Result<String> = stmt.query_row(params![clave], |r| r.get(0));
        res.ok()
    } else {
        None
    }
}

pub fn guardar_config_db(db_path: &PathBuf, clave: &str, valor: &str) -> Result<()> {
    let conn = Connection::open(db_path)?;
    conn.execute(
        "INSERT INTO sys_config (clave, valor, fecha_actualizacion) VALUES (?1, ?2, CURRENT_TIMESTAMP)
         ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor, fecha_actualizacion = CURRENT_TIMESTAMP",
        params![clave, valor],
    )?;
    Ok(())
}

// === CATÁLOGOS Y OBSERVACIONES ===

pub fn guardar_entidades_db(db_path: &PathBuf, entidades: &[EntidadGeo]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO cat_entidades (cve_ent, nomgeo, nom_abrev, pob_total, fecha_sincronizacion)
             VALUES (?1, ?2, ?3, ?4, CURRENT_TIMESTAMP)
             ON CONFLICT(cve_ent) DO UPDATE SET
                nomgeo = excluded.nomgeo,
                nom_abrev = excluded.nom_abrev,
                pob_total = excluded.pob_total,
                fecha_sincronizacion = CURRENT_TIMESTAMP",
        )?;
        for e in entidades {
            stmt.execute(params![e.cve_ent, e.nomgeo, e.nom_abrev, e.pob_total])?;
        }
    }
    tx.commit()?;
    Ok(entidades.len())
}

pub fn guardar_municipios_db(db_path: &PathBuf, municipios: &[MunicipioGeo]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO cat_municipios (cvegeo, cve_ent, cve_mun, nomgeo, pob_total, fecha_sincronizacion)
             VALUES (?1, ?2, ?3, ?4, ?5, CURRENT_TIMESTAMP)
             ON CONFLICT(cvegeo) DO UPDATE SET
                nomgeo = excluded.nomgeo,
                pob_total = excluded.pob_total,
                fecha_sincronizacion = CURRENT_TIMESTAMP",
        )?;
        for m in municipios {
            stmt.execute(params![m.cvegeo, m.cve_ent, m.cve_mun, m.nomgeo, m.pob_total])?;
        }
    }
    tx.commit()?;
    Ok(municipios.len())
}

pub fn guardar_catalogo_scian_db(db_path: &PathBuf, items: &[ItemCatalogoScian]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT OR REPLACE INTO cat_scian (
                periodo, codigo_scian, codigo_padre, descripcion_scian, nivel, indicador_id, fecha_sincronizacion
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, CURRENT_TIMESTAMP)",
        )?;
        for item in items {
            stmt.execute(params![
                item.periodo,
                item.codigo_scian,
                item.codigo_padre,
                item.descripcion_scian,
                item.nivel,
                item.indicador_id
            ])?;
        }
    }
    tx.commit()?;
    Ok(items.len())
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
         ORDER BY nivel ASC, codigo_scian ASC",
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
                codigo_scian, descripcion_scian, periodo, valor, es_confidencial, fecha_descarga
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, CURRENT_TIMESTAMP)
             ON CONFLICT(cvegeo, codigo_scian, periodo) DO UPDATE SET
                nomgeo = excluded.nomgeo,
                indicador_id = excluded.indicador_id,
                descripcion_scian = excluded.descripcion_scian,
                valor = excluded.valor,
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
                if r.es_confidencial { 1 } else { 0 }
            ])?;
            insertados += 1;
        }
    }
    tx.commit()?;
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    Ok(insertados)
}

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
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    Ok(insertados)
}

pub fn obtener_resumen_bd(db_path: &PathBuf) -> Result<ResumenBD> {
    let conn = Connection::open(db_path)?;
    let entidades_guardadas: i64 = conn
        .query_row("SELECT COUNT(*) FROM cat_entidades", [], |r| r.get(0))
        .unwrap_or(0);
    let municipios_guardados: i64 = conn
        .query_row("SELECT COUNT(*) FROM cat_municipios", [], |r| r.get(0))
        .unwrap_or(0);
    let claves_scian_guardadas: i64 = conn
        .query_row("SELECT COUNT(*) FROM cat_scian", [], |r| r.get(0))
        .unwrap_or(0);
    let registros_cpv: i64 = conn
        .query_row("SELECT COUNT(*) FROM cpv_demografia", [], |r| r.get(0))
        .unwrap_or(0);
    let registros_saic: i64 = conn
        .query_row("SELECT COUNT(*) FROM saic_economia", [], |r| r.get(0))
        .unwrap_or(0);
    let confidenciales_saic: i64 = conn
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
    if let Ok(mut s) = conn.prepare(
        "SELECT DISTINCT (cvegeo || '|' || indicador_id || '|' || periodo) FROM cpv_demografia",
    ) {
        if let Ok(rows) = s.query_map([], |r| r.get::<_, String>(0)) {
            for r in rows.flatten() {
                llaves_cpv.push(r);
            }
        }
    }

    let mut llaves_saic = Vec::new();
    if let Ok(mut s) = conn.prepare(
        "SELECT DISTINCT (cvegeo || '|' || codigo_scian || '|' || periodo) FROM saic_economia",
    ) {
        if let Ok(rows) = s.query_map([], |r| r.get::<_, String>(0)) {
            for r in rows.flatten() {
                llaves_saic.push(r);
            }
        }
    }

    let mut periodos_scian_sincronizados = Vec::new();
    if let Ok(mut s) = conn.prepare("SELECT DISTINCT periodo FROM cat_scian ORDER BY periodo ASC") {
        if let Ok(rows) = s.query_map([], |r| r.get::<_, i32>(0)) {
            for r in rows.flatten() {
                periodos_scian_sincronizados.push(r);
            }
        }
    }

    Ok(EstadoDescargas {
        llaves_cpv,
        llaves_saic,
        periodos_scian_sincronizados,
    })
}

pub fn ejecutar_consulta_analitica_db(
    db_path: &PathBuf,
    params: ParametrosConsultaAnalitica,
) -> Result<ResultadoConsultaAnalitica> {
    let conn = Connection::open(db_path)?;
    let n_anios = (params.anio_final - params.anio_inicial).max(1) as f64;

    let pob_ini: f64 = conn
        .query_row(
            "SELECT COALESCE(MAX(valor), 0.0) FROM cpv_demografia WHERE cvegeo = ?1 AND periodo <= ?2",
            params![params.cvegeo_estudio, params.anio_inicial],
            |r| r.get(0),
        )
        .unwrap_or(0.0);

    let pob_fin: f64 = conn
        .query_row(
            "SELECT COALESCE(MAX(valor), 0.0) FROM cpv_demografia WHERE cvegeo = ?1 AND periodo >= ?2",
            params![params.cvegeo_estudio, params.anio_final],
            |r| r.get(0),
        )
        .unwrap_or(0.0);

    let cagr_pob = if pob_ini > 0.0 && pob_fin > 0.0 {
        ((pob_fin / pob_ini).powf(1.0 / n_anios) - 1.0) * 100.0
    } else {
        0.0
    };

    let mut map_reg_ini: HashMap<String, (String, f64, bool)> = HashMap::new();
    let mut map_reg_fin: HashMap<String, (String, f64, bool)> = HashMap::new();

    {
        let mut stmt = conn.prepare(
            "SELECT codigo_scian, descripcion_scian, periodo, valor, es_confidencial
             FROM saic_economia
             WHERE cvegeo = ?1 AND (periodo = ?2 OR periodo = ?3)",
        )?;
        let rows = stmt.query_map(
            params![params.cvegeo_estudio, params.anio_inicial, params.anio_final],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i32>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, i32>(4)? == 1,
                ))
            },
        )?;

        for r in rows.flatten() {
            let (cod, desc, per, val, conf) = r;
            if params.nivel_scian_filtro > 0 && cod.len() != params.nivel_scian_filtro && cod != "Total" {
                continue;
            }
            if per == params.anio_inicial {
                map_reg_ini.insert(cod, (desc, val, conf));
            } else if per == params.anio_final {
                map_reg_fin.insert(cod, (desc, val, conf));
            }
        }
    }

    let mut map_ref_ini: HashMap<String, f64> = HashMap::new();
    let mut map_ref_fin: HashMap<String, f64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT codigo_scian, periodo, SUM(valor)
             FROM saic_economia
             WHERE cvegeo = ?1 AND (periodo = ?2 OR periodo = ?3)
             GROUP BY codigo_scian, periodo",
        )?;
        let rows = stmt.query_map(
            params![params.cvegeo_referencia, params.anio_inicial, params.anio_final],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?, r.get::<_, f64>(2)?)),
        )?;
        for r in rows.flatten() {
            if r.1 == params.anio_inicial {
                map_ref_ini.insert(r.0, r.2);
            } else {
                map_ref_fin.insert(r.0, r.2);
            }
        }
    }

    if map_ref_ini.is_empty() && map_ref_fin.is_empty() {
        let mut stmt = conn.prepare(
            "SELECT codigo_scian, periodo, SUM(valor)
             FROM saic_economia
             WHERE periodo = ?1 OR periodo = ?2
             GROUP BY codigo_scian, periodo",
        )?;
        let rows = stmt.query_map(params![params.anio_inicial, params.anio_final], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i32>(1)?, r.get::<_, f64>(2)?))
        })?;
        for r in rows.flatten() {
            if r.1 == params.anio_inicial {
                map_ref_ini.insert(r.0, r.2);
            } else {
                map_ref_fin.insert(r.0, r.2);
            }
        }
    }

    let mut claves: Vec<String> = map_reg_ini
        .keys()
        .chain(map_reg_fin.keys())
        .cloned()
        .collect();
    claves.sort();
    claves.dedup();

    let total_reg_ini: f64 = map_reg_ini.values().map(|v| v.1).sum::<f64>().max(1.0);
    let total_reg_fin: f64 = map_reg_fin.values().map(|v| v.1).sum::<f64>().max(1.0);
    let total_ref_ini: f64 = map_ref_ini.values().sum::<f64>().max(1.0);
    let total_ref_fin: f64 = map_ref_fin.values().sum::<f64>().max(1.0);

    let tasa_nac_global = (total_ref_fin - total_ref_ini) / total_ref_ini;

    let mut filas = Vec::new();
    let mut suma_krugman = 0.0;
    let mut total_confidenciales = 0;

    for cod in claves {
        let en_ini = map_reg_ini.contains_key(&cod);
        let en_fin = map_reg_fin.contains_key(&cod);

        let (desc_i, v_reg_ini, conf_i) = map_reg_ini
            .get(&cod)
            .cloned()
            .unwrap_or((String::new(), 0.0, false));
        let (desc_f, v_reg_fin, conf_f) = map_reg_fin
            .get(&cod)
            .cloned()
            .unwrap_or((desc_i.clone(), 0.0, false));

        let descripcion = if !desc_f.is_empty() { desc_f } else { desc_i };
        let es_confidencial = conf_i || conf_f;
        if es_confidencial {
            total_confidenciales += 1;
        }

        let v_ref_ini = *map_ref_ini.get(&cod).unwrap_or(&v_reg_ini.max(1.0));
        let v_ref_fin = *map_ref_fin.get(&cod).unwrap_or(&v_reg_fin.max(1.0));

        let part_reg_ini = v_reg_ini / total_reg_ini;
        let part_reg_fin = v_reg_fin / total_reg_fin;
        let part_ref_ini = (v_ref_ini / total_ref_ini).max(0.00001);
        let part_ref_fin = (v_ref_fin / total_ref_fin).max(0.00001);

        let lq_ini = part_reg_ini / part_ref_ini;
        let lq_fin = part_reg_fin / part_ref_fin;

        suma_krugman += (part_reg_fin - part_ref_fin).abs();

        let cagr_reg = if v_reg_ini > 0.0 && v_reg_fin > 0.0 {
            ((v_reg_fin / v_reg_ini).powf(1.0 / n_anios) - 1.0) * 100.0
        } else {
            0.0
        };

        let tasa_sec_ref = if v_ref_ini > 0.0 {
            (v_ref_fin - v_ref_ini) / v_ref_ini
        } else {
            0.0
        };
        let tasa_sec_reg = if v_reg_ini > 0.0 {
            (v_reg_fin - v_reg_ini) / v_reg_ini
        } else {
            0.0
        };

        let efecto_nacional = v_reg_ini * tasa_nac_global;
        let efecto_sectorial = v_reg_ini * (tasa_sec_ref - tasa_nac_global);
        let efecto_competitivo = v_reg_ini * (tasa_sec_reg - tasa_sec_ref);

        let clasificacion = if es_confidencial {
            "Reserva Estadística (Art. 38 LSNIEG)".to_string()
        } else if !en_ini && en_fin {
            format!("Actividad Emergente (Creada en SCIAN {})", params.anio_final)
        } else if en_ini && !en_fin {
            format!("Actividad Extinta (Desapareció tras {})", params.anio_inicial)
        } else if lq_fin >= 1.2 && efecto_competitivo >= 0.0 {
            "Clúster Estratégico / Motor Regional".to_string()
        } else if lq_fin >= 1.0 && efecto_competitivo < 0.0 {
            "Sector Especializado en Reconversión".to_string()
        } else if lq_fin < 1.0 && efecto_competitivo >= 0.0 {
            "Sector Dinámico con Potencial".to_string()
        } else {
            "Sector Base / Rezagado".to_string()
        };

        filas.push(FilaResultadoAnalitico {
            codigo_scian: cod,
            descripcion_scian: descripcion,
            valor_inicial_region: v_reg_ini,
            valor_final_region: v_reg_fin,
            cagr_regional: cagr_reg,
            lq_inicial: lq_ini,
            lq_final: lq_fin,
            efecto_nacional,
            efecto_sectorial,
            efecto_competitivo,
            clasificacion,
            es_confidencial,
        });
    }

    filas.sort_by(|a, b| {
        b.lq_final
            .partial_cmp(&a.lq_final)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    Ok(ResultadoConsultaAnalitica {
        parametros: params,
        poblacion_inicial_region: pob_ini,
        poblacion_final_region: pob_fin,
        cagr_poblacional: cagr_pob,
        indice_especializacion_global: suma_krugman * 0.5,
        total_actividades_evaluadas: filas.len(),
        total_confidenciales,
        filas,
    })
}

// === LIMPIEZA DE BASE DE DATOS (POR ESTADO, POR MUNICIPIO O TOTAL) ===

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

    // En modo WAL, wal_checkpoint(TRUNCATE) libera el espacio y sincroniza el disco sin bloquear la UI
    let _ = conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA wal_checkpoint(TRUNCATE);");
    Ok(total)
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
        "SELECT cvegeo, cve_ent, cve_mun, nomgeo, indicador_id, codigo_scian, descripcion_scian, periodo, valor, es_confidencial
         FROM saic_economia
         WHERE (?1 = '' OR cve_ent = ?1 OR cvegeo = ?1)
           AND (?2 = 0 OR periodo = ?2)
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
            es_confidencial: r.get::<_, i32>(9)? == 1,
        })
    })?;

    let set_geo: std::collections::HashSet<&str> =
        cvegeos_filtro.iter().map(|s| s.as_str()).collect();
    let set_scian: std::collections::HashSet<&str> =
        codigos_scian_filtro.iter().map(|s| s.as_str()).collect();

    let mut lista = Vec::new();
    for r in rows.flatten() {
        if !set_geo.is_empty() && !set_geo.contains(r.cvegeo.as_str()) {
            continue;
        }
        if !set_scian.is_empty() && !set_scian.contains(r.codigo_scian.as_str()) {
            continue;
        }
        if nivel_scian > 0 {
            let len_cod = if r.codigo_scian == "31-33"
                || r.codigo_scian == "48-49"
                || r.codigo_scian.starts_with("CE-")
            {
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

/// Consulta simple de Censos Económicos (SAIC) por separado, con filtro de locación, periodo y nivel SCIAN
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

    let set_geo: std::collections::HashSet<&str> =
        cvegeos_filtro.iter().map(|s| s.as_str()).collect();
    let set_per: std::collections::HashSet<i32> = periodos_filtro.iter().copied().collect();
    let set_ind: std::collections::HashSet<&str> =
        indicadores_filtro.iter().map(|s| s.as_str()).collect();

    let mut lista = Vec::new();
    for r in rows.flatten() {
        if !set_geo.is_empty() && !set_geo.contains(r.cvegeo.as_str()) {
            continue;
        }
        if !set_per.is_empty() && !set_per.contains(&r.periodo) {
            continue;
        }
        if !set_ind.is_empty() && !set_ind.contains(r.indicador_id.as_str()) {
            let coincide_directo = set_ind.contains(r.indicador_id.as_str());
            let coincide_rangos = set_ind.contains("RANGOS_EDAD_4")
                && r.indicador_id.starts_with("RANGOS_EDAD_4:");
            if !coincide_directo && !coincide_rangos {
                continue;
            }
        }
        lista.push(r);
    }
    Ok(lista)
}