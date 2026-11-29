pub mod analisis;
pub mod banco;
pub mod config;
pub mod cpv;
pub mod db;
pub mod export_excel;
pub mod geo;
pub mod saic;


use analisis::{OpcionesAnalisis, ResultadoAnalisisCAGR, SolicitudAnalisisCAGR};
use banco::{
    ProgresoPreparacionBanco, RegistroBancoAnalisis, RespuestaExportacionSCN,
    ResultadoPreparacionBanco, SolicitudGuardarBanco, SolicitudReplicarPeriodo,
};
use cpv::{PasoDepuracion, SolicitudDescargaCPV};
use db::{
    EntidadGeo, EstadoDescargas, ItemCatalogoScian, MunicipioGeo, ParametrosConsultaAnalitica,
    RegistroCPV, RegistroSAIC, ResultadoConsultaAnalitica, ResumenBD,
};
use export_excel::{RespuestaExportacionExcel, SolicitudExportarAnalisisExcel};
use saic::SolicitudDescargaSAIC;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{image::Image, AppHandle, Emitter, Manager, State};

static TASK_ID_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TareaCola {
    pub id: u64,
    pub fuente: String,
    pub titulo: String,
    pub detalle_geo: String,
    pub fase: String,
    pub progreso_descarga: u8,
    pub progreso_insercion: u8,
    pub registros_procesados: usize,
    pub total_registros: usize,
    pub mensaje: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EstadoHUD {
    pub tareas: Vec<TareaCola>,
    pub resumen_bd: ResumenBD,
    pub descargas: EstadoDescargas,
}

pub struct AppState {
    pub db_path: PathBuf,
    pub tareas: Arc<Mutex<Vec<TareaCola>>>,
}

fn emitir_hud(app: &AppHandle, db_path: &PathBuf, tareas: &Arc<Mutex<Vec<TareaCola>>>) {
    let lista = tareas.lock().map(|g| g.clone()).unwrap_or_default();
    let resumen = db::obtener_resumen_bd(db_path).unwrap_or(ResumenBD {
        entidades_guardadas: 0,
        municipios_guardados: 0,
        claves_scian_guardadas: 0,
        registros_cpv: 0,
        registros_saic: 0,
        confidenciales_saic: 0,
    });
    let descargas = db::obtener_estado_descargas_db(db_path).unwrap_or(EstadoDescargas {
        llaves_cpv: vec![],
        llaves_saic: vec![],
        periodos_scian_sincronizados: vec![],
    });
    let _ = app.emit(
        "hud:queue_update",
        EstadoHUD {
            tareas: lista,
            resumen_bd: resumen,
            descargas,
        },
    );
}

fn mod_tarea<F>(tareas: &Arc<Mutex<Vec<TareaCola>>>, id: u64, f: F)
where
    F: FnOnce(&mut TareaCola),
{
    if let Ok(mut g) = tareas.lock() {
        if let Some(t) = g.iter_mut().find(|x| x.id == id) {
            f(t);
        }
    }
}

#[tauri::command]
fn obtener_entidades_locales(state: State<'_, AppState>) -> Result<Vec<EntidadGeo>, String> {
    db::leer_entidades_db(&state.db_path).map_err(|e| e.to_string())
}

#[tauri::command]
fn obtener_municipios_locales(
    cve_ent: String,
    state: State<'_, AppState>,
) -> Result<Vec<MunicipioGeo>, String> {
    db::leer_municipios_por_entidad_db(&state.db_path, &cve_ent).map_err(|e| e.to_string())
}

#[tauri::command]
fn obtener_catalogo_scian_local(
    periodo: i32,
    state: State<'_, AppState>,
) -> Result<Vec<ItemCatalogoScian>, String> {
    db::leer_catalogo_scian_por_periodo_db(&state.db_path, periodo).map_err(|e| e.to_string())
}

#[tauri::command]
async fn sincronizar_catalogo_scian_periodo(
    periodo: i32,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<ItemCatalogoScian>, String> {
    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let tarea = TareaCola {
        id,
        fuente: "SAIC".into(),
        titulo: format!("Catálogo SCIAN 31-33 (Periodo Censal {})", periodo),
        detalle_geo: "Datos Abiertos INEGI → SQLite cat_scian".into(),
        fase: "DESCARGANDO".into(),
        progreso_descarga: 35,
        progreso_insercion: 0,
        registros_procesados: 0,
        total_registros: 0,
        mensaje: format!(
            "Cargando clasificador oficial 31-33 del periodo {}...",
            periodo
        ),
    };

    state.tareas.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    emitir_hud(&app, &state.db_path, &state.tareas);

    let db_path_clone = state.db_path.clone();
    match saic::descargar_catalogo_scian_api_por_periodo(&db_path_clone, periodo).await {
        Ok(items) => {
            let total = items.len();
            mod_tarea(&state.tareas, id, |t| {
                t.fase = "INSERTANDO_SQLITE".into();
                t.progreso_descarga = 100;
                t.total_registros = total;
                t.mensaje = format!(
                    "Guardando {} claves SCIAN 31-33 del periodo {} en cat_scian...",
                    total, periodo
                );
            });
            emitir_hud(&app, &state.db_path, &state.tareas);

            let insertados = db::guardar_catalogo_scian_db(&state.db_path, &items)
                .map_err(|e| format!("Error guardando cat_scian en SQLite: {}", e))?;

            mod_tarea(&state.tareas, id, |t| {
                t.fase = "COMPLETADO".into();
                t.registros_procesados = insertados;
                t.progreso_insercion = 100;
                t.mensaje = format!(
                    "Periodo {}: {} claves SCIAN 31-33 guardadas en SQLite.",
                    periodo, insertados
                );
            });
            emitir_hud(&app, &state.db_path, &state.tareas);
            let _ = app.emit("data:updated", ());
            Ok(items)
        }
        Err(err) => {
            mod_tarea(&state.tareas, id, |t| {
                t.fase = "ERROR".into();
                t.mensaje = err.clone();
            });
            emitir_hud(&app, &state.db_path, &state.tareas);
            Err(err)
        }
    }
}

#[tauri::command]
async fn sincronizar_catalogo_geo_inegi(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let tarea = TareaCola {
        id,
        fuente: "GEO".into(),
        titulo: "Catálogo Único de Claves Geoestadísticas (AGEE / AGEM)".into(),
        detalle_geo: "32 Entidades y Todos sus Municipios".into(),
        fase: "DESCARGANDO".into(),
        progreso_descarga: 0,
        progreso_insercion: 0,
        registros_procesados: 0,
        total_registros: 0,
        mensaje: "Conectando a GAIA INEGI...".into(),
    };

    state.tareas.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        match geo::descargar_entidades_wscatgeo().await {
            Ok(entidades) => {
                if let Err(e) = db::guardar_entidades_db(&db_path, &entidades) {
                    mod_tarea(&tareas_arc, id, |t| {
                        t.fase = "ERROR".into();
                        t.mensaje = format!("Error SQLite: {}", e);
                    });
                    emitir_hud(&app, &db_path, &tareas_arc);
                    return;
                }

                let total_ent = entidades.len().max(1);
                let mut todos_los_municipios = Vec::new();

                for (idx, ent) in entidades.iter().enumerate() {
                    let pct = (((idx + 1) as f64 / total_ent as f64) * 100.0) as u8;
                    mod_tarea(&tareas_arc, id, |t| {
                        t.progreso_descarga = pct;
                        t.mensaje = format!("Descargando municipios de {}...", ent.nomgeo);
                    });
                    emitir_hud(&app, &db_path, &tareas_arc);

                    if let Ok(mut muns) =
                        geo::descargar_municipios_por_estado_wscatgeo(&ent.cve_ent).await
                    {
                        todos_los_municipios.append(&mut muns);
                    }
                }

                let total_muns = todos_los_municipios.len();
                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "INSERTANDO_SQLITE".into();
                    t.total_registros = total_muns;
                });

                let mut insertados = 0;
                for chunk in todos_los_municipios.chunks(500) {
                    if let Ok(n) = db::guardar_municipios_db(&db_path, chunk) {
                        insertados += n;
                        let pct_ins = if total_muns > 0 {
                            ((insertados as f64 / total_muns as f64) * 100.0) as u8
                        } else {
                            100
                        };
                        mod_tarea(&tareas_arc, id, |t| {
                            t.registros_procesados = insertados;
                            t.progreso_insercion = pct_ins;
                        });
                        emitir_hud(&app, &db_path, &tareas_arc);
                    }
                }

                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "COMPLETADO".into();
                    t.progreso_insercion = 100;
                    t.mensaje = format!("{} municipios guardados.", insertados);
                });
                emitir_hud(&app, &db_path, &tareas_arc);
                let _ = app.emit("geo:catalog_ready", ());
                let _ = app.emit("data:updated", ());
            }
            Err(err) => {
                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "ERROR".into();
                    t.mensaje = err;
                });
                emitir_hud(&app, &db_path, &tareas_arc);
            }
        }
    });

    Ok(id)
}

