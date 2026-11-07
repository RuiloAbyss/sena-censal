pub mod cpv;
pub mod db;
pub mod geo;
pub mod saic;

use cpv::{MetadatosCPV, SolicitudDescargaCPV};
use db::{CatalogoGeoItem, ResumenBD};
use geo::{DestinoGeo, EntidadGeo};
use saic::{MetadatosSAIC, NodoScian, SolicitudDescargaSAIC};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

static TASK_ID_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TareaCola {
    pub id: u64, pub fuente: String, pub titulo: String, pub detalle_geo: String,
    pub fase: String, pub progreso_descarga: u8, pub progreso_insercion: u8,
    pub registros_procesados: usize, pub total_registros: usize, pub mensaje: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EstadoHUD { pub tareas: Vec<TareaCola>, pub resumen_bd: ResumenBD }

pub struct AppState { pub db_path: PathBuf, pub tareas: Arc<Mutex<Vec<TareaCola>>> }

fn emitir_hud(app: &AppHandle, db_path: &PathBuf, tareas: &Arc<Mutex<Vec<TareaCola>>>) {
    let lista = tareas.lock().unwrap().clone();
    let resumen = db::obtener_resumen_bd(db_path).unwrap_or(ResumenBD { total_cpv: 0, total_saic: 0, confidenciales_saic: 0, municipios_indexados: 0, catalogo_geo_total: 0 });
    let _ = app.emit("hud:queue_update", EstadoHUD { tareas: lista, resumen_bd: resumen });
}

fn mod_tarea<F>(tareas: &Arc<Mutex<Vec<TareaCola>>>, id: u64, mut f: F) where F: FnMut(&mut TareaCola) {
    if let Ok(mut g) = tareas.lock() { if let Some(t) = g.iter_mut().find(|x| x.id == id) { f(t); } }
}

#[tauri::command]
async fn sincronizar_entidades_geo() -> Result<Vec<EntidadGeo>, String> { geo::sincronizar_entidades_inegi().await }

#[tauri::command]
async fn cargar_municipios_geo(cve_ent: String, state: State<'_, AppState>) -> Result<Vec<CatalogoGeoItem>, String> {
    geo::cargar_municipios_estado(&state.db_path, &cve_ent).await
}

#[tauri::command]
async fn cargar_metadatos_cpv(token: String) -> Result<MetadatosCPV, String> { cpv::extraer_metadatos_cpv_inegi(&token).await }

#[tauri::command]
async fn cargar_metadatos_saic(token: String) -> Result<MetadatosSAIC, String> { saic::extraer_metadatos_saic_inegi(&token).await }

#[tauri::command]
async fn expandir_nodo_scian(codigo_padre: String) -> Result<Vec<NodoScian>, String> { saic::obtener_hijos_scian(&codigo_padre).await }

#[tauri::command]
async fn encolar_descarga_cpv(solicitud: SolicitudDescargaCPV, app: AppHandle, state: State<'_, AppState>) -> Result<u64, String> {
    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let n_dest = solicitud.destinos.len().max(1);
    let tarea = TareaCola { id, fuente: "CPV".into(), titulo: "Descarga CPV".into(), detalle_geo: format!("{} destinos", n_dest), fase: "EN_COLA_DESCARGA".into(), progreso_descarga: 0, progreso_insercion: 0, registros_procesados: 0, total_registros: 0, mensaje: "Iniciando...".into() };
    state.tareas.lock().unwrap().insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        let mut acum = Vec::new();
        for (i, d) in solicitud.destinos.iter().enumerate() {
            mod_tarea(&tareas_arc, id, |t| { t.fase = "DESCARGANDO".into(); t.progreso_descarga = (((i+1) as f64 / n_dest as f64)*100.0) as u8; });
            emitir_hud(&app, &db_path, &tareas_arc);
            if let Ok(mut par) = cpv::ejecutar_descarga_lote_cpv(d, &solicitud.periodos, &solicitud.rangos_edad, &solicitud.token).await { acum.append(&mut par); }
        }
        let tot = acum.len();
        mod_tarea(&tareas_arc, id, |t| { t.fase = "EN_COLA_INSERCION".into(); t.progreso_descarga = 100; t.total_registros = tot; });
        let mut ins = 0;
        for c in acum.chunks(5000) {
            mod_tarea(&tareas_arc, id, |t| { t.fase = "INSERTANDO_SQLITE".into(); });
            if let Ok(n) = db::insertar_lote_cpv(&db_path, c) {
                ins += n;
                mod_tarea(&tareas_arc, id, |t| { t.registros_procesados = ins; t.progreso_insercion = if tot>0 {((ins as f64/tot as f64)*100.0) as u8} else {100}; });
                emitir_hud(&app, &db_path, &tareas_arc);
            }
        }
        mod_tarea(&tareas_arc, id, |t| { t.fase = "COMPLETADO".into(); t.progreso_insercion = 100; t.mensaje = "Completado".into(); });
        emitir_hud(&app, &db_path, &tareas_arc);
    });
    Ok(id)
}

