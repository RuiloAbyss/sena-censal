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

export interface IndicadorMetaCPV {
  id: string;
  descripcion: string;
}

export interface SerieDescubiertaCPV {
  indicador: IndicadorMetaCPV;
  periodos_censales: number[];
  conteos_omitidos: number[];
}

export interface IndicadorScianMeta {
  indicador_id: string;
  codigo_scian: string;
  descripcion_scian: string;
  banco: string;
}

export interface SerieDescubiertaSAIC {
  meta: IndicadorScianMeta;
  periodos_disponibles: number[];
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
  registros_cpv: number;
  registros_saic: number;
  confidenciales_saic: number;
}

export interface EstadoHUD {
  tareas: TareaCola[];
  resumen_bd: ResumenBD;
}