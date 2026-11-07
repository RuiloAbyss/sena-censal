pub mod cpv;
pub mod db;
pub mod geo;
pub mod saic;

use cpv::{SerieDescubiertaCPV, SolicitudDescargaCPV};
use db::{EntidadGeo, MunicipioGeo, ResumenBD};
use saic::{SerieDescubiertaSAIC, SolicitudDescargaSAIC};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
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
        registros_cpv: 0,
        registros_saic: 0,
        confidenciales_saic: 0,
    });
    let _ = app.emit(
        "hud:queue_update",
        EstadoHUD {
            tareas: lista,
            resumen_bd: resumen,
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

/// Lee las entidades guardadas en la tabla SQLite `cat_entidades`
#[tauri::command]
fn obtener_entidades_locales(state: State<'_, AppState>) -> Result<Vec<EntidadGeo>, String> {
    db::leer_entidades_db(&state.db_path).map_err(|e| e.to_string())
}

/// Lee los municipios guardados en la tabla SQLite `cat_municipios` para una entidad
#[tauri::command]
fn obtener_municipios_locales(
    cve_ent: String,
    state: State<'_, AppState>,
) -> Result<Vec<MunicipioGeo>, String> {
    db::leer_municipios_por_entidad_db(&state.db_path, &cve_ent).map_err(|e| e.to_string())
}

/// Descarga desde GAIA-INEGI las 32 entidades y todos los municipios de cada estado y los graba en sus tablas propias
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
        mensaje: "Conectando a https://gaia.inegi.org.mx/wscatgeo/v2/mgee/ ...".into(),
    };

    state.tareas.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        // 1. Descargar las 32 entidades federativas reales del INEGI
        match geo::descargar_entidades_wscatgeo().await {
            Ok(entidades) => {
                if let Err(e) = db::guardar_entidades_db(&db_path, &entidades) {
                    mod_tarea(&tareas_arc, id, |t| {
                        t.fase = "ERROR".into();
                        t.mensaje = format!("Error guardando entidades en SQLite: {}", e);
                    });
                    emitir_hud(&app, &db_path, &tareas_arc);
                    return;
                }

                let total_ent = entidades.len().max(1);
                let mut todos_los_municipios = Vec::new();

                // 2. Descargar los municipios estado por estado desde /wscatgeo/v2/mgem/{cve_ent}
                for (idx, ent) in entidades.iter().enumerate() {
                    let pct = (((idx + 1) as f64 / total_ent as f64) * 100.0) as u8;
                    mod_tarea(&tareas_arc, id, |t| {
                        t.progreso_descarga = pct;
                        t.mensaje = format!(
                            "Descargando municipios de {} ({}/{})...",
                            ent.nomgeo,
                            idx + 1,
                            total_ent
                        );
                    });
                    emitir_hud(&app, &db_path, &tareas_arc);

                    match geo::descargar_municipios_por_estado_wscatgeo(&ent.cve_ent).await {
                        Ok(mut muns) => {
                            todos_los_municipios.append(&mut muns);
                        }
                        Err(err) => {
                            mod_tarea(&tareas_arc, id, |t| {
                                t.mensaje = format!("Aviso en {}: {}", ent.cve_ent, err);
                            });
                        }
                    }
                }

                // 3. Guardar todos los municipios en la tabla `cat_municipios` por bloques
                let total_muns = todos_los_municipios.len();
                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "INSERTANDO_SQLITE".into();
                    t.total_registros = total_muns;
                    t.mensaje = format!("Grabando {} municipios en tabla cat_municipios...", total_muns);
                });
                emitir_hud(&app, &db_path, &tareas_arc);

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
                    t.mensaje = format!(
                        "Catálogo listo: {} estados y {} municipios grabados en SQLite.",
                        total_ent, insertados
                    );
                });
                emitir_hud(&app, &db_path, &tareas_arc);
                let _ = app.emit("geo:catalog_ready", ());
            }
            Err(err) => {
                mod_tarea(&tareas_arc, id, |t| {
                    t.fase = "ERROR".into();
                    t.mensaje = err.clone();
                });
                emitir_hud(&app, &db_path, &tareas_arc);
            }
        }
    });

    Ok(id)
}

