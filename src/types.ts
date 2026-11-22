export type VistaMenu =
  | "DESCARGAR"
  | "CONSULTA"
  | "ANALISIS"
  | "BANCO"
  | "CONFIGURACION";

export interface ConfiguracionAnalisisSCN {
  cvegeos: string[];
  codigos_scian: string[];
  periodo_economico: number;
  indicador_cpv: string;
  usar_anio_fiscal: boolean;
  modo_padre_scian: string;
  modo_pte: string;
  solo_clusters_positivos: boolean;
  descartar_incompletos: boolean;
}

export interface RegistroBancoAnalisis {
  id: number;
  nombre: string;
  autor: string;
  descripcion: string;
  creado_en: string;
  actualizado_en: string;
  configuracion: ConfiguracionAnalisisSCN;
  entidades_requeridas: string[];
  periodos_cpv_requeridos: number[];
}

export interface SolicitudEjecucionEstudio {
  estudio: RegistroBancoAnalisis;
  nonce: number;
  advertencias?: string[];
}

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
  periodo: number;
  codigo_scian: string;
  codigo_padre: string;
  descripcion_scian: string;
  nivel: number;
  indicador_id: string;
}

export interface TareaCola {
  id: number;
  fuente: string;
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
  claves_scian_guardadas: number;
  registros_cpv: number;
  registros_saic: number;
  confidenciales_saic: number;
}

export interface EstadoDescargas {
  llaves_cpv: string[];
  llaves_saic: string[];
  periodos_scian_sincronizados: number[];
}

export interface EstadoHUD {
  tareas: TareaCola[];
  resumen_bd: ResumenBD;
  descargas: EstadoDescargas;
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
  poblacion_inicial_region: number;
  poblacion_final_region: number;
  cagr_poblacional: number;
  indice_especializacion_global: number;
  total_actividades_evaluadas: number;
  total_confidenciales: number;
  filas: FilaResultadoAnalitico[];
}