#[tauri::command]
async fn encolar_descarga_cpv(
    solicitud: SolicitudDescargaCPV,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    if solicitud.periodos.is_empty() {
        return Err("Selecciona al menos un año censal CPV.".into());
    }

    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let total_periodos = solicitud.periodos.len().max(1);

    let tarea = TareaCola {
        id,
        fuente: "CPV".into(),
        titulo: format!(
            "CPV Completo — {} ({} año(s))",
            solicitud.nom_ent,
            solicitud.periodos.len()
        ),
        detalle_geo: format!("Entidad {} • Archivo oficial INEGI", solicitud.cve_ent),
        fase: "DESCARGANDO".into(),
        progreso_descarga: 2,
        progreso_insercion: 0,
        registros_procesados: 0,
        total_registros: 0,
        mensaje: "Iniciando pipeline de descarga y depuración CPV...".into(),
    };

    state.tareas.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    let _ = app.emit("pipeline:debug_reset", "CPV");
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        let mut recolectados: Vec<RegistroCPV> = Vec::new();
        let mut periodos_ok: BTreeSet<i32> = BTreeSet::new();
        let mut errores_periodos: Vec<String> = Vec::new();

        let mut periodos_unicos = solicitud.periodos.clone();
        periodos_unicos.sort();
        periodos_unicos.dedup();

        for (idx, per) in periodos_unicos.iter().enumerate() {
            let periodo_actual = *per;
            let pct_ini = ((idx as f64 / total_periodos as f64) * 100.0) as u8;
            mod_tarea(&tareas_arc, id, |t| {
                t.progreso_descarga = pct_ini.max(5);
                t.mensaje = format!(
                    "Procesando CPV {} de {} ({}/{})...",
                    periodo_actual,
                    solicitud.nom_ent,
                    idx + 1,
                    total_periodos
                );
            });
            emitir_hud(&app, &db_path, &tareas_arc);

            let app_step = app.clone();
            let emitir_paso = move |paso_num: u8, nombre: &str, estado: &str, detalle: String| {
                let _ = app_step.emit(
                    "pipeline:debug_step",
                    PasoDepuracion {
                        fuente: "CPV".to_string(),
                        periodo: periodo_actual,
                        paso_num,
                        nombre: nombre.to_string(),
                        estado: estado.to_string(),
                        detalle,
                    },
                );
            };

            match cpv::descargar_cpv_estado_por_periodo(
                &db_path,
                &solicitud.cve_ent,
                &solicitud.nom_ent,
                periodo_actual,
                solicitud.forzar_redescarga,
                &emitir_paso,
            )
            .await
            {
                Ok(mut filas) => {
                    periodos_ok.insert(periodo_actual);
                    recolectados.append(&mut filas);
                }
                Err(err) => {
                    errores_periodos.push(format!("CPV {}: {}", periodo_actual, err));
                }
            }

            let pct = (((idx + 1) as f64 / total_periodos as f64) * 100.0) as u8;
            mod_tarea(&tareas_arc, id, |t| {
                t.progreso_descarga = pct;
                t.mensaje = format!(
                    "Procesados {}/{} archivos CPV • {} registros listos",
                    idx + 1,
                    total_periodos,
                    recolectados.len()
                );
            });
            emitir_hud(&app, &db_path, &tareas_arc);
        }

        if recolectados.is_empty() {
            let periodo_ref = *periodos_unicos.last().unwrap_or(&0);
            let _ = app.emit(
                "pipeline:debug_step",
                PasoDepuracion {
                    fuente: "CPV".to_string(),
                    periodo: periodo_ref,
                    paso_num: 6,
                    nombre: "Inserción en SQLite".to_string(),
                    estado: "ERROR".to_string(),
                    detalle: "Cancelada: 0 registros válidos recolectados.".to_string(),
                },
            );
            mod_tarea(&tareas_arc, id, |t| {
                t.fase = "ERROR".into();
                t.progreso_descarga = 100;
                t.progreso_insercion = 0;
                t.registros_procesados = 0;
                t.mensaje = errores_periodos.join(" | ");
            });
            emitir_hud(&app, &db_path, &tareas_arc);
            return;
        }

        let total_filas = recolectados.len();
        let total_rangos = recolectados
            .iter()
            .filter(|r| r.indicador_id.starts_with("RANGOS_EDAD:"))
            .count();
        let total_base = total_filas.saturating_sub(total_rangos);
        let num_geos = recolectados
            .iter()
            .map(|r| r.cvegeo.as_str())
            .collect::<HashSet<_>>()
            .len();

        let periodo_ref = *periodos_ok.iter().next_back().unwrap_or(&0);
        let _ = app.emit(
            "pipeline:debug_step",
            PasoDepuracion {
                fuente: "CPV".to_string(),
                periodo: periodo_ref,
                paso_num: 6,
                nombre: "Inserción en SQLite".to_string(),
                estado: "EN_CURSO".to_string(),
                detalle: format!(
                    "Ejecutando transacción atómica para {} registros...",
                    total_filas
                ),
            },
        );

        mod_tarea(&tareas_arc, id, |t| {
            t.fase = "INSERTANDO_SQLITE".into();
            t.progreso_descarga = 100;
            t.total_registros = total_filas;
            t.mensaje = format!("Insertando {} registros CPV en SQLite...", total_filas);
        });
        emitir_hud(&app, &db_path, &tareas_arc);

        match db::insertar_lote_cpv(&db_path, &recolectados) {
            Ok(insertados) => {
                let lista_ok: Vec<String> = periodos_ok.iter().map(|p| p.to_string()).collect();
                let sufijo = if errores_periodos.is_empty() {
                    String::new()
                } else {
                    format!(" | Avisos: {}", errores_periodos.join(" ; "))
                };

                let _ = app.emit(
                    "pipeline:debug_step",
                    PasoDepuracion {
                        fuente: "CPV".to_string(),
                        periodo: periodo_ref,
                        paso_num: 6,
                        nombre: "Inserción en SQLite".to_string(),
                        estado: "OK".to_string(),
                        detalle: format!(
                            "Confirmados {} registros en cpv_demografia ({} locaciones, {} totales, {} rangos).",
                            insertados, num_geos, total_base, total_rangos
                        ),
                    },
                );

                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "COMPLETADO".into();
                    t.registros_procesados = insertados;
                    t.progreso_insercion = 100;
                    t.mensaje = format!(
                        "{} registros CPV [{}] en {} locaciones ({} totales, {} rangos).{}",
                        insertados,
                        lista_ok.join(", "),
                        num_geos,
                        total_base,
                        total_rangos,
                        sufijo
                    );
                });
                emitir_hud(&app, &db_path, &tareas_arc);
                let _ = app.emit("data:updated", ());
            }
            Err(e) => {
                let _ = app.emit(
                    "pipeline:debug_step",
                    PasoDepuracion {
                        fuente: "CPV".to_string(),
                        periodo: periodo_ref,
                        paso_num: 6,
                        nombre: "Inserción en SQLite".to_string(),
                        estado: "ERROR".to_string(),
                        detalle: format!("Rollback aplicado: {}", e),
                    },
                );
                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "ERROR".into();
                    t.progreso_insercion = 0;
                    t.registros_procesados = 0;
                    t.mensaje = format!("Rollback SQLite aplicado por error: {}", e);
                });
                emitir_hud(&app, &db_path, &tareas_arc);
            }
        }
    });

    Ok(id)
}