#[tauri::command]
async fn consultar_metadatos_indicador_cpv(
    indicador_id: String,
    token: String,
) -> Result<SerieDescubiertaCPV, String> {
    cpv::inspeccionar_indicador_cpv_inegi(&indicador_id, &token).await
}

#[tauri::command]
async fn consultar_metadatos_indicador_saic(
    indicador_id: String,
    codigo_scian: String,
    banco: String,
    token: String,
) -> Result<SerieDescubiertaSAIC, String> {
    saic::inspeccionar_indicador_saic_inegi(&indicador_id, &codigo_scian, &banco, &token).await
}

#[tauri::command]
async fn encolar_descarga_cpv(
    solicitud: SolicitudDescargaCPV,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    if solicitud.token.trim().is_empty() {
        return Err("Se requiere un Token válido de la API de Indicadores del INEGI.".into());
    }

    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let total_pasos = (solicitud.destinos.len() * solicitud.indicadores.len()).max(1);

    let tarea = TareaCola {
        id,
        fuente: "CPV".into(),
        titulo: format!(
            "CPV Real ({} ind.) • Periodos: {:?}",
            solicitud.indicadores.len(),
            solicitud.periodos_filtro
        ),
        detalle_geo: format!("{} unidades geoestadísticas", solicitud.destinos.len()),
        fase: "DESCARGANDO".into(),
        progreso_descarga: 0,
        progreso_insercion: 0,
        registros_procesados: 0,
        total_registros: 0,
        mensaje: "Iniciando peticiones HTTP a BISE-INEGI...".into(),
    };

    state.tareas.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        let mut paso_actual = 0;
        let mut recolectados = Vec::new();
        let mut ultimo_error = String::new();

        for dest in &solicitud.destinos {
            for ind in &solicitud.indicadores {
                paso_actual += 1;
                let pct = ((paso_actual as f64 / total_pasos as f64) * 100.0) as u8;
                mod_tarea(&tareas_arc, id, |t| {
                    t.progreso_descarga = pct;
                    t.mensaje = format!("GET INEGI BISE: {} en {} ({})...", ind.id, dest.nomgeo, dest.cvegeo);
                });
                emitir_hud(&app, &db_path, &tareas_arc);

                match cpv::descargar_cpv_real_por_destino(
                    dest,
                    ind,
                    &solicitud.periodos_filtro,
                    &solicitud.token,
                )
                .await
                {
                    Ok(mut filas) => recolectados.append(&mut filas),
                    Err(e) => ultimo_error = e,
                }
            }
        }

        if recolectados.is_empty() {
            mod_tarea(&tareas_arc, id, |t| {
                t.fase = "ERROR".into();
                t.mensaje = format!(
                    "INEGI no devolvió observaciones para la consulta. Detalle: {}",
                    ultimo_error
                );
            });
            emitir_hud(&app, &db_path, &tareas_arc);
            return;
        }

        let total_filas = recolectados.len();
        mod_tarea(&tareas_arc, id, |t| {
            t.fase = "INSERTANDO_SQLITE".into();
            t.total_registros = total_filas;
        });

        let mut insertados = 0;
        for chunk in recolectados.chunks(2000) {
            if let Ok(n) = db::insertar_lote_cpv(&db_path, chunk) {
                insertados += n;
                let pct_ins = ((insertados as f64 / total_filas as f64) * 100.0) as u8;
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
            t.mensaje = format!("{} observaciones reales CPV guardadas en SQLite.", insertados);
        });
        emitir_hud(&app, &db_path, &tareas_arc);
    });

    Ok(id)
}

