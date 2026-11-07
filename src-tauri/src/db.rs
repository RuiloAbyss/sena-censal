use rusqlite::{params, Connection, Result};
use serde::{Deserialize, Serialize};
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
    pub cvegeo: String, // "00", "18", "18017"
    pub cve_ent: String,
    pub cve_mun: String,
    pub nomgeo: String,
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
    pub registros_cpv: i64,
    pub registros_saic: i64,
    pub confidenciales_saic: i64,
}

pub fn init_db(db_path: &PathBuf) -> Result<()> {
    if let Some(parent) = db_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent).expect("No se pudo crear el directorio de SQLite");
        }
    }

    let conn = Connection::open(db_path)?;

    // Verificación automática de esquema: si existen tablas de prototipos anteriores incompatibles, las limpia
    let esquema_valido: bool = conn
        .prepare("SELECT cvegeo, indicador_id FROM cpv_demografia LIMIT 1")
        .is_ok()
        && conn
            .prepare("SELECT cve_ent, nomgeo FROM cat_entidades LIMIT 1")
            .is_ok();

    if !esquema_valido {
        conn.execute_batch(
            "
            DROP TABLE IF EXISTS cpv_demografia;
            DROP TABLE IF EXISTS saic_economia;
            DROP TABLE IF EXISTS catalogo_geo;
            DROP TABLE IF EXISTS cat_entidades;
            DROP TABLE IF EXISTS cat_municipios;
            ",
        )?;
    }

    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA foreign_keys = ON;

        -- 1. Tabla propia para las Entidades Federativas descargadas de INEGI (wscatgeo/v2/mgee)
        CREATE TABLE IF NOT EXISTS cat_entidades (
            cve_ent TEXT PRIMARY KEY,
            nomgeo TEXT NOT NULL,
            nom_abrev TEXT NOT NULL,
            pob_total INTEGER DEFAULT 0,
            fecha_sincronizacion DATETIME DEFAULT CURRENT_TIMESTAMP
        );

        -- 2. Tabla propia para los Municipios descargados de INEGI (wscatgeo/v2/mgem)
        CREATE TABLE IF NOT EXISTS cat_municipios (
            cvegeo TEXT PRIMARY KEY,
            cve_ent TEXT NOT NULL,
            cve_mun TEXT NOT NULL,
            nomgeo TEXT NOT NULL,
            pob_total INTEGER DEFAULT 0,
            fecha_sincronizacion DATETIME DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY(cve_ent) REFERENCES cat_entidades(cve_ent)
        );

        -- 3. Tabla de observaciones reales CPV extraídas de INEGI BISE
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

        -- 4. Tabla de observaciones reales SAIC / Censos Económicos extraídas de INEGI BIE-BISE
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
            UNIQUE(cvegeo, indicador_id, codigo_scian, periodo)
        );

        CREATE INDEX IF NOT EXISTS idx_mun_ent ON cat_municipios(cve_ent);
        CREATE INDEX IF NOT EXISTS idx_cpv_busqueda ON cpv_demografia(cvegeo, periodo, indicador_id);
        CREATE INDEX IF NOT EXISTS idx_saic_busqueda ON saic_economia(cvegeo, periodo, codigo_scian);
        ",
    )?;

    Ok(())
}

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

pub fn insertar_lote_cpv(db_path: &PathBuf, lote: &[RegistroCPV]) -> Result<usize> {
    let mut conn = Connection::open(db_path)?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO cpv_demografia (cvegeo, cve_ent, cve_mun, nomgeo, indicador_id, indicador_nombre, periodo, valor)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(cvegeo, indicador_id, periodo)
             DO UPDATE SET
                valor = excluded.valor,
                indicador_nombre = excluded.indicador_nombre,
                fecha_descarga = CURRENT_TIMESTAMP",
        )?;
        for r in lote {
            stmt.execute(params![
                r.cvegeo,
                r.cve_ent,
                r.cve_mun,
                r.nomgeo,
                r.indicador_id,
                r.indicador_nombre,
                r.periodo,
                r.valor
            ])?;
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
                cvegeo, cve_ent, cve_mun, nomgeo, indicador_id,
                codigo_scian, descripcion_scian, periodo, valor, es_confidencial
             )
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(cvegeo, indicador_id, codigo_scian, periodo)
             DO UPDATE SET
                valor = excluded.valor,
                es_confidencial = excluded.es_confidencial,
                fecha_descarga = CURRENT_TIMESTAMP",
        )?;
        for r in lote {
            stmt.execute(params![
                r.cvegeo,
                r.cve_ent,
                r.cve_mun,
                r.nomgeo,
                r.indicador_id,
                r.codigo_scian,
                r.descripcion_scian,
                r.periodo,
                r.valor,
                if r.es_confidencial { 1 } else { 0 }
            ])?;
        }
    }
    tx.commit()?;
    Ok(lote.len())
}

pub fn obtener_resumen_bd(db_path: &PathBuf) -> Result<ResumenBD> {
    let conn = Connection::open(db_path)?;
    let entidades_guardadas: i64 = conn
        .query_row("SELECT COUNT(*) FROM cat_entidades", [], |r| r.get(0))
        .unwrap_or(0);
    let municipios_guardados: i64 = conn
        .query_row("SELECT COUNT(*) FROM cat_municipios", [], |r| r.get(0))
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
        registros_cpv,
        registros_saic,
        confidenciales_saic,
    })
}