#[tauri::command]
async fn encolar_descarga_saic(
    solicitud: SolicitudDescargaSAIC,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    if solicitud.periodos.is_empty() {
        return Err("Selecciona al menos un periodo censal SAIC.".into());
    }

    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let total_periodos = solicitud.periodos.len().max(1);

    let tarea = TareaCola {
        id,
        fuente: "SAIC".into(),
        titulo: format!(
            "SAIC 31-33 Completo — {} ({} año(s))",
            solicitud.nom_ent,
            solicitud.periodos.len()
        ),
        detalle_geo: format!("Entidad {} • Datos Abiertos CE 2024", solicitud.cve_ent),
        fase: "DESCARGANDO".into(),
        progreso_descarga: 2,
        progreso_insercion: 0,
        registros_procesados: 0,
        total_registros: 0,
        mensaje: "Descargando paquetes ZIP oficiales de Datos Abiertos...".into(),
    };

    state.tareas.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        let mut recolectados: Vec<RegistroSAIC> = Vec::new();
        let mut periodos_ok: BTreeSet<i32> = BTreeSet::new();
        let mut errores_periodos: Vec<String> = Vec::new();

        let mut periodos_unicos = solicitud.periodos.clone();
        periodos_unicos.sort();
        periodos_unicos.dedup();

        for (idx, per) in periodos_unicos.iter().enumerate() {
            let pct_ini = ((idx as f64 / total_periodos as f64) * 100.0) as u8;
            mod_tarea(&tareas_arc, id, |t| {
                t.progreso_descarga = pct_ini.max(5);
                t.mensaje = format!(
                    "Descargando y descomprimiendo CE {} de {} ({}/{})...",
                    per,
                    solicitud.nom_ent,
                    idx + 1,
                    total_periodos
                );
            });
            emitir_hud(&app, &db_path, &tareas_arc);

            match saic::descargar_saic_estado_por_periodo(
                &db_path,
                &solicitud.cve_ent,
                &solicitud.nom_ent,
                *per,
            )
            .await
            {
                Ok(mut filas) => {
                    periodos_ok.insert(*per);
                    recolectados.append(&mut filas);
                }
                Err(err) => {
                    errores_periodos.push(err);
                }
            }

            let pct = (((idx + 1) as f64 / total_periodos as f64) * 100.0) as u8;
            mod_tarea(&tareas_arc, id, |t| {
                t.progreso_descarga = pct;
                t.mensaje = format!(
                    "Procesados {}/{} paquetes SAIC • {} registros listos",
                    idx + 1,
                    total_periodos,
                    recolectados.len()
                );
            });
            emitir_hud(&app, &db_path, &tareas_arc);
        }

        if recolectados.is_empty() {
            mod_tarea(&tareas_arc, id, |t| {
                t.fase = "ERROR".into();
                t.progreso_descarga = 100;
                t.progreso_insercion = 0;
                t.registros_procesados = 0;
                t.mensaje = errores_periodos.join(" | ");
            });
            emitir_hud(&app, &db_path, &tareas_arc);
            return;
        }

        let total_filas = recolectados.len();
        let excepciones_confidencialidad =
            recolectados.iter().filter(|f| f.es_confidencial).count();
        let num_geos = recolectados
            .iter()
            .map(|r| r.cvegeo.as_str())
            .collect::<HashSet<_>>()
            .len();
        let num_claves = recolectados
            .iter()
            .map(|r| r.codigo_scian.as_str())
            .collect::<HashSet<_>>()
            .len();

        mod_tarea(&tareas_arc, id, |t| {
            t.fase = "INSERTANDO_SQLITE".into();
            t.progreso_descarga = 100;
            t.total_registros = total_filas;
            t.mensaje = format!("Insertando {} registros SAIC en SQLite...", total_filas);
        });
        emitir_hud(&app, &db_path, &tareas_arc);

        match db::insertar_lote_saic(&db_path, &recolectados) {
            Ok(insertados) => {
                let lista_ok: Vec<String> = periodos_ok.iter().map(|p| p.to_string()).collect();
                let sufijo = if errores_periodos.is_empty() {
                    String::new()
                } else {
                    format!(" | Avisos: {}", errores_periodos.join(" ; "))
                };

                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "COMPLETADO".into();
                    t.registros_procesados = insertados;
                    t.progreso_insercion = 100;
                    t.mensaje = format!(
                        "{} registros SAIC [CE {}] en {} locaciones y {} claves 31-33 ({} Art. 38).{}",
                        insertados,
                        lista_ok.join(", "),
                        num_geos,
                        num_claves,
                        excepciones_confidencialidad,
                        sufijo
                    );
                });
                emitir_hud(&app, &db_path, &tareas_arc);
                let _ = app.emit("data:updated", ());
            }
            Err(e) => {
                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "ERROR".into();
                    t.progreso_insercion = 0;
                    t.registros_procesados = 0;
                    t.mensaje = format!("Rollback SQLite aplicado por error: {}", e);
                });
                emitir_hud(&app, &db_path, &tareas_arc);
            }
        }
    });

    Ok(id)
}

