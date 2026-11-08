export interface EntidadGeo {
  cve_ent: string;
  nomgeo: string;
  nom_abrev: string;
  pob_total: number;
}

export interface MunicipioGeo {
  cvegeo: string;
  cve_ent: string;
  cve_mun: string;
  nomgeo: string;
  pob_total: number;
}

export interface DestinoGeo {
  cvegeo: string;
  cve_ent: string;
  cve_mun: string;
  nomgeo: string;
}

export interface ItemCatalogoScian {
  codigo_scian: string;
  codigo_padre: string;
  descripcion_scian: string;
  nivel: number;
  indicador_id: string;
  banco: string;
  periodos_csv: string;
}

export interface IndicadorMetaCPV {
  id: string;
  descripcion: string;
}

export interface IndicadorScianMeta {
  indicador_id: string;
  codigo_scian: string;
  descripcion_scian: string;
  nivel: number;
  banco: string;
}

export interface NodoScian {
  codigo: string;
  descripcion: string;
  nivel: number; // 2=Sector, 3=Subsector, 4=Rama, 5=Subrama, 6=Clase
  indicador_id: string;
  banco: string;
  periodos: number[];
  hijos: NodoScian[];
}

export interface TareaCola {
  id: number;
  fuente: "GEO" | "CPV" | "SAIC";
  titulo: string;
  detalle_geo: string;
  fase: string;
  progreso_descarga: number;
  progreso_insercion: number;
  registros_procesados: number;
  total_registros: number;
  mensaje: string;
}

export interface ResumenBD {
  entidades_guardadas: number;
  municipios_guardados: number;
  derivaciones_scian_guardadas: number;
  registros_cpv: number;
  registros_saic: number;
  confidenciales_saic: number;
}

export interface EstadoDescargas {
  llaves_cpv: string[];
  llaves_saic: string[];
}

export interface EstadoHUD {
  tareas: TareaCola[];
  resumen_bd: ResumenBD;
  descargas: EstadoDescargas;
}

export interface ParametrosConsultaAnalitica {
  modelo: "LQ_ESPECIALIZACION" | "SHIFT_SHARE_INTERCENSAL" | "CLUSTERS_FREGOSO";
  cvegeo_estudio: string;
  nomgeo_estudio: string;
  cvegeo_referencia: string;
  anio_inicial: number;
  anio_final: number;
  nivel_scian_filtro: number;
}

export interface FilaResultadoAnalitico {
  codigo_scian: string;
  descripcion_scian: string;
  valor_inicial_region: number;
  valor_final_region: number;
  cagr_regional: number;
  lq_inicial: number;
  lq_final: number;
  efecto_nacional: number;
  efecto_sectorial: number;
  efecto_competitivo: number;
  clasificacion: string;
  es_confidencial: boolean;
}

export interface ResultadoConsultaAnalitica {
  parametros: ParametrosConsultaAnalitica;
  poblacion_inicial_region: number;
  poblacion_final_region: number;
  cagr_poblacional: number;
  indice_especializacion_global: number;
  total_actividades_evaluadas: number;
  total_confidenciales: number;
  filas: FilaResultadoAnalitico[];
}

export interface ItemCatalogoScian {
  periodo: number;
  codigo_scian: string;
  codigo_padre: string;
  descripcion_scian: string;
  nivel: number;
}

export interface EstadoDescargas {
  llaves_cpv: string[];
  llaves_saic: string[];
  periodos_scian_escaneados: number[];
}

export interface NodoScianApi {
  codigo_scian: string;
  codigo_padre: string;
  descripcion_scian: string;
  nivel: number;
  tiene_hijos: boolean;
  periodos_censales: number[];
  hijos: NodoScianApi[];
}