export interface EntidadGeo { cve_ent: string; nombre: string; }
export interface CatalogoGeoItem { cve_ent: string; cve_mun: string; nombre: string; }
export interface DestinoGeo { cve_ent: string; cve_mun: string; nombre_geo: string; }
export interface RangoEdadMeta { codigo: string; etiqueta: string; indicador_bise: string; }
export interface MetadatosCPV { periodos_censales: number[]; conteos_excluidos: number[]; rangos_edad: RangoEdadMeta[]; origen: string; }
export interface NodoScian { codigo: string; descripcion: string; nivel: number; tiene_hijos: boolean; hijos: NodoScian[]; }
export interface ActividadSeleccionada { codigo: string; descripcion: string; nivel: number; }
export interface MetadatosSAIC { periodos_censales: number[]; arbol_scian: NodoScian[]; origen: string; }
export interface TareaCola { id: number; fuente: "CPV"|"SAIC"; titulo: string; detalle_geo: string; fase: string; progreso_descarga: number; progreso_insercion: number; registros_procesados: number; total_registros: number; mensaje: string; }
export interface ResumenBD { total_cpv: number; total_saic: number; confidenciales_saic: number; municipios_indexados: number; catalogo_geo_total: number; }
export interface EstadoHUD { tareas: TareaCola[]; resumen_bd: ResumenBD; }