// === BANCO DE ANÁLISIS (.scn) ===

#[tauri::command]
fn decodificar_base64_puro(entrada: &str) -> Result<Vec<u8>, String> {
    let limpio = entrada
        .split_once(',')
        .map(|(_, b)| b)
        .unwrap_or(entrada);

    let mut salida = Vec::with_capacity((limpio.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for byte in limpio.bytes() {
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return Err("Cadena Base64 inválida al guardar la imagen.".into()),
        };

        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            salida.push(((buf >> bits) & 0xFF) as u8);
        }
    }

    Ok(salida)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RespuestaGuardarImagen {
    pub ruta_archivo: String,
    pub nombre_archivo: String,
    pub tamano_kb: usize,
}

#[tauri::command]
fn replicar_banco_analisis_periodo(
    solicitud: SolicitudReplicarPeriodo,
    state: State<'_, AppState>,
) -> Result<RegistroBancoAnalisis, String> {
    banco::replicar_estudio_periodo_db(&state.db_path, solicitud)
}

#[tauri::command]
fn vincular_estudios_banco(
    id_estudio: i64,
    id_destino: Option<i64>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    banco::vincular_estudio_serie_db(&state.db_path, id_estudio, id_destino)
}

#[tauri::command]
fn guardar_imagen_grafico(
    nombre_base: String,
    data_base64: String,
    app: AppHandle,
) -> Result<RespuestaGuardarImagen, String> {
    let bytes = decodificar_base64_puro(&data_base64)?;
    if bytes.len() < 64 || !bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Err("Los datos recibidos no corresponden a una imagen PNG válida.".into());
    }

    let base_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().desktop_dir())
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| format!("No se pudo ubicar la carpeta de descargas: {}", e))?;

    let carpeta = base_dir.join("SENA-Censal").join("graficos");
    std::fs::create_dir_all(&carpeta)
        .map_err(|e| format!("No se pudo crear la carpeta de gráficos: {}", e))?;

    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let slug = banco::sanitizar_nombre_archivo(&nombre_base);
    let nombre_archivo = format!("{}_{}.png", slug, ts);
    let ruta = carpeta.join(&nombre_archivo);

    std::fs::write(&ruta, &bytes)
        .map_err(|e| format!("No se pudo guardar la imagen PNG: {}", e))?;

    Ok(RespuestaGuardarImagen {
        ruta_archivo: ruta.to_string_lossy().to_string(),
        nombre_archivo,
        tamano_kb: bytes.len() / 1024,
    })
}