#[tauri::command]
async fn encolar_descarga_saic(
    solicitud: SolicitudDescargaSAIC,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<u64, String> {
    if solicitud.token.trim().is_empty() {
        return Err("Se requiere un Token válido de la API de Indicadores del INEGI.".into());
    }

    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let total_pasos = (solicitud.destinos.len() * solicitud.series.len()).max(1);

    let tarea = TareaCola {
        id,
        fuente: "SAIC".into(),
        titulo: format!(
            "SAIC Real ({} series) • Periodos: {:?}",
            solicitud.series.len(),
            solicitud.periodos_filtro
        ),
        detalle_geo: format!("{} unidades geoestadísticas", solicitud.destinos.len()),
        fase: "DESCARGANDO".into(),
        progreso_descarga: 0,
        progreso_insercion: 0,
        registros_procesados: 0,
        total_registros: 0,
        mensaje: "Iniciando peticiones HTTP a BIE-BISE INEGI...".into(),
    };

    state.tareas.lock().map_err(|e| e.to_string())?.insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        let mut paso_actual = 0;
        let mut recolectados = Vec::new();
        let mut ultimo_error = String::new();

        for dest in &solicitud.destinos {
            for serie in &solicitud.series {
                paso_actual += 1;
                let pct = ((paso_actual as f64 / total_pasos as f64) * 100.0) as u8;
                mod_tarea(&tareas_arc, id, |t| {
                    t.progreso_descarga = pct;
                    t.mensaje = format!(
                        "GET INEGI {}: Ind. {} en {}...",
                        serie.banco, serie.indicador_id, dest.nomgeo
                    );
                });
                emitir_hud(&app, &db_path, &tareas_arc);

                match saic::descargar_saic_real_por_destino(
                    dest,
                    serie,
                    &solicitud.periodos_filtro,
                    &solicitud.token,
                )
                .await
                {
                    Ok(mut filas) => recolectados.append(&mut filas),
                    Err(e) => ultimo_error = e,
                }
            }
        }

        if recolectados.is_empty() {
            mod_tarea(&tareas_arc, id, |t| {
                t.fase = "ERROR".into();
                t.mensaje = format!(
                    "INEGI no devolvió observaciones económicas. Detalle: {}",
                    ultimo_error
                );
            });
            emitir_hud(&app, &db_path, &tareas_arc);
            return;
        }

        let total_filas = recolectados.len();
        mod_tarea(&tareas_arc, id, |t| {
            t.fase = "INSERTANDO_SQLITE".into();
            t.total_registros = total_filas;
        });

        let mut insertados = 0;
        for chunk in recolectados.chunks(2000) {
            if let Ok(n) = db::insertar_lote_saic(&db_path, chunk) {
                insertados += n;
                let pct_ins = ((insertados as f64 / total_filas as f64) * 100.0) as u8;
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
            t.mensaje = format!("{} observaciones reales SAIC guardadas en SQLite.", insertados);
        });
        emitir_hud(&app, &db_path, &tareas_arc);
    });

    Ok(id)
}

#[tauri::command]
fn obtener_estado_hud(state: State<'_, AppState>) -> Result<EstadoHUD, String> {
    let tareas = state.tareas.lock().map_err(|e| e.to_string())?.clone();
    let resumen_bd = db::obtener_resumen_bd(&state.db_path).map_err(|e| e.to_string())?;
    Ok(EstadoHUD { tareas, resumen_bd })
}

#[tauri::command]
fn limpiar_colas_completadas(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if let Ok(mut g) = state.tareas.lock() {
        g.retain(|t| t.fase != "COMPLETADO" && t.fase != "ERROR");
    }
    emitir_hud(&app, &state.db_path, &state.tareas);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_dir = app.path().app_data_dir().expect("Error obteniendo app_data_dir");
            let db_path = app_dir.join("sena_censal_real.db");
            println!(">>> Base de datos SQLite ubicada en: {:?}", db_path);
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
            sincronizar_catalogo_geo_inegi,
            consultar_metadatos_indicador_cpv,
            consultar_metadatos_indicador_saic,
            encolar_descarga_cpv,
            encolar_descarga_saic,
            obtener_estado_hud,
            limpiar_colas_completadas
        ])
        .run(tauri::generate_context!())
        .expect("Error ejecutando SENA-Censal");
}