#[tauri::command]
async fn encolar_descarga_saic(solicitud: SolicitudDescargaSAIC, app: AppHandle, state: State<'_, AppState>) -> Result<u64, String> {
    let id = TASK_ID_SEQ.fetch_add(1, Ordering::SeqCst);
    let n_dest = solicitud.destinos.len().max(1);
    let tarea = TareaCola { id, fuente: "SAIC".into(), titulo: "Descarga SAIC".into(), detalle_geo: format!("{} destinos", n_dest), fase: "EN_COLA_DESCARGA".into(), progreso_descarga: 0, progreso_insercion: 0, registros_procesados: 0, total_registros: 0, mensaje: "Iniciando...".into() };
    state.tareas.lock().unwrap().insert(0, tarea);
    let tareas_arc = Arc::clone(&state.tareas);
    let db_path = state.db_path.clone();
    emitir_hud(&app, &db_path, &tareas_arc);

    tokio::spawn(async move {
        let mut acum = Vec::new();
        for (i, d) in solicitud.destinos.iter().enumerate() {
            mod_tarea(&tareas_arc, id, |t| { t.fase = "DESCARGANDO".into(); t.progreso_descarga = (((i+1) as f64 / n_dest as f64)*100.0) as u8; });
            emitir_hud(&app, &db_path, &tareas_arc);
            if let Ok(mut par) = saic::ejecutar_descarga_lote_saic(d, &solicitud.periodos, &solicitud.actividades, &solicitud.token).await { acum.append(&mut par); }
        }
        let tot = acum.len();
        mod_tarea(&tareas_arc, id, |t| { t.fase = "EN_COLA_INSERCION".into(); t.progreso_descarga = 100; t.total_registros = tot; });
        let mut ins = 0;
        for c in acum.chunks(5000) {
            mod_tarea(&tareas_arc, id, |t| { t.fase = "INSERTANDO_SQLITE".into(); });
            if let Ok(n) = db::insertar_lote_saic(&db_path, c) {
                ins += n;
                mod_tarea(&tareas_arc, id, |t| { t.registros_procesados = ins; t.progreso_insercion = if tot>0 {((ins as f64/tot as f64)*100.0) as u8} else {100}; });
                emitir_hud(&app, &db_path, &tareas_arc);
            }
        }
        mod_tarea(&tareas_arc, id, |t| { t.fase = "COMPLETADO".into(); t.progreso_insercion = 100; t.mensaje = "Completado".into(); });
        emitir_hud(&app, &db_path, &tareas_arc);
    });
    Ok(id)
}

#[tauri::command]
fn obtener_estado_hud(state: State<'_, AppState>) -> Result<EstadoHUD, String> {
    Ok(EstadoHUD { tareas: state.tareas.lock().unwrap().clone(), resumen_bd: db::obtener_resumen_bd(&state.db_path).unwrap() })
}

#[tauri::command]
fn limpiar_colas_completadas(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    state.tareas.lock().unwrap().retain(|t| t.fase != "COMPLETADO" && t.fase != "ERROR");
    emitir_hud(&app, &state.db_path, &state.tareas);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_dir = app.path().app_data_dir().expect("Error obteniendo app_data_dir");
            let db_path = app_dir.join("sena_censal_v2.db");

            // Imprime la ubicación real en tu terminal de desarrollo
            println!(">>> Base de datos SQLite ubicada en: {:?}", db_path);

            db::init_db(&db_path).expect("Error inicializando SQLite");

            app.manage(AppState {
                db_path,
                tareas: Arc::new(Mutex::new(Vec::new())),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sincronizar_entidades_geo,
            cargar_municipios_geo,
            cargar_metadatos_cpv,
            cargar_metadatos_saic,
            expandir_nodo_scian,
            encolar_descarga_cpv,
            encolar_descarga_saic,
            obtener_estado_hud,
            limpiar_colas_completadas
        ])
        .run(tauri::generate_context!())
        .expect("Error ejecutando SENA-Censal");
}