#[tauri::command]
fn listar_banco_analisis(state: State<'_, AppState>) -> Result<Vec<RegistroBancoAnalisis>, String> {
    banco::listar_banco_analisis_db(&state.db_path)
}

#[tauri::command]
fn guardar_en_banco_analisis(
    solicitud: SolicitudGuardarBanco,
    state: State<'_, AppState>,
) -> Result<RegistroBancoAnalisis, String> {
    banco::guardar_en_banco_db(&state.db_path, solicitud)
}

#[tauri::command]
fn eliminar_banco_analisis(id: i64, state: State<'_, AppState>) -> Result<usize, String> {
    banco::eliminar_estudio_banco_db(&state.db_path, id)
}

#[tauri::command]
fn exportar_analisis_scn(
    id: i64,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RespuestaExportacionSCN, String> {
    let base_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().desktop_dir())
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| format!("No se pudo ubicar la carpeta de descargas: {}", e))?;

    let carpeta_estudios = base_dir.join("SENA-Censal").join("estudios");
    banco::exportar_estudio_scn(&state.db_path, &carpeta_estudios, id)
}

#[tauri::command]
fn importar_analisis_scn(
    contenido: String,
    state: State<'_, AppState>,
) -> Result<RegistroBancoAnalisis, String> {
    banco::importar_estudio_scn_db(&state.db_path, &contenido)
}

