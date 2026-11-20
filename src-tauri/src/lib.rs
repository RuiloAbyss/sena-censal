pub mod analisis;
pub mod config;
pub mod cpv;
pub mod db;
pub mod export_excel;
pub mod geo;
pub mod saic;

use analisis::{OpcionesAnalisis, ResultadoAnalisisCAGR, SolicitudAnalisisCAGR};
use cpv::SolicitudDescargaCPV;
use db::{
    EntidadGeo, EstadoDescargas, ItemCatalogoScian, MunicipioGeo, ParametrosConsultaAnalitica,
    RegistroCPV, RegistroSAIC, ResultadoConsultaAnalitica, ResumenBD,
};
use export_excel::{RespuestaExportacionExcel, SolicitudExportarAnalisisExcel};
use saic::SolicitudDescargaSAIC;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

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
            "Descargando clasificador oficial 31-33 del periodo {}...",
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
    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let total_destinos = solicitud.destinos.len().max(1);

    let tarea = TareaCola {
        id,
        fuente: "CPV".into(),
        titulo: format!(
            "Descarga Masiva CPV ({} ind. × {} años)",
            solicitud.indicadores.len(),
            solicitud.periodos_filtro.len()
        ),
        detalle_geo: format!("{} locaciones", solicitud.destinos.len()),
        fase: "DESCARGANDO".into(),
        progreso_descarga: 2,
        progreso_insercion: 0,
        registros_procesados: 0,
        total_registros: 0,
        mensaje: "Descargando tabulados estatales oficiales del INEGI...".into(),
    };

    state.tareas.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        if let Err(err_pre) = cpv::precargar_cpv_para_solicitud(&db_path, &solicitud).await {
            mod_tarea(&tareas_arc, id, |t| {
                t.fase = "ERROR".into();
                t.progreso_insercion = 0;
                t.registros_procesados = 0;
                t.mensaje = format!("Error en precarga CPV: {}", err_pre);
            });
            emitir_hud(&app, &db_path, &tareas_arc);
            return;
        }

        let mut recolectados: Vec<RegistroCPV> = Vec::new();
        let mut completados = 0usize;

        for chunk in solicitud.destinos.chunks(4) {
            let mut handles = Vec::with_capacity(chunk.len());
            for dest in chunk {
                let db_p = db_path.clone();
                let d_clone = dest.clone();
                let inds_clone = solicitud.indicadores.clone();
                let pers_clone = solicitud.periodos_filtro.clone();
                handles.push(tokio::spawn(async move {
                    let res = cpv::descargar_lote_cpv_por_destino(
                        &db_p,
                        &d_clone,
                        &inds_clone,
                        &pers_clone,
                    )
                    .await;
                    (d_clone.nomgeo, res)
                }));
            }

            let mut ultimo_nombre = String::new();
            for handle in handles {
                match handle.await {
                    Ok((nom, Ok(mut filas))) => {
                        ultimo_nombre = nom;
                        completados += 1;
                        recolectados.append(&mut filas);
                    }
                    Ok((_, Err(error_grave))) => {
                        mod_tarea(&tareas_arc, id, |t| {
                            t.fase = "ERROR".into();
                            t.progreso_insercion = 0;
                            t.registros_procesados = 0;
                            t.mensaje = format!(
                                "Consulta abortada (Rollback aplicado, 0 guardados): {}",
                                error_grave
                            );
                        });
                        emitir_hud(&app, &db_path, &tareas_arc);
                        return;
                    }
                    Err(join_err) => {
                        mod_tarea(&tareas_arc, id, |t| {
                            t.fase = "ERROR".into();
                            t.mensaje = format!("Error interno en hilo CPV: {}", join_err);
                        });
                        emitir_hud(&app, &db_path, &tareas_arc);
                        return;
                    }
                }
            }

            let pct = ((completados as f64 / total_destinos as f64) * 100.0) as u8;
            mod_tarea(&tareas_arc, id, |t| {
                t.progreso_descarga = pct;
                t.mensaje = format!(
                    "Procesadas {}/{} locaciones (última: {}) • {} registros listos",
                    completados,
                    total_destinos,
                    ultimo_nombre,
                    recolectados.len()
                );
            });
            emitir_hud(&app, &db_path, &tareas_arc);
        }

        if recolectados.is_empty() {
            let diag = cpv::obtener_ultimo_diagnostico_cpv();
            let msg_error = if diag.is_empty() {
                "No se obtuvieron registros CPV del INEGI para los filtros elegidos. Verifica tu conexión o token BISE.".to_string()
            } else {
                format!(
                    "No se obtuvieron registros CPV para los filtros elegidos. Diagnóstico: {}",
                    diag
                )
            };

            mod_tarea(&tareas_arc, id, |t| {
                t.fase = "ERROR".into();
                t.progreso_descarga = 100;
                t.progreso_insercion = 0;
                t.registros_procesados = 0;
                t.mensaje = msg_error;
            });
            emitir_hud(&app, &db_path, &tareas_arc);
            return;
        }

        let total_filas = recolectados.len();
        let total_rangos = recolectados
            .iter()
            .filter(|r| {
                r.indicador_id.starts_with("RANGOS_EDAD:")
                    || r.indicador_id.starts_with("RANGOS_EDAD_4:")
            })
            .count();
        let total_base = total_filas.saturating_sub(total_rangos);

        mod_tarea(&tareas_arc, id, |t| {
            t.fase = "INSERTANDO_SQLITE".into();
            t.progreso_descarga = 100;
            t.total_registros = total_filas;
            t.mensaje = "Ejecutando transacción atómica en SQLite...".into();
        });
        emitir_hud(&app, &db_path, &tareas_arc);

        match db::insertar_lote_cpv(&db_path, &recolectados) {
            Ok(insertados) => {
                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "COMPLETADO".into();
                    t.registros_procesados = insertados;
                    t.progreso_insercion = 100;
                    t.mensaje = format!(
                        "{} registros CPV confirmados ({} totales, {} rangos de edad).",
                        insertados, total_base, total_rangos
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

#[tauri::command]
async fn encolar_descarga_saic(
    solicitud: SolicitudDescargaSAIC,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let total_destinos = solicitud.destinos.len().max(1);

    let tarea = TareaCola {
        id,
        fuente: "SAIC".into(),
        titulo: format!(
            "Descarga SAIC 31-33 ({} claves exactas)",
            solicitud.actividades.len()
        ),
        detalle_geo: format!("{} locaciones", solicitud.destinos.len()),
        fase: "DESCARGANDO".into(),
        progreso_descarga: 0,
        progreso_insercion: 0,
        registros_procesados: 0,
        total_registros: 0,
        mensaje: "Extrayendo claves seleccionadas desde Datos Abiertos...".into(),
    };

    state.tareas.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        let mut recolectados = Vec::new();
        let mut excepciones_confidencialidad = 0;

        for (idx, dest) in solicitud.destinos.iter().enumerate() {
            let pct = (((idx + 1) as f64 / total_destinos as f64) * 100.0) as u8;
            mod_tarea(&tareas_arc, id, |t| {
                t.progreso_descarga = pct;
                t.mensaje = format!(
                    "Filtrando {} claves SCIAN en {}...",
                    solicitud.actividades.len(),
                    dest.nomgeo
                );
            });
            emitir_hud(&app, &db_path, &tareas_arc);

            match saic::descargar_lote_saic_por_destino(
                &db_path,
                dest,
                &solicitud.actividades,
                &solicitud.periodos_filtro,
            )
            .await
            {
                Ok(mut filas) => {
                    excepciones_confidencialidad +=
                        filas.iter().filter(|f| f.es_confidencial).count();
                    recolectados.append(&mut filas);
                }
                Err(error_grave) => {
                    mod_tarea(&tareas_arc, id, |t| {
                        t.fase = "ERROR".into();
                        t.progreso_insercion = 0;
                        t.registros_procesados = 0;
                        t.mensaje = format!(
                            "Consulta abortada (Rollback aplicado, 0 guardados): {}",
                            error_grave
                        );
                    });
                    emitir_hud(&app, &db_path, &tareas_arc);
                    return;
                }
            }
        }

        let total_filas = recolectados.len();
        mod_tarea(&tareas_arc, id, |t| {
            t.fase = "INSERTANDO_SQLITE".into();
            t.total_registros = total_filas;
            t.mensaje = "Ejecutando transacción atómica en SQLite...".into();
        });
        emitir_hud(&app, &db_path, &tareas_arc);

        match db::insertar_lote_saic(&db_path, &recolectados) {
            Ok(insertados) => {
                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "COMPLETADO".into();
                    t.registros_procesados = insertados;
                    t.progreso_insercion = 100;
                    t.mensaje = format!(
                        "{} registros SAIC guardados en lote ({} reservados Art. 38).",
                        insertados, excepciones_confidencialidad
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