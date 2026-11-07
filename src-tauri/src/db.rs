use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistroCPV {
    pub cve_ent: String,
    pub cve_mun: String,
    pub nombre_geo: String,
    pub periodo: i32,
    pub codigo_edad: String,
    pub rango_edad: String,
    pub poblacion: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistroSAIC {
    pub cve_ent: String,
    pub cve_mun: String,
    pub nombre_geo: String,
    pub periodo: i32,
    pub codigo_scian: String,
    pub descripcion_scian: String,
    pub nivel_scian: u8,
    pub unidades_economicas: f64,
    pub personal_ocupado: f64,
    pub produccion_bruta: f64,
    pub valor_agregado: f64,
    pub es_confidencial: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogoGeoItem {
    pub cve_ent: String,
    pub cve_mun: String,
    pub nombre: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResumenBD {
    pub total_cpv: i64,
    pub total_saic: i64,
    pub confidenciales_saic: i64,
    pub municipios_indexados: i64,
    pub catalogo_geo_total: i64,
}

pub fn init_db(db_path: &PathBuf) -> Result<()> {
    if let Some(parent) = db_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent).expect("Error creando carpeta de base de datos");
        }
    }
    let conn = Connection::open(db_path)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA foreign_keys = ON;

        CREATE TABLE IF NOT EXISTS catalogo_geo (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nombre TEXT NOT NULL,
            UNIQUE(cve_ent, cve_mun)
        );

        CREATE TABLE IF NOT EXISTS cpv_demografia (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nombre_geo TEXT NOT NULL,
            periodo INTEGER NOT NULL,
            codigo_edad TEXT NOT NULL,
            rango_edad TEXT NOT NULL,
            poblacion INTEGER NOT NULL,
            fecha_carga DATETIME DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(cve_ent, cve_mun, periodo, codigo_edad)
        );

        CREATE TABLE IF NOT EXISTS saic_economia (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nombre_geo TEXT NOT NULL,
            periodo INTEGER NOT NULL,
            codigo_scian TEXT NOT NULL,
            descripcion_scian TEXT NOT NULL,
            nivel_scian INTEGER NOT NULL,
            unidades_economicas REAL NOT NULL,
            personal_ocupado REAL NOT NULL,
            produccion_bruta REAL NOT NULL,
            valor_agregado REAL NOT NULL,
            es_confidencial INTEGER DEFAULT 0,
            fecha_carga DATETIME DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(cve_ent, cve_mun, periodo, codigo_scian)
        );

        CREATE INDEX IF NOT EXISTS idx_geo_estado ON catalogo_geo(cve_ent);
        CREATE INDEX IF NOT EXISTS idx_cpv_consulta ON cpv_demografia(cve_ent, cve_mun, periodo, codigo_edad);
        CREATE INDEX IF NOT EXISTS idx_saic_consulta ON saic_economia(cve_ent, cve_mun, periodo, codigo_scian);
        ",
    )?;
    Ok(())
}

pub fn leer_municipios_estado(db_path: &PathBuf, cve_ent: &str) -> Result<Vec<CatalogoGeoItem>> {
    let conn = Connection::open(db_path)?;
    let mut stmt = conn.prepare("SELECT cve_ent, cve_mun, nombre FROM catalogo_geo WHERE cve_ent = ?1 ORDER BY cve_mun")?;
    let mut rows = stmt.query(params![cve_ent])?;
    let mut lista = Vec::new();
    while let Some(row) = rows.next()? {
        lista.push(CatalogoGeoItem {
            cve_ent: row.get(0)?,
            cve_mun: row.get(1)?,
            nombre: row.get(2)?,
        });
    }
    Ok(lista)
}

pub fn insertar_catalogo_geo(db_path: &PathBuf, items: &[CatalogoGeoItem]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO catalogo_geo (cve_ent, cve_mun, nombre) VALUES (?1, ?2, ?3)
             ON CONFLICT(cve_ent, cve_mun) DO UPDATE SET nombre = excluded.nombre",
        )?;
        for item in items {
            stmt.execute(params![item.cve_ent, item.cve_mun, item.nombre])?;
        }
    }
    tx.commit()?;
    Ok(items.len())
}

pub fn insertar_lote_cpv(db_path: &PathBuf, lote: &[RegistroCPV]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO cpv_demografia (cve_ent, cve_mun, nombre_geo, periodo, codigo_edad, rango_edad, poblacion)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(cve_ent, cve_mun, periodo, codigo_edad)
             DO UPDATE SET poblacion = excluded.poblacion, fecha_carga = CURRENT_TIMESTAMP",
        )?;
        for r in lote {
            stmt.execute(params![r.cve_ent, r.cve_mun, r.nombre_geo, r.periodo, r.codigo_edad, r.rango_edad, r.poblacion])?;
        }
    }
    tx.commit()?;
    Ok(lote.len())
}

pub fn insertar_lote_saic(db_path: &PathBuf, lote: &[RegistroSAIC]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO saic_economia (
                cve_ent, cve_mun, nombre_geo, periodo, codigo_scian, descripcion_scian,
                nivel_scian, unidades_economicas, personal_ocupado, produccion_bruta, valor_agregado, es_confidencial
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(cve_ent, cve_mun, periodo, codigo_scian)
             DO UPDATE SET
                unidades_economicas = excluded.unidades_economicas,
                personal_ocupado = excluded.personal_ocupado,
                produccion_bruta = excluded.produccion_bruta,
                valor_agregado = excluded.valor_agregado,
                es_confidencial = excluded.es_confidencial,
                fecha_carga = CURRENT_TIMESTAMP",
        )?;
        for r in lote {
            stmt.execute(params![
                r.cve_ent, r.cve_mun, r.nombre_geo, r.periodo, r.codigo_scian, r.descripcion_scian,
                r.nivel_scian, r.unidades_economicas, r.personal_ocupado, r.produccion_bruta, r.valor_agregado,
                if r.es_confidencial { 1 } else { 0 }
            ])?;
        }
    }
    tx.commit()?;
    Ok(lote.len())
}

pub fn obtener_resumen_bd(db_path: &PathBuf) -> Result<ResumenBD> {
    let conn = Connection::open(db_path)?;
    let total_cpv: i64 = conn.query_row("SELECT COUNT(*) FROM cpv_demografia", [], |r| r.get(0)).unwrap_or(0);
    let total_saic: i64 = conn.query_row("SELECT COUNT(*) FROM saic_economia", [], |r| r.get(0)).unwrap_or(0);
    let catalogo_geo_total: i64 = conn.query_row("SELECT COUNT(*) FROM catalogo_geo", [], |r| r.get(0)).unwrap_or(0);
    let confidenciales_saic: i64 = conn.query_row(
        "SELECT COUNT(*) FROM saic_economia WHERE es_confidencial = 1", [], |r| r.get(0)
    ).unwrap_or(0);
    let municipios_indexados: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT (cve_ent || cve_mun)) FROM (
            SELECT cve_ent, cve_mun FROM cpv_demografia UNION SELECT cve_ent, cve_mun FROM saic_economia
        )", [], |r| r.get(0)
    ).unwrap_or(0);

    Ok(ResumenBD {
        total_cpv,
        total_saic,
        confidenciales_saic,
        municipios_indexados,
        catalogo_geo_total,
    })
}