#[tauri::command]
async fn preparar_datos_banco_analisis(
    id: i64,
    forzar_redescarga: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<ResultadoPreparacionBanco, String> {
    let db_path = state.db_path.clone();
    let tareas_arc = Arc::clone(&state.tareas);
    let estudio_meta = banco::obtener_estudio_banco_db(&db_path, id)?;

    let task_id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let tarea = TareaCola {
        id: task_id,
        fuente: "BANCO".into(),
        titulo: format!("Preparar estudio: {}", estudio_meta.nombre),
        detalle_geo: format!(
            "{} entidad(es) • CE {}",
            estudio_meta.entidades_requeridas.len(),
            estudio_meta.configuracion.periodo_economico
        ),
        fase: "DESCARGANDO".into(),
        progreso_descarga: 2,
        progreso_insercion: 0,
        registros_procesados: 0,
        total_registros: 0,
        mensaje: "Verificando insumos locales requeridos...".into(),
    };
    tareas_arc.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    emitir_hud(&app, &db_path, &tareas_arc);

    let app_prog = app.clone();
    let tareas_prog = Arc::clone(&tareas_arc);
    let db_prog = db_path.clone();

    let on_progress = move |p: ProgresoPreparacionBanco| {
        let pct = ((p.paso_actual as f64 / p.total_pasos.max(1) as f64) * 100.0) as u8;
        mod_tarea(&tareas_prog, task_id, |t| {
            t.progreso_descarga = pct;
            t.mensaje = p.mensaje.clone();
        });
        let _ = app_prog.emit("banco:prep_progress", p);
        emitir_hud(&app_prog, &db_prog, &tareas_prog);
    };

    match banco::preparar_datos_estudio(&db_path, id, forzar_redescarga, &on_progress).await {
        Ok(res) => {
            mod_tarea(&tareas_arc, task_id, |t| {
                t.fase = "COMPLETADO".into();
                t.progreso_descarga = 100;
                t.progreso_insercion = 100;
                t.mensaje = format!(
                    "Listo: {} descarga(s) realizadas, {} ya en SQLite.",
                    res.descargas_realizadas, res.omitidas_en_bd
                );
            });
            emitir_hud(&app, &db_path, &tareas_arc);
            if res.descargas_realizadas > 0 {
                let _ = app.emit("geo:catalog_ready", ());
                let _ = app.emit("data:updated", ());
            }
            Ok(res)
        }
        Err(err) => {
            mod_tarea(&tareas_arc, task_id, |t| {
                t.fase = "ERROR".into();
                t.mensaje = err.clone();
            });
            emitir_hud(&app, &db_path, &tareas_arc);
            Err(err)
        }
    }
}

#[tauri::command]
fn obtener_opciones_analisis(state: State<'_, AppState>) -> Result<OpcionesAnalisis, String> {
    analisis::obtener_opciones_analisis_db(&state.db_path)
}

#[tauri::command]
fn ejecutar_analisis_cagr(
    solicitud: SolicitudAnalisisCAGR,
    state: State<'_, AppState>,
) -> Result<ResultadoAnalisisCAGR, String> {
    analisis::ejecutar_analisis_cagr_db(&state.db_path, solicitud)
}

#[tauri::command]
fn exportar_analisis_excel(
    solicitud: SolicitudExportarAnalisisExcel,
    app: AppHandle,
) -> Result<RespuestaExportacionExcel, String> {
    let base_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().desktop_dir())
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| format!("No se pudo ubicar la carpeta de descargas: {}", e))?;

    let carpeta_salida = base_dir.join("SENA-Censal");
    export_excel::generar_excel_analisis(&carpeta_salida, &solicitud)
}

#[tauri::command]
fn abrir_ruta_sistema(ruta: String, solo_carpeta: bool) -> Result<(), String> {
    let path = PathBuf::from(&ruta);
    if !path.exists() {
        return Err(format!("El archivo no existe: {}", ruta));
    }

    #[cfg(target_os = "windows")]
    {
        if solo_carpeta {
            Command::new("explorer")
                .args(["/select,", &ruta])
                .spawn()
                .map_err(|e| format!("No se pudo abrir el explorador: {}", e))?;
        } else {
            Command::new("cmd")
                .args(["/C", "start", "", &ruta])
                .spawn()
                .map_err(|e| format!("No se pudo abrir el archivo: {}", e))?;
        }
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("open");
        if solo_carpeta {
            cmd.arg("-R");
        }
        cmd.arg(&ruta)
            .spawn()
            .map_err(|e| format!("No se pudo abrir la ruta: {}", e))?;
        return Ok(());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let objetivo = if solo_carpeta {
            path.parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or(ruta)
        } else {
            ruta
        };
        Command::new("xdg-open")
            .arg(&objetivo)
            .spawn()
            .map_err(|e| format!("No se pudo abrir la ruta: {}", e))?;
        return Ok(());
    }
}

#[tauri::command]
fn ejecutar_consulta_analitica(
    parametros: ParametrosConsultaAnalitica,
    state: State<'_, AppState>,
) -> Result<ResultadoConsultaAnalitica, String> {
    db::ejecutar_consulta_analitica_db(&state.db_path, parametros).map_err(|e| e.to_string())
}

#[tauri::command]
fn consultar_cpv_dinamico(
    cve_ent: String,
    cvegeos_filtro: Vec<String>,
    periodos_filtro: Vec<i32>,
    indicadores_filtro: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<RegistroCPV>, String> {
    db::consultar_cpv_dinamico_db(
        &state.db_path,
        &cve_ent,
        &cvegeos_filtro,
        &periodos_filtro,
        &indicadores_filtro,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn consultar_saic_dinamico(
    cve_ent: String,
    cvegeos_filtro: Vec<String>,
    periodo: i32,
    codigos_scian_filtro: Vec<String>,
    nivel_scian: usize,
    state: State<'_, AppState>,
) -> Result<Vec<RegistroSAIC>, String> {
    db::consultar_saic_dinamico_db(
        &state.db_path,
        &cve_ent,
        &cvegeos_filtro,
        periodo,
        &codigos_scian_filtro,
        nivel_scian,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn obtener_estado_hud(state: State<'_, AppState>) -> Result<EstadoHUD, String> {
    let tareas = state.tareas.lock().map_err(|e| e.to_string())?.clone();
    let resumen_bd = db::obtener_resumen_bd(&state.db_path).map_err(|e| e.to_string())?;
    let descargas = db::obtener_estado_descargas_db(&state.db_path).map_err(|e| e.to_string())?;
    Ok(EstadoHUD {
        tareas,
        resumen_bd,
        descargas,
    })
}

#[tauri::command]
fn limpiar_colas_completadas(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Ok(mut g) = state.tareas.lock() {
        g.retain(|t| t.fase != "COMPLETADO" && t.fase != "ERROR");
    }
    emitir_hud(&app, &state.db_path, &state.tareas);
    Ok(())
}

#[tauri::command]
fn obtener_token_config(state: State<'_, AppState>) -> Result<String, String> {
    Ok(db::leer_config_db(&state.db_path, "inegi_token").unwrap_or_default())
}

#[tauri::command]
fn guardar_token_config(token: String, state: State<'_, AppState>) -> Result<(), String> {
    db::guardar_config_db(&state.db_path, "inegi_token", token.trim()).map_err(|e| e.to_string())
}

#[tauri::command]
async fn probar_token_inegi_cmd(token: String) -> Result<String, String> {
    let token_limpio = token.trim();
    if token_limpio.is_empty() {
        return Err("El token está vacío.".into());
    }

    let url = format!(
        "https://www.inegi.org.mx/app/api/indicadores/desarrolladores/jsonxml/INDICATOR/5300000018/es/0/true/BISE/2.0/{}?type=json",
        token_limpio
    );

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Error de red al conectar con BISE-INEGI: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("El servidor devolvió HTTP {}", resp.status()));
    }

    let txt = resp.text().await.map_err(|e| e.to_string())?;
    let val: serde_json::Value =
        serde_json::from_str(&txt).map_err(|_| format!("Respuesta inválida: {}", txt))?;

    if let Some(obs) = val
        .get("Series")
        .and_then(|s| s.as_array())
        .and_then(|a| a.first())
        .and_then(|f| f.get("OBSERVATIONS"))
        .and_then(|o| o.as_array())
        .and_then(|a| a.first())
    {
        let per = obs
            .get("TIME_PERIOD")
            .and_then(|p| {
                p.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| p.as_i64().map(|n| n.to_string()))
            })
            .unwrap_or_default();
        let v = obs
            .get("OBS_VALUE")
            .and_then(|v| {
                v.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| v.as_f64().map(|n| n.to_string()))
            })
            .unwrap_or_default();
        return Ok(format!(
            "Conexión exitosa con BISE 2.0 • Indicador 5300000018 (Periodo {}: Valor {})",
            per, v
        ));
    }

    Err(format!(
        "El token no devolvió la serie esperada. Respuesta: {}",
        txt
    ))
}

#[tauri::command]
fn limpiar_bd_por_estado(
    cve_ent: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let borrados =
        db::limpiar_datos_por_estado_db(&state.db_path, &cve_ent).map_err(|e| e.to_string())?;
    emitir_hud(&app, &state.db_path, &state.tareas);
    let _ = app.emit("data:updated", ());
    Ok(borrados)
}

#[tauri::command]
fn limpiar_bd_por_municipio(
    cvegeo: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let borrados =
        db::limpiar_datos_por_municipio_db(&state.db_path, &cvegeo).map_err(|e| e.to_string())?;
    emitir_hud(&app, &state.db_path, &state.tareas);
    let _ = app.emit("data:updated", ());
    Ok(borrados)
}

#[tauri::command]
fn limpiar_bd_total(
    incluir_catalogos: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<usize, String> {
    let borrados = db::limpiar_base_datos_total_db(&state.db_path, incluir_catalogos)
        .map_err(|e| e.to_string())?;

    if let Ok(mut g) = state.tareas.lock() {
        g.clear();
    }

    emitir_hud(&app, &state.db_path, &state.tareas);
    if incluir_catalogos {
        let _ = app.emit("geo:catalog_ready", ());
    }
    let _ = app.emit("data:updated", ());
    Ok(borrados)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                let icon = Image::from_bytes(include_bytes!("../icons/icon.png"))
                    .expect("Error cargando el icono de la ventana");
                window
                    .set_icon(icon)
                    .expect("Error asignando el icono de la ventana");
            }

            let app_dir = app
                .path()
                .app_data_dir()
                .expect("Error obteniendo app_data_dir");
            let db_path = app_dir.join("sena_censal_real.db");
            db::init_db(&db_path).expect("Error inicializando SQLite");

            app.manage(AppState {
                db_path,
                tareas: Arc::new(Mutex::new(Vec::new())),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            obtener_entidades_locales,
            obtener_municipios_locales,
            obtener_catalogo_scian_local,
            sincronizar_catalogo_scian_periodo,
            sincronizar_catalogo_geo_inegi,
            encolar_descarga_cpv,
            encolar_descarga_saic,
            listar_banco_analisis,
            guardar_en_banco_analisis,
            eliminar_banco_analisis,
            replicar_banco_analisis_periodo,
            vincular_estudios_banco,
            guardar_imagen_grafico,
            exportar_analisis_scn,
            importar_analisis_scn,
            preparar_datos_banco_analisis,
            obtener_opciones_analisis,
            ejecutar_analisis_cagr,
            exportar_analisis_excel,
            abrir_ruta_sistema,
            ejecutar_consulta_analitica,
            consultar_cpv_dinamico,
            consultar_saic_dinamico,
            obtener_estado_hud,
            limpiar_colas_completadas,
            obtener_token_config,
            guardar_token_config,
            probar_token_inegi_cmd,
            limpiar_bd_por_estado,
            limpiar_bd_por_municipio,
            limpiar_bd_total
        ])
        .run(tauri::generate_context!())
        .expect("Error ejecutando SENA-Censal");
}