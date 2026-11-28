use crate::{cpv, db, geo, saic};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfiguracionAnalisisSCN {
    pub cvegeos: Vec<String>,
    pub codigos_scian: Vec<String>,
    pub periodo_economico: i32,
    pub indicador_cpv: String,
    pub usar_anio_fiscal: bool,
    pub modo_padre_scian: String,
    pub modo_pte: String,
    pub solo_clusters_positivos: bool,
    pub descartar_incompletos: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistroBancoAnalisis {
    pub id: i64,
    pub nombre: String,
    pub autor: String,
    pub descripcion: String,
    pub serie_id: String,
    pub creado_en: String,
    pub actualizado_en: String,
    pub configuracion: ConfiguracionAnalisisSCN,
    pub entidades_requeridas: Vec<String>,
    pub periodos_cpv_requeridos: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudGuardarBanco {
    pub id: Option<i64>,
    pub nombre: String,
    pub autor: String,
    pub descripcion: String,
    #[serde(default)]
    pub serie_id: String,
    pub configuracion: ConfiguracionAnalisisSCN,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudReplicarPeriodo {
    pub id_origen: i64,
    pub nuevo_periodo_economico: i32,
    pub nuevo_nombre: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadatosSCN {
    pub nombre: String,
    pub autor: String,
    pub descripcion: String,
    #[serde(default)]
    pub serie_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequisitosDatosSCN {
    pub entidades_saic: Vec<String>,
    pub periodo_saic: i32,
    pub entidades_cpv: Vec<String>,
    pub periodos_cpv: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivoSCN {
    pub formato: String,
    pub version: String,
    pub exportado_en: String,
    pub metadatos: MetadatosSCN,
    pub configuracion: ConfiguracionAnalisisSCN,
    pub requisitos_datos: RequisitosDatosSCN,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RespuestaExportacionSCN {
    pub ruta_archivo: String,
    pub nombre_archivo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgresoPreparacionBanco {
    pub estudio_id: i64,
    pub paso_actual: usize,
    pub total_pasos: usize,
    /// "VERIFICANDO" | "DESCARGANDO" | "OK" | "AVISO" | "ERROR"
    pub estado: String,
    pub mensaje: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoPreparacionBanco {
    pub estudio: RegistroBancoAnalisis,
    pub descargas_realizadas: usize,
    pub omitidas_en_bd: usize,
    pub advertencias: Vec<String>,
}

fn deducir_codigo_padre(codigo: &str, modo_padre: &str) -> String {
    let c = codigo.trim();
    if modo_padre == "SECTOR_31_33" || c == "31-33" || c.len() <= 3 {
        "31-33".to_string()
    } else {
        c[0..c.len() - 1].to_string()
    }
}

pub fn calcular_requisitos_datos(cfg: &ConfiguracionAnalisisSCN) -> RequisitosDatosSCN {
    let mut ent_saic: BTreeSet<String> = BTreeSet::new();
    let mut ent_cpv: BTreeSet<String> = BTreeSet::new();

    for geo in &cfg.cvegeos {
        let g = geo.trim();
        if g.is_empty() {
            continue;
        }
        let ent = if g == "00" {
            "00".to_string()
        } else if g.len() >= 2 {
            g[0..2].to_string()
        } else {
            g.to_string()
        };
        ent_saic.insert(ent.clone());
        ent_cpv.insert(ent);
    }

    if cfg.modo_pte == "NACIONAL" {
        ent_cpv.insert("00".to_string());
    }

    let anio_dem = if cfg.usar_anio_fiscal {
        cfg.periodo_economico - 1
    } else {
        cfg.periodo_economico
    };

    let mut anios_cpv = [1990_i32, 2000, 2010, 2020];
    anios_cpv.sort_by(|a, b| {
        let da = (*a - anio_dem).abs();
        let db = (*b - anio_dem).abs();
        da.cmp(&db).then_with(|| a.cmp(b))
    });
    let mut periodos_cpv = vec![anios_cpv[0], anios_cpv[1]];
    periodos_cpv.sort();

    RequisitosDatosSCN {
        entidades_saic: ent_saic.into_iter().collect(),
        periodo_saic: cfg.periodo_economico,
        entidades_cpv: ent_cpv.into_iter().collect(),
        periodos_cpv,
    }
}

fn construir_registro(
    id: i64,
    nombre: String,
    autor: String,
    descripcion: String,
    serie_id: String,
    creado_en: String,
    actualizado_en: String,
    configuracion: ConfiguracionAnalisisSCN,
) -> RegistroBancoAnalisis {
    let req = calcular_requisitos_datos(&configuracion);
    let mut ents: BTreeSet<String> = BTreeSet::new();
    for e in req.entidades_saic.iter().chain(req.entidades_cpv.iter()) {
        ents.insert(e.clone());
    }
    RegistroBancoAnalisis {
        id,
        nombre,
        autor,
        descripcion,
        serie_id,
        creado_en,
        actualizado_en,
        configuracion,
        entidades_requeridas: ents.into_iter().collect(),
        periodos_cpv_requeridos: req.periodos_cpv,
    }
}

pub fn listar_banco_analisis_db(db_path: &PathBuf) -> Result<Vec<RegistroBancoAnalisis>, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let mut stmt = conn
        .prepare(
            "SELECT id, nombre, autor, descripcion, config_json, COALESCE(serie_id, ''), creado_en, actualizado_en
             FROM banco_analisis
             ORDER BY actualizado_en DESC, id DESC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })
        .map_err(|e| e.to_string())?;

    let mut lista = Vec::new();
    for row in rows.flatten() {
        let (id, nombre, autor, descripcion, config_json, serie_id, creado_en, actualizado_en) =
            row;
        if let Ok(cfg) = serde_json::from_str::<ConfiguracionAnalisisSCN>(&config_json) {
            lista.push(construir_registro(
                id,
                nombre,
                autor,
                descripcion,
                serie_id,
                creado_en,
                actualizado_en,
                cfg,
            ));
        }
    }
    Ok(lista)
}

pub fn obtener_estudio_banco_db(
    db_path: &PathBuf,
    id: i64,
) -> Result<RegistroBancoAnalisis, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let row = conn
        .query_row(
            "SELECT id, nombre, autor, descripcion, config_json, COALESCE(serie_id, ''), creado_en, actualizado_en
             FROM banco_analisis
             WHERE id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            },
        )
        .map_err(|_| format!("No se encontró el estudio #{} en el Banco de Análisis.", id))?;

    let (id, nombre, autor, descripcion, config_json, serie_id, creado_en, actualizado_en) = row;
    let cfg: ConfiguracionAnalisisSCN = serde_json::from_str(&config_json)
        .map_err(|e| format!("Configuración corrupta en el estudio #{}: {}", id, e))?;

    Ok(construir_registro(
        id,
        nombre,
        autor,
        descripcion,
        serie_id,
        creado_en,
        actualizado_en,
        cfg,
    ))
}

pub fn guardar_en_banco_db(
    db_path: &PathBuf,
    sol: SolicitudGuardarBanco,
) -> Result<RegistroBancoAnalisis, String> {
    let nombre = sol.nombre.trim().to_string();
    if nombre.is_empty() {
        return Err("Escribe un nombre para identificar el estudio en el Banco de Análisis.".into());
    }
    if sol.configuracion.cvegeos.is_empty() {
        return Err("El estudio debe incluir al menos un estado o municipio.".into());
    }
    if sol.configuracion.codigos_scian.is_empty() {
        return Err("El estudio debe incluir al menos una industria SCIAN.".into());
    }

    let autor = sol.autor.trim().to_string();
    let descripcion = sol.descripcion.trim().to_string();
    let serie_id = sol.serie_id.trim().to_string();
    let config_json = serde_json::to_string(&sol.configuracion).map_err(|e| e.to_string())?;

    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(10))
        .map_err(|e| e.to_string())?;

    let id_final = if let Some(existing_id) = sol.id {
        let affected = conn
            .execute(
                "UPDATE banco_analisis
                 SET nombre = ?1, autor = ?2, descripcion = ?3, config_json = ?4, serie_id = ?5,
                     actualizado_en = datetime('now', 'localtime')
                 WHERE id = ?6",
                params![nombre, autor, descripcion, config_json, serie_id, existing_id],
            )
            .map_err(|e| e.to_string())?;
        if affected > 0 {
            existing_id
        } else {
            conn.execute(
                "INSERT INTO banco_analisis (nombre, autor, descripcion, config_json, serie_id)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![nombre, autor, descripcion, config_json, serie_id],
            )
            .map_err(|e| e.to_string())?;
            conn.last_insert_rowid()
        }
    } else {
        conn.execute(
            "INSERT INTO banco_analisis (nombre, autor, descripcion, config_json, serie_id)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![nombre, autor, descripcion, config_json, serie_id],
        )
        .map_err(|e| e.to_string())?;
        conn.last_insert_rowid()
    };

    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    obtener_estudio_banco_db(db_path, id_final)
}

/// Replica un estudio del Banco hacia otro periodo económico y los vincula bajo el mismo `serie_id`.
pub fn replicar_estudio_periodo_db(
    db_path: &PathBuf,
    sol: SolicitudReplicarPeriodo,
) -> Result<RegistroBancoAnalisis, String> {
    if !matches!(
        sol.nuevo_periodo_economico,
        2004 | 2009 | 2014 | 2019 | 2024
    ) {
        return Err("Selecciona un periodo económico válido (2004, 2009, 2014, 2019 o 2024).".into());
    }

    let origen = obtener_estudio_banco_db(db_path, sol.id_origen)?;
    let serie_id = if origen.serie_id.trim().is_empty() {
        let nuevo_sid = format!("SERIE-{}", origen.id);
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE banco_analisis SET serie_id = ?1 WHERE id = ?2",
            params![nuevo_sid, origen.id],
        )
        .map_err(|e| e.to_string())?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
        nuevo_sid
    } else {
        origen.serie_id.clone()
    };

    let mut nueva_cfg = origen.configuracion.clone();
    nueva_cfg.periodo_economico = sol.nuevo_periodo_economico;

    let nombre_base = origen
        .nombre
        .split("— CE ")
        .next()
        .unwrap_or(&origen.nombre)
        .trim();

    let nombre_final = sol
        .nuevo_nombre
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{} — CE {}", nombre_base, sol.nuevo_periodo_economico));

    let desc_final = if origen.descripcion.trim().is_empty() {
        format!(
            "Réplica longitudinal vinculada a '{}' para el Censo Económico {}.",
            origen.nombre, sol.nuevo_periodo_economico
        )
    } else {
        origen.descripcion.clone()
    };

    guardar_en_banco_db(
        db_path,
        SolicitudGuardarBanco {
            id: None,
            nombre: nombre_final,
            autor: origen.autor,
            descripcion: desc_final,
            serie_id,
            configuracion: nueva_cfg,
        },
    )
}

/// Vincula `id_estudio` a la misma serie temporal que `id_destino` (o lo desvincula si `id_destino` es `None`).
pub fn vincular_estudio_serie_db(
    db_path: &PathBuf,
    id_estudio: i64,
    id_destino: Option<i64>,
) -> Result<String, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    conn.busy_timeout(std::time::Duration::from_secs(10))
        .map_err(|e| e.to_string())?;

    if let Some(dest_id) = id_destino {
        if dest_id == id_estudio {
            return Err("Selecciona otro estudio distinto para vincular.".into());
        }
        let dest = obtener_estudio_banco_db(db_path, dest_id)?;
        let sid = if dest.serie_id.trim().is_empty() {
            let nuevo = format!("SERIE-{}", dest.id);
            conn.execute(
                "UPDATE banco_analisis SET serie_id = ?1 WHERE id = ?2",
                params![nuevo, dest.id],
            )
            .map_err(|e| e.to_string())?;
            nuevo
        } else {
            dest.serie_id
        };

        conn.execute(
            "UPDATE banco_analisis SET serie_id = ?1, actualizado_en = datetime('now', 'localtime') WHERE id = ?2",
            params![sid, id_estudio],
        )
        .map_err(|e| e.to_string())?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
        Ok(sid)
    } else {
        conn.execute(
            "UPDATE banco_analisis SET serie_id = '', actualizado_en = datetime('now', 'localtime') WHERE id = ?1",
            params![id_estudio],
        )
        .map_err(|e| e.to_string())?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
        Ok(String::new())
    }
}

pub fn eliminar_estudio_banco_db(db_path: &PathBuf, id: i64) -> Result<usize, String> {
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    let n = conn
        .execute("DELETE FROM banco_analisis WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
    Ok(n)
}

pub fn sanitizar_nombre_archivo(texto: &str) -> String {
    let mut out = String::new();
    for ch in texto.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if matches!(ch, ' ' | '-' | '_') {
            if !out.ends_with('_') {
                out.push('_');
            }
        } else {
            match ch {
                'á' | 'Á' => out.push('a'),
                'é' | 'É' => out.push('e'),
                'í' | 'Í' => out.push('i'),
                'ó' | 'Ó' => out.push('o'),
                'ú' | 'Ú' | 'ü' | 'Ü' => out.push('u'),
                'ñ' | 'Ñ' => out.push('n'),
                _ => {}
            }
        }
    }
    let limpio = out.trim_matches('_').to_string();
    if limpio.is_empty() {
        "estudio_sena".to_string()
    } else {
        limpio.chars().take(48).collect()
    }
}

pub fn exportar_estudio_scn(
    db_path: &PathBuf,
    carpeta_destino: &PathBuf,
    id: i64,
) -> Result<RespuestaExportacionSCN, String> {
    let estudio = obtener_estudio_banco_db(db_path, id)?;
    fs::create_dir_all(carpeta_destino)
        .map_err(|e| format!("No se pudo crear carpeta de exportación: {}", e))?;

    let req = calcular_requisitos_datos(&estudio.configuracion);
    let archivo = ArchivoSCN {
        formato: "SENA-CENSAL-SCN".to_string(),
        version: "1.1".to_string(),
        exportado_en: estudio.actualizado_en.clone(),
        metadatos: MetadatosSCN {
            nombre: estudio.nombre.clone(),
            autor: estudio.autor.clone(),
            descripcion: estudio.descripcion.clone(),
            serie_id: estudio.serie_id.clone(),
        },
        configuracion: estudio.configuracion.clone(),
        requisitos_datos: req,
    };

    let json = serde_json::to_string_pretty(&archivo)
        .map_err(|e| format!("Error serializando archivo .scn: {}", e))?;

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let slug = sanitizar_nombre_archivo(&estudio.nombre);
    let nombre_archivo = format!(
        "{}_CE{}_{}.scn",
        slug, estudio.configuracion.periodo_economico, ts
    );
    let ruta_archivo = carpeta_destino.join(&nombre_archivo);

    fs::write(&ruta_archivo, json)
        .map_err(|e| format!("Error guardando archivo .scn: {}", e))?;

    Ok(RespuestaExportacionSCN {
        ruta_archivo: ruta_archivo.to_string_lossy().to_string(),
        nombre_archivo,
    })
}

pub fn importar_estudio_scn_db(
    db_path: &PathBuf,
    contenido_scn: &str,
) -> Result<RegistroBancoAnalisis, String> {
    let limpio = contenido_scn.trim_start_matches('\u{FEFF}').trim();
    let parsed: ArchivoSCN = serde_json::from_str(limpio).map_err(|e| {
        format!(
            "El archivo .scn no tiene un formato SENA-Censal válido: {}",
            e
        )
    })?;

    if parsed.formato != "SENA-CENSAL-SCN" {
        return Err(format!(
            "Formato no reconocido ('{}'). Se esperaba 'SENA-CENSAL-SCN'.",
            parsed.formato
        ));
    }

    guardar_en_banco_db(
        db_path,
        SolicitudGuardarBanco {
            id: None,
            nombre: parsed.metadatos.nombre,
            autor: parsed.metadatos.autor,
            descripcion: parsed.metadatos.descripcion,
            serie_id: parsed.metadatos.serie_id,
            configuracion: parsed.configuracion,
        },
    )
}

fn entidad_tiene_municipios_en_catalogo(db_path: &PathBuf, cve_ent: &str) -> bool {
    if cve_ent == "00" {
        return true;
    }
    let Ok(conn) = Connection::open(db_path) else {
        return false;
    };
    let n: usize = conn
        .query_row(
            "SELECT COUNT(*) FROM cat_municipios WHERE cve_ent = ?1",
            params![cve_ent],
            |r| r.get(0),
        )
        .unwrap_or(0);
    n > 0
}

fn catalogo_entidades_poblado(db_path: &PathBuf) -> bool {
    let Ok(conn) = Connection::open(db_path) else {
        return false;
    };
    let n: usize = conn
        .query_row("SELECT COUNT(*) FROM cat_entidades", [], |r| r.get(0))
        .unwrap_or(0);
    n >= 32
}

fn nombre_entidad_en_bd(db_path: &PathBuf, cve_ent: &str) -> String {
    if cve_ent == "00" {
        return "Total Nacional (México)".to_string();
    }
    if let Ok(conn) = Connection::open(db_path) {
        if let Ok(nom) = conn.query_row(
            "SELECT nomgeo FROM cat_entidades WHERE cve_ent = ?1",
            params![cve_ent],
            |r| r.get::<_, String>(0),
        ) {
            if !nom.trim().is_empty() {
                return nom.trim().to_string();
            }
        }
    }
    format!("Entidad {}", cve_ent)
}

fn saic_listo_en_bd(
    db_path: &PathBuf,
    cve_ent: &str,
    periodo: i32,
    codigos_necesarios: &HashSet<String>,
) -> bool {
    let Ok(conn) = Connection::open(db_path) else {
        return false;
    };

    let distintas: usize = conn
        .query_row(
            "SELECT COUNT(DISTINCT codigo_scian) FROM saic_economia
             WHERE (cve_ent = ?1 OR cvegeo = ?1) AND periodo = ?2",
            params![cve_ent, periodo],
            |r| r.get(0),
        )
        .unwrap_or(0);

    if distintas >= 30 {
        return true;
    }
    if distintas == 0 {
        return false;
    }

    for cod in codigos_necesarios {
        let existe: usize = conn
            .query_row(
                "SELECT COUNT(*) FROM saic_economia
                 WHERE (cve_ent = ?1 OR cvegeo = ?1) AND periodo = ?2 AND codigo_scian = ?3",
                params![cve_ent, periodo, cod],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if existe == 0 {
            return false;
        }
    }
    true
}

fn cpv_listo_en_bd(
    db_path: &PathBuf,
    cve_ent: &str,
    periodo: i32,
    indicador_cpv: &str,
    requiere_municipios: bool,
) -> bool {
    let Ok(conn) = Connection::open(db_path) else {
        return false;
    };

    let filtro_ind = if indicador_cpv == "EDAD_LABORAL" {
        "indicador_id LIKE 'RANGOS_EDAD%'"
    } else {
        "indicador_id = ?3"
    };

    let sql = if requiere_municipios && cve_ent != "00" {
        format!(
            "SELECT COUNT(*) FROM cpv_demografia
             WHERE cve_ent = ?1 AND periodo = ?2 AND LENGTH(cvegeo) = 5 AND {}",
            filtro_ind
        )
    } else {
        format!(
            "SELECT COUNT(*) FROM cpv_demografia
             WHERE (cve_ent = ?1 OR cvegeo = ?1) AND periodo = ?2 AND {}",
            filtro_ind
        )
    };

    let count: usize = if indicador_cpv == "EDAD_LABORAL" {
        conn.query_row(&sql, params![cve_ent, periodo], |r| r.get(0))
            .unwrap_or(0)
    } else {
        conn.query_row(&sql, params![cve_ent, periodo, indicador_cpv], |r| r.get(0))
            .unwrap_or(0)
    };

    count > 0
}

pub async fn preparar_datos_estudio<F>(
    db_path: &PathBuf,
    estudio_id: i64,
    forzar_redescarga: bool,
    on_progress: &F,
) -> Result<ResultadoPreparacionBanco, String>
where
    F: Fn(ProgresoPreparacionBanco) + Send + Sync,
{
    let estudio = obtener_estudio_banco_db(db_path, estudio_id)?;
    let cfg = &estudio.configuracion;
    let req = calcular_requisitos_datos(cfg);

    let mut codigos_necesarios: HashSet<String> = HashSet::new();
    for cod in &cfg.codigos_scian {
        codigos_necesarios.insert(cod.trim().to_string());
        codigos_necesarios.insert(deducir_codigo_padre(cod, &cfg.modo_padre_scian));
    }

    let ents_no_nac: Vec<String> = req
        .entidades_saic
        .iter()
        .chain(req.entidades_cpv.iter())
        .filter(|e| e.as_str() != "00")
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let total_pasos = (1
        + ents_no_nac.len()
        + req.entidades_saic.len()
        + req.entidades_cpv.len() * req.periodos_cpv.len())
    .max(1);

    let mut paso_actual = 0usize;
    let mut descargas_realizadas = 0usize;
    let mut omitidas_en_bd = 0usize;
    let mut advertencias: Vec<String> = Vec::new();

    paso_actual += 1;
    if !catalogo_entidades_poblado(db_path) {
        on_progress(ProgresoPreparacionBanco {
            estudio_id,
            paso_actual,
            total_pasos,
            estado: "DESCARGANDO".into(),
            mensaje: "Sincronizando catálogo de entidades federativas (GAIA INEGI)...".into(),
        });
        match geo::descargar_entidades_wscatgeo().await {
            Ok(ents) => {
                let _ = db::guardar_entidades_db(db_path, &ents);
                descargas_realizadas += 1;
            }
            Err(e) => advertencias.push(format!("Catálogo entidades: {}", e)),
        }
    } else {
        omitidas_en_bd += 1;
    }

    for ent in &ents_no_nac {
        paso_actual += 1;
        if !entidad_tiene_municipios_en_catalogo(db_path, ent) {
            on_progress(ProgresoPreparacionBanco {
                estudio_id,
                paso_actual,
                total_pasos,
                estado: "DESCARGANDO".into(),
                mensaje: format!("Descargando catálogo de municipios de la entidad {}...", ent),
            });
            match geo::descargar_municipios_por_estado_wscatgeo(ent).await {
                Ok(muns) => {
                    let _ = db::guardar_municipios_db(db_path, &muns);
                    descargas_realizadas += 1;
                }
                Err(e) => advertencias.push(format!("Municipios ent {}: {}", ent, e)),
            }
        } else {
            omitidas_en_bd += 1;
        }
    }

    for ent in &req.entidades_saic {
        paso_actual += 1;
        let nom_ent = nombre_entidad_en_bd(db_path, ent);
        if !forzar_redescarga
            && saic_listo_en_bd(db_path, ent, req.periodo_saic, &codigos_necesarios)
        {
            omitidas_en_bd += 1;
            on_progress(ProgresoPreparacionBanco {
                estudio_id,
                paso_actual,
                total_pasos,
                estado: "OK".into(),
                mensaje: format!(
                    "SAIC CE {} de {} ya disponible en SQLite.",
                    req.periodo_saic, nom_ent
                ),
            });
            continue;
        }

        on_progress(ProgresoPreparacionBanco {
            estudio_id,
            paso_actual,
            total_pasos,
            estado: "DESCARGANDO".into(),
            mensaje: format!(
                "Descargando SAIC CE {} para {} ({})...",
                req.periodo_saic, nom_ent, ent
            ),
        });

        match saic::descargar_saic_estado_por_periodo(db_path, ent, &nom_ent, req.periodo_saic).await
        {
            Ok(filas) => {
                if let Err(e) = db::insertar_lote_saic(db_path, &filas) {
                    advertencias.push(format!(
                        "Error SQLite SAIC {} CE {}: {}",
                        ent, req.periodo_saic, e
                    ));
                } else {
                    descargas_realizadas += 1;
                }
            }
            Err(e) => {
                advertencias.push(format!("SAIC {} CE {}: {}", nom_ent, req.periodo_saic, e));
            }
        }
    }

    let noop_step = |_n: u8, _nom: &str, _est: &str, _det: String| {};

    for ent in &req.entidades_cpv {
        let nom_ent = nombre_entidad_en_bd(db_path, ent);
        let requiere_muns = cfg
            .cvegeos
            .iter()
            .any(|g| g.len() == 5 && g.starts_with(ent.as_str()));

        for &per in &req.periodos_cpv {
            paso_actual += 1;
            if !forzar_redescarga
                && cpv_listo_en_bd(db_path, ent, per, &cfg.indicador_cpv, requiere_muns)
            {
                omitidas_en_bd += 1;
                on_progress(ProgresoPreparacionBanco {
                    estudio_id,
                    paso_actual,
                    total_pasos,
                    estado: "OK".into(),
                    mensaje: format!("CPV {} de {} ya disponible en SQLite.", per, nom_ent),
                });
                continue;
            }

            on_progress(ProgresoPreparacionBanco {
                estudio_id,
                paso_actual,
                total_pasos,
                estado: "DESCARGANDO".into(),
                mensaje: format!("Descargando CPV {} para {} ({})...", per, nom_ent, ent),
            });

            match cpv::descargar_cpv_estado_por_periodo(
                db_path,
                ent,
                &nom_ent,
                per,
                forzar_redescarga,
                &noop_step,
            )
            .await
            {
                Ok(filas) => {
                    if let Err(e) = db::insertar_lote_cpv(db_path, &filas) {
                        advertencias.push(format!("Error SQLite CPV {} {}: {}", ent, per, e));
                    } else {
                        descargas_realizadas += 1;
                    }
                }
                Err(e) => {
                    advertencias.push(format!("CPV {} {}: {}", nom_ent, per, e));
                }
            }
        }
    }

    on_progress(ProgresoPreparacionBanco {
        estudio_id,
        paso_actual: total_pasos,
        total_pasos,
        estado: if advertencias.is_empty() {
            "OK".into()
        } else {
            "AVISO".into()
        },
        mensaje: format!(
            "Preparación finalizada: {} descarga(s) realizadas, {} ya en SQLite.",
            descargas_realizadas, omitidas_en_bd
        ),
    });

    Ok(ResultadoPreparacionBanco {
        estudio,
        descargas_realizadas,
        omitidas_en_bd,
        advertencias,
    })
}