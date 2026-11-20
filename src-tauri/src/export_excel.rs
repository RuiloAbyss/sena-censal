use crate::analisis::{FilaEspecializacionCluster, FilaPoblacionCAGR, ResultadoAnalisisCAGR};
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, Worksheet};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SolicitudExportarAnalisisExcel {
    /// "COMPLETO" | "CLUSTERS" | "CAGR"
    pub tipo_exportacion: String,
    pub solo_clusters_positivos: bool,
    pub descartar_incompletos: bool,
    pub resultado: ResultadoAnalisisCAGR,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RespuestaExportacionExcel {
    pub ruta_archivo: String,
    pub nombre_archivo: String,
    pub hojas_creadas: Vec<String>,
    pub filas_exportadas: usize,
}

struct PaletaEstilos {
    // Banner superior
    titulo: Format,
    subtitulo: Format,
    formula: Format,

    // Encabezados nivel 1 (grupo) y nivel 2 (columna) por tipo
    grp_id: Format,
    hdr_id: Format,
    grp_econ: Format,
    hdr_econ: Format,
    grp_demo: Format,
    hdr_demo: Format,
    grp_coef: Format,
    hdr_coef: Format,
    grp_res: Format,
    hdr_res: Format,

    // Celdas de datos por tipo
    txt_id: Format,
    txt_id_code: Format,
    txt_id_zebra: Format,
    txt_id_code_zebra: Format,

    num_econ: Format,
    num_demo: Format,
    num_coef: Format,
    num_coef_destacado: Format,
    pct_pos: Format,
    pct_neg: Format,
    pct_cero: Format,
    anio_centro: Format,

    // Resultados y conclusiones resaltados
    res_poblacion_destacada: Format,
    res_cluster_si: Format,
    res_cluster_si_texto: Format,
    res_cluster_no: Format,
    res_cluster_no_texto: Format,
    res_alerta: Format,
    res_alerta_texto: Format,

    // Fila de totales y resumen ejecutivo
    tot_label: Format,
    tot_num: Format,
    tot_pct: Format,
    tot_destacado: Format,
    kpi_label: Format,
    kpi_val: Format,
    kpi_val_verde: Format,
    aviso_vacio: Format,
}

impl PaletaEstilos {
    fn crear() -> Self {
        let borde_suave = Color::RGB(0xCBD5E1);
        let borde_oscuro = Color::RGB(0x0F172A);
        let borde_verde = Color::RGB(0x16A34A);

        let base_grp = |hex: u32| {
            Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(hex))
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(Color::White)
        };

        let base_hdr = |hex: u32| {
            Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(hex))
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_text_wrap()
                .set_border(FormatBorder::Thin)
                .set_border_color(Color::RGB(0xE2E8F0))
        };

        Self {
            titulo: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(14.0)
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(0x0F172A))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter),

            subtitulo: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0xE2E8F0))
                .set_background_color(Color::RGB(0x1E293B))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter),

            formula: Format::new()
                .set_italic()
                .set_font_name("Calibri")
                .set_font_size(9.5)
                .set_font_color(Color::RGB(0x334155))
                .set_background_color(Color::RGB(0xF1F5F9))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_border_bottom(FormatBorder::Thin)
                .set_border_color(borde_suave),

            grp_id: base_grp(0x1E293B),
            hdr_id: base_hdr(0x334155),
            grp_econ: base_grp(0x1D4ED8),
            hdr_econ: base_hdr(0x2563EB),
            grp_demo: base_grp(0x0F766E),
            hdr_demo: base_hdr(0x0D9488),
            grp_coef: base_grp(0x4338CA),
            hdr_coef: base_hdr(0x4F46E5),
            grp_res: base_grp(0x047857),
            hdr_res: base_hdr(0x059669),

            txt_id: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x0F172A))
                .set_background_color(Color::White)
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            txt_id_code: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x0F172A))
                .set_background_color(Color::White)
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            txt_id_zebra: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x0F172A))
                .set_background_color(Color::RGB(0xF8FAFC))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            txt_id_code_zebra: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x0F172A))
                .set_background_color(Color::RGB(0xF8FAFC))
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            num_econ: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x1E3A8A))
                .set_background_color(Color::RGB(0xEFF6FF))
                .set_num_format("#,##0")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            num_demo: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x115E59))
                .set_background_color(Color::RGB(0xF0FDFA))
                .set_num_format("#,##0")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            num_coef: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x312E81))
                .set_background_color(Color::RGB(0xEEF2FF))
                .set_num_format("#,##0.000")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            num_coef_destacado: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x3730A3))
                .set_background_color(Color::RGB(0xE0E7FF))
                .set_num_format("#,##0.000")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            pct_pos: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x15803D))
                .set_background_color(Color::RGB(0xEEF2FF))
                .set_num_format("+0.000%")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            pct_neg: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0xB91C1C))
                .set_background_color(Color::RGB(0xFEF2F2))
                .set_num_format("0.000%")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            pct_cero: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x475569))
                .set_background_color(Color::RGB(0xEEF2FF))
                .set_num_format("0.000%")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            anio_centro: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x1E3A8A))
                .set_background_color(Color::RGB(0xEFF6FF))
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            res_poblacion_destacada: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.5)
                .set_font_color(Color::RGB(0x064E3B))
                .set_background_color(Color::RGB(0xA7F3D0))
                .set_num_format("#,##0")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_verde),

            res_cluster_si: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.5)
                .set_font_color(Color::RGB(0x14532D))
                .set_background_color(Color::RGB(0x86EFAC))
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_verde),

            res_cluster_si_texto: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x14532D))
                .set_background_color(Color::RGB(0xBBF7D0))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_verde),

            res_cluster_no: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x475569))
                .set_background_color(Color::RGB(0xE2E8F0))
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            res_cluster_no_texto: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x475569))
                .set_background_color(Color::RGB(0xF1F5F9))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            res_alerta: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x92400E))
                .set_background_color(Color::RGB(0xFDE68A))
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(Color::RGB(0xD97706)),

            res_alerta_texto: Format::new()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x92400E))
                .set_background_color(Color::RGB(0xFEF3C7))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(Color::RGB(0xD97706)),

            tot_label: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.5)
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(0x0F172A))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_oscuro),

            tot_num: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.5)
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(0x1E293B))
                .set_num_format("#,##0")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_oscuro),

            tot_pct: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.5)
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(0x1E293B))
                .set_num_format("0.000%")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_oscuro),

            tot_destacado: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.5)
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(0x047857))
                .set_num_format("#,##0")
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_verde),

            kpi_label: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x1E293B))
                .set_background_color(Color::RGB(0xF1F5F9))
                .set_align(FormatAlign::Left)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            kpi_val: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(10.5)
                .set_font_color(Color::RGB(0x0F172A))
                .set_background_color(Color::White)
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),

            kpi_val_verde: Format::new()
                .set_bold()
                .set_font_name("Calibri")
                .set_font_size(11.0)
                .set_font_color(Color::RGB(0x14532D))
                .set_background_color(Color::RGB(0xBBF7D0))
                .set_align(FormatAlign::Right)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_verde),

            aviso_vacio: Format::new()
                .set_italic()
                .set_font_name("Calibri")
                .set_font_size(10.0)
                .set_font_color(Color::RGB(0x64748B))
                .set_background_color(Color::RGB(0xF8FAFC))
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_border(FormatBorder::Thin)
                .set_border_color(borde_suave),
        }
    }
}

fn escribir_hoja_resumen(
    sheet: &mut Worksheet,
    res: &ResultadoAnalisisCAGR,
    filas_clusters: &[&FilaEspecializacionCluster],
    est: &PaletaEstilos,
) -> Result<(), String> {
    sheet
        .set_name("Resumen_de_Analisis")
        .map_err(|e| e.to_string())?;

    sheet.set_row_height(0, 30.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(1, 20.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(2, 10.0).map_err(|e| e.to_string())?;

    sheet
        .merge_range(
            0,
            0,
            0,
            8,
            "  SENA-CENSAL • REPORTE EJECUTIVO DE ESPECIALIZACIÓN Y CLÚSTERES",
            &est.titulo,
        )
        .map_err(|e| e.to_string())?;

    sheet
        .merge_range(
            1,
            0,
            1,
            8,
            &format!(
                "  Censo Económico {} (Año fiscal sincronizado: {}) • {}",
                res.periodo_economico, res.anio_demografico, res.indicador_cpv_label
            ),
            &est.subtitulo,
        )
        .map_err(|e| e.to_string())?;

    // Bloque 1: Parámetros y KPIs
    sheet.set_row_height(3, 22.0).map_err(|e| e.to_string())?;
    sheet
        .merge_range(3, 0, 3, 3, "PARÁMETROS Y RESULTADOS GLOBALES", &est.grp_res)
        .map_err(|e| e.to_string())?;

    let positivos_filtrados: Vec<&&FilaEspecializacionCluster> =
        filas_clusters.iter().filter(|f| f.es_cluster).collect();

    let metricas: Vec<(&str, String, bool)> = vec![
        (
            "Periodo Económico Evaluado",
            format!("CE {} (Año fiscal {})", res.periodo_economico, res.anio_demografico),
            false,
        ),
        ("Base Demográfica (PTE)", res.indicador_cpv_label.clone(), false),
        ("Referencia de PTE", res.modo_pte_label.clone(), false),
        ("Industria Padre (Ti / Ei)", res.modo_padre_label.clone(), false),
        (
            "Regiones Sincronizadas por CAGR",
            format!("{} de {}", res.regiones_sincronizadas, res.regiones_participantes),
            false,
        ),
        (
            "Población Total Estimada (CAGR)",
            format!("{}", res.poblacion_total_estimada.round() as i64),
            true,
        ),
        (
            "Clústeres Positivos Detectados (¿Es Clúster? = Sí)",
            format!(
                "{} positivos de {} evaluaciones válidas",
                positivos_filtrados.len(),
                res.total_validos
            ),
            true,
        ),
        (
            "Registros Descartados (Incompletos / Art. 38)",
            format!("{}", res.total_descartados_incompletos),
            false,
        ),
    ];

    let mut fila_actual: u32 = 4;
    for (etiqueta, valor, resaltar) in metricas {
        sheet
            .set_row_height(fila_actual, 20.0)
            .map_err(|e| e.to_string())?;
        sheet
            .merge_range(fila_actual, 0, fila_actual, 1, etiqueta, &est.kpi_label)
            .map_err(|e| e.to_string())?;
        let fmt_v = if resaltar { &est.kpi_val_verde } else { &est.kpi_val };
        sheet
            .merge_range(fila_actual, 2, fila_actual, 3, &valor, fmt_v)
            .map_err(|e| e.to_string())?;
        fila_actual += 1;
    }

    // Bloque 2: Listado de Clústeres Positivos Detectados
    fila_actual += 1;
    sheet
        .set_row_height(fila_actual, 22.0)
        .map_err(|e| e.to_string())?;
    sheet
        .merge_range(
            fila_actual,
            0,
            fila_actual,
            8,
            "CLÚSTERES DETECTADOS CON VALIDACIÓN POSITIVA (Kc > 1 y Ks > Ki)",
            &est.grp_res,
        )
        .map_err(|e| e.to_string())?;
    fila_actual += 1;

    sheet
        .set_row_height(fila_actual, 24.0)
        .map_err(|e| e.to_string())?;
    let headers_pos = [
        ("CVEGEO", &est.hdr_id),
        ("Ubicación", &est.hdr_id),
        ("SCIAN", &est.hdr_id),
        ("Actividad del Sector", &est.hdr_id),
        ("Ts", &est.hdr_econ),
        ("Es", &est.hdr_econ),
        ("Ks (CULS)", &est.hdr_coef),
        ("Ki (CULI)", &est.hdr_coef),
        ("Kc (CC)", &est.hdr_res),
    ];
    for (col, (texto, fmt)) in headers_pos.iter().enumerate() {
        sheet
            .write_string_with_format(fila_actual, col as u16, *texto, fmt)
            .map_err(|e| e.to_string())?;
    }
    fila_actual += 1;

    if positivos_filtrados.is_empty() {
        sheet
            .merge_range(
                fila_actual,
                0,
                fila_actual,
                8,
                "No se detectaron clústeres positivos bajo los criterios y filtros seleccionados.",
                &est.aviso_vacio,
            )
            .map_err(|e| e.to_string())?;
    } else {
        for (i, item) in positivos_filtrados.iter().enumerate() {
            let f = **item;
            let zebra = i % 2 == 1;
            let fmt_txt = if zebra { &est.txt_id_zebra } else { &est.txt_id };
            let fmt_cod = if zebra {
                &est.txt_id_code_zebra
            } else {
                &est.txt_id_code
            };

            sheet
                .set_row_height(fila_actual, 20.0)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(fila_actual, 0, &f.cvegeo, fmt_cod)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(fila_actual, 1, &f.nomgeo, fmt_txt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(fila_actual, 2, &f.codigo_scian, fmt_cod)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(fila_actual, 3, &f.descripcion_scian, fmt_txt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(fila_actual, 4, f.ts, &est.num_econ)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(fila_actual, 5, f.es, &est.num_econ)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(fila_actual, 6, f.ks, &est.num_coef_destacado)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(fila_actual, 7, f.ki, &est.num_coef)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(fila_actual, 8, f.kc, &est.res_cluster_si)
                .map_err(|e| e.to_string())?;
            fila_actual += 1;
        }
    }

    let anchos = [12.0, 26.0, 12.0, 34.0, 13.0, 12.0, 13.0, 13.0, 15.0];
    for (c, w) in anchos.iter().enumerate() {
        sheet
            .set_column_width(c as u16, *w)
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

fn escribir_hoja_clusters(
    sheet: &mut Worksheet,
    res: &ResultadoAnalisisCAGR,
    filas: &[&FilaEspecializacionCluster],
    est: &PaletaEstilos,
) -> Result<(), String> {
    sheet
        .set_name("Especializacion_Clusters")
        .map_err(|e| e.to_string())?;

    sheet.set_row_height(0, 28.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(1, 20.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(2, 19.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(3, 8.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(4, 22.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(5, 28.0).map_err(|e| e.to_string())?;

    // Banner de título
    sheet
        .merge_range(
            0,
            0,
            0,
            14,
            "  SENA-CENSAL • ANÁLISIS DE ESPECIALIZACIÓN ECONÓMICA Y DETECCIÓN DE CLÚSTERES",
            &est.titulo,
        )
        .map_err(|e| e.to_string())?;

    sheet
        .merge_range(
            1,
            0,
            1,
            14,
            &format!(
                "  Censo Económico {} (PTE sincronizada a {}) | {} | {} | {}",
                res.periodo_economico,
                res.anio_demografico,
                res.indicador_cpv_label,
                res.modo_pte_label,
                res.modo_padre_label
            ),
            &est.subtitulo,
        )
        .map_err(|e| e.to_string())?;

    sheet
        .merge_range(
            2,
            0,
            2,
            14,
            "  Fórmulas: Ks (CULS) = Ts / Es  •  Ki (CULI) = Ti / Ei  •  Kc (CC) = (Ts / Ti) / (Ti / PTE)  •  Validación: ¿Es Clúster? = Sí cuando Kc > 1 y Ks > Ki",
            &est.formula,
        )
        .map_err(|e| e.to_string())?;

    // Fila 4: Grupos estilizados por tipo
    sheet
        .merge_range(4, 0, 4, 4, "IDENTIFICACIÓN Y CLASIFICACIÓN", &est.grp_id)
        .map_err(|e| e.to_string())?;
    sheet
        .merge_range(4, 5, 4, 8, "VARIABLES ECONÓMICAS (SAIC)", &est.grp_econ)
        .map_err(|e| e.to_string())?;
    sheet
        .write_string_with_format(4, 9, "BASE CPV", &est.grp_demo)
        .map_err(|e| e.to_string())?;
    sheet
        .merge_range(4, 10, 4, 12, "COEFICIENTES DE ESPECIALIZACIÓN", &est.grp_coef)
        .map_err(|e| e.to_string())?;
    sheet
        .merge_range(4, 13, 4, 14, "RESULTADO Y CONCLUSIÓN", &est.grp_res)
        .map_err(|e| e.to_string())?;

    // Fila 5: Encabezados de columna
    let headers: [(&str, &Format); 15] = [
        ("CVEGEO", &est.hdr_id),
        ("Ubicación", &est.hdr_id),
        ("SCIAN", &est.hdr_id),
        ("Actividad del Sector", &est.hdr_id),
        ("SCIAN Padre", &est.hdr_id),
        ("Ts\n(Personal Sector)", &est.hdr_econ),
        ("Ti\n(Personal Padre)", &est.hdr_econ),
        ("Es\n(Unidades Sector)", &est.hdr_econ),
        ("Ei\n(Unidades Padre)", &est.hdr_econ),
        ("PTE Estimada\n(CAGR)", &est.hdr_demo),
        ("Ks\n(CULS)", &est.hdr_coef),
        ("Ki\n(CULI)", &est.hdr_coef),
        ("Kc\n(CC)", &est.hdr_coef),
        ("¿Es Clúster?", &est.hdr_res),
        ("Conclusión / Diagnóstico", &est.hdr_res),
    ];

    for (col, (texto, fmt)) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(5, col as u16, *texto, fmt)
            .map_err(|e| e.to_string())?;
    }

    let mut row: u32 = 6;
    let mut sum_ts = 0.0;
    let mut sum_ti = 0.0;
    let mut sum_es = 0.0;
    let mut sum_ei = 0.0;
    let mut count_si = 0usize;
    let mut count_validos = 0usize;

    if filas.is_empty() {
        sheet
            .merge_range(
                row,
                0,
                row,
                14,
                "No hay registros para exportar bajo los filtros seleccionados.",
                &est.aviso_vacio,
            )
            .map_err(|e| e.to_string())?;
    } else {
        for (idx, f) in filas.iter().enumerate() {
            let zebra = idx % 2 == 1;
            let fmt_txt = if zebra { &est.txt_id_zebra } else { &est.txt_id };
            let fmt_cod = if zebra {
                &est.txt_id_code_zebra
            } else {
                &est.txt_id_code
            };

            sheet.set_row_height(row, 20.0).map_err(|e| e.to_string())?;

            // Identificación
            sheet
                .write_string_with_format(row, 0, &f.cvegeo, fmt_cod)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row, 1, &f.nomgeo, fmt_txt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row, 2, &f.codigo_scian, fmt_cod)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row, 3, &f.descripcion_scian, fmt_txt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row, 4, &f.codigo_padre, fmt_cod)
                .map_err(|e| e.to_string())?;

            // Variables económicas
            sheet
                .write_number_with_format(row, 5, f.ts, &est.num_econ)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(row, 6, f.ti, &est.num_econ)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(row, 7, f.es, &est.num_econ)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(row, 8, f.ei, &est.num_econ)
                .map_err(|e| e.to_string())?;

            // PTE
            sheet
                .write_number_with_format(row, 9, f.pte.round(), &est.num_demo)
                .map_err(|e| e.to_string())?;

            // Coeficientes
            let fmt_ks = if f.cumple_cul && f.datos_completos {
                &est.num_coef_destacado
            } else {
                &est.num_coef
            };
            sheet
                .write_number_with_format(row, 10, f.ks, fmt_ks)
                .map_err(|e| e.to_string())?;
            sheet
                .write_number_with_format(row, 11, f.ki, &est.num_coef)
                .map_err(|e| e.to_string())?;

            if f.datos_completos {
                let fmt_kc = if f.es_cluster {
                    &est.res_cluster_si
                } else if f.cumple_kc {
                    &est.num_coef_destacado
                } else {
                    &est.num_coef
                };
                sheet
                    .write_number_with_format(row, 12, f.kc, fmt_kc)
                    .map_err(|e| e.to_string())?;
            } else {
                sheet
                    .write_string_with_format(row, 12, "—", &est.res_alerta)
                    .map_err(|e| e.to_string())?;
            }

            // Resultado y conclusión resaltados
            if !f.datos_completos {
                let badge = if f.es_confidencial {
                    "Art. 38"
                } else {
                    "Incompleto"
                };
                sheet
                    .write_string_with_format(row, 13, badge, &est.res_alerta)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_string_with_format(row, 14, &f.observacion, &est.res_alerta_texto)
                    .map_err(|e| e.to_string())?;
            } else if f.es_cluster {
                count_validos += 1;
                count_si += 1;
                sheet
                    .write_string_with_format(row, 13, "Sí", &est.res_cluster_si)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_string_with_format(row, 14, &f.observacion, &est.res_cluster_si_texto)
                    .map_err(|e| e.to_string())?;
            } else {
                count_validos += 1;
                sheet
                    .write_string_with_format(row, 13, "No", &est.res_cluster_no)
                    .map_err(|e| e.to_string())?;
                sheet
                    .write_string_with_format(row, 14, &f.observacion, &est.res_cluster_no_texto)
                    .map_err(|e| e.to_string())?;
            }

            sum_ts += f.ts;
            sum_ti += f.ti;
            sum_es += f.es;
            sum_ei += f.ei;
            row += 1;
        }

        let ultima_fila_datos = row - 1;
        sheet
            .autofilter(5, 0, ultima_fila_datos, 14)
            .map_err(|e| e.to_string())?;

        // Fila final de totales y resumen conclusivo
        sheet.set_row_height(row, 24.0).map_err(|e| e.to_string())?;
        sheet
            .merge_range(
                row,
                0,
                row,
                4,
                &format!("  TOTALES / CONCLUSIÓN ({} registros)", filas.len()),
                &est.tot_label,
            )
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(row, 5, sum_ts, &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(row, 6, sum_ti, &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(row, 7, sum_es, &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(row, 8, sum_ei, &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(row, 9, "—", &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(row, 10, "—", &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(row, 11, "—", &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(row, 12, "—", &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(row, 13, &format!("{} Sí", count_si), &est.tot_destacado)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(
                row,
                14,
                &format!(
                    "{} clúster(es) confirmados de {} válidos",
                    count_si, count_validos
                ),
                &est.tot_destacado,
            )
            .map_err(|e| e.to_string())?;
    }

    sheet.set_freeze_panes(6, 2).map_err(|e| e.to_string())?;

    let anchos = [
        11.0, 26.0, 10.0, 34.0, 11.0, 14.0, 14.0, 13.0, 13.0, 16.0, 12.0, 12.0, 14.0, 14.0, 38.0,
    ];
    for (c, w) in anchos.iter().enumerate() {
        sheet
            .set_column_width(c as u16, *w)
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

fn escribir_hoja_cagr(
    sheet: &mut Worksheet,
    res: &ResultadoAnalisisCAGR,
    filas: &[FilaPoblacionCAGR],
    est: &PaletaEstilos,
) -> Result<(), String> {
    sheet
        .set_name("Extrapolacion_CAGR")
        .map_err(|e| e.to_string())?;

    sheet.set_row_height(0, 28.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(1, 20.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(2, 19.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(3, 8.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(4, 22.0).map_err(|e| e.to_string())?;
    sheet.set_row_height(5, 28.0).map_err(|e| e.to_string())?;

    sheet
        .merge_range(
            0,
            0,
            0,
            11,
            "  SENA-CENSAL • EXTRAPOLACIÓN GEOMÉTRICA DE POBLACIÓN (CAGR)",
            &est.titulo,
        )
        .map_err(|e| e.to_string())?;

    sheet
        .merge_range(
            1,
            0,
            1,
            11,
            &format!(
                "  Sincronización al año {} (Censo Económico {}) | Base: {}",
                res.anio_demografico, res.periodo_economico, res.indicador_cpv_label
            ),
            &est.subtitulo,
        )
        .map_err(|e| e.to_string())?;

    sheet
        .merge_range(
            2,
            0,
            2,
            11,
            "  Fórmula CAGR: r = (P₂ / P₁)^(1 / (t₂ - t₁)) - 1  •  Población Estimada = P₁ × (1 + r)^(t_obj - t₁)  •  t₁ y t₂ = 2 censos CPV más próximos",
            &est.formula,
        )
        .map_err(|e| e.to_string())?;

    // Fila 4: Grupos estilizados por tipo
    sheet
        .merge_range(4, 0, 4, 2, "IDENTIFICACIÓN GEOGRÁFICA", &est.grp_id)
        .map_err(|e| e.to_string())?;
    sheet
        .merge_range(4, 3, 4, 6, "CENSOS BASE CPV", &est.grp_econ)
        .map_err(|e| e.to_string())?;
    sheet
        .write_string_with_format(4, 7, "CRECIMIENTO", &est.grp_coef)
        .map_err(|e| e.to_string())?;
    sheet
        .merge_range(
            4,
            8,
            4,
            11,
            "RESULTADO SINCRONIZADO Y CONCLUSIÓN",
            &est.grp_res,
        )
        .map_err(|e| e.to_string())?;

    // Fila 5: Columnas
    let headers: [(&str, &Format); 12] = [
        ("CVEGEO", &est.hdr_id),
        ("Región", &est.hdr_id),
        ("Ámbito", &est.hdr_id),
        ("Censo 1\n(t₁)", &est.hdr_econ),
        ("Población 1\n(P₁)", &est.hdr_econ),
        ("Censo 2\n(t₂)", &est.hdr_econ),
        ("Población 2\n(P₂)", &est.hdr_econ),
        ("CAGR Anual\n(%)", &est.hdr_coef),
        ("Año\nObjetivo", &est.hdr_res),
        ("Población Estimada\n(PTE)", &est.hdr_res),
        ("Método Aplicado", &est.hdr_res),
        ("Estatus / Conclusión", &est.hdr_res),
    ];

    for (col, (texto, fmt)) in headers.iter().enumerate() {
        sheet
            .write_string_with_format(5, col as u16, *texto, fmt)
            .map_err(|e| e.to_string())?;
    }

    let mut row: u32 = 6;
    let mut sum_p1 = 0.0;
    let mut sum_p2 = 0.0;
    let mut sum_est = 0.0;
    let mut sum_cagr = 0.0;
    let mut count_sync = 0usize;

    if filas.is_empty() {
        sheet
            .merge_range(
                row,
                0,
                row,
                11,
                "No hay regiones para exportar en la tabla de extrapolación CAGR.",
                &est.aviso_vacio,
            )
            .map_err(|e| e.to_string())?;
    } else {
        for (idx, r) in filas.iter().enumerate() {
            let zebra = idx % 2 == 1;
            let fmt_txt = if zebra { &est.txt_id_zebra } else { &est.txt_id };
            let fmt_cod = if zebra {
                &est.txt_id_code_zebra
            } else {
                &est.txt_id_code
            };
            let sincronizado = r.estatus == "Sincronizado";

            sheet.set_row_height(row, 20.0).map_err(|e| e.to_string())?;

            // Identificación
            sheet
                .write_string_with_format(row, 0, &r.cvegeo, fmt_cod)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row, 1, &r.nomgeo, fmt_txt)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(
                    row,
                    2,
                    if r.es_estatal { "Estatal" } else { "Municipal" },
                    fmt_cod,
                )
                .map_err(|e| e.to_string())?;

            // Censos base
            if r.anio_censo_1 > 0 {
                sheet
                    .write_number_with_format(row, 3, r.anio_censo_1 as f64, &est.anio_centro)
                    .map_err(|e| e.to_string())?;
            } else {
                sheet
                    .write_string_with_format(row, 3, "—", &est.anio_centro)
                    .map_err(|e| e.to_string())?;
            }
            sheet
                .write_number_with_format(row, 4, r.poblacion_1.round(), &est.num_econ)
                .map_err(|e| e.to_string())?;

            if r.anio_censo_2 > 0 {
                sheet
                    .write_number_with_format(row, 5, r.anio_censo_2 as f64, &est.anio_centro)
                    .map_err(|e| e.to_string())?;
            } else {
                sheet
                    .write_string_with_format(row, 5, "—", &est.anio_centro)
                    .map_err(|e| e.to_string())?;
            }
            sheet
                .write_number_with_format(row, 6, r.poblacion_2.round(), &est.num_econ)
                .map_err(|e| e.to_string())?;

            // CAGR anual
            let fmt_cagr = if r.cagr_anual_pct > 0.0001 {
                &est.pct_pos
            } else if r.cagr_anual_pct < -0.0001 {
                &est.pct_neg
            } else {
                &est.pct_cero
            };
            sheet
                .write_number_with_format(row, 7, r.cagr_anual_pct / 100.0, fmt_cagr)
                .map_err(|e| e.to_string())?;

            // Resultados y conclusión resaltados
            let fmt_anio_obj = if sincronizado {
                &est.res_cluster_si
            } else {
                &est.res_alerta
            };
            sheet
                .write_number_with_format(row, 8, r.periodo_objetivo as f64, fmt_anio_obj)
                .map_err(|e| e.to_string())?;

            let fmt_pob_est = if sincronizado {
                &est.res_poblacion_destacada
            } else {
                &est.res_alerta
            };
            sheet
                .write_number_with_format(row, 9, r.poblacion_estimada.round(), fmt_pob_est)
                .map_err(|e| e.to_string())?;

            let fmt_concl = if sincronizado {
                &est.res_cluster_si_texto
            } else {
                &est.res_alerta_texto
            };
            sheet
                .write_string_with_format(row, 10, &r.metodo, fmt_concl)
                .map_err(|e| e.to_string())?;
            sheet
                .write_string_with_format(row, 11, &r.estatus, fmt_concl)
                .map_err(|e| e.to_string())?;

            sum_p1 += r.poblacion_1;
            sum_p2 += r.poblacion_2;
            sum_est += r.poblacion_estimada;
            if sincronizado {
                sum_cagr += r.cagr_anual_pct;
                count_sync += 1;
            }
            row += 1;
        }

        let ultima_fila_datos = row - 1;
        sheet
            .autofilter(5, 0, ultima_fila_datos, 11)
            .map_err(|e| e.to_string())?;

        // Fila final de totales
        let prom_cagr = if count_sync > 0 {
            (sum_cagr / count_sync as f64) / 100.0
        } else {
            0.0
        };

        sheet.set_row_height(row, 24.0).map_err(|e| e.to_string())?;
        sheet
            .merge_range(
                row,
                0,
                row,
                2,
                &format!("  TOTALES ({} regiones)", filas.len()),
                &est.tot_label,
            )
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(row, 3, "—", &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(row, 4, sum_p1.round(), &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_string_with_format(row, 5, "—", &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(row, 6, sum_p2.round(), &est.tot_num)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(row, 7, prom_cagr, &est.tot_pct)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(row, 8, res.anio_demografico as f64, &est.tot_destacado)
            .map_err(|e| e.to_string())?;
        sheet
            .write_number_with_format(row, 9, sum_est.round(), &est.tot_destacado)
            .map_err(|e| e.to_string())?;
        sheet
            .merge_range(
                row,
                10,
                row,
                11,
                &format!("{} de {} sincronizadas", count_sync, filas.len()),
                &est.tot_destacado,
            )
            .map_err(|e| e.to_string())?;
    }

    sheet.set_freeze_panes(6, 2).map_err(|e| e.to_string())?;

    let anchos = [
        11.0, 28.0, 12.0, 12.0, 16.0, 12.0, 16.0, 14.0, 13.0, 20.0, 26.0, 24.0,
    ];
    for (c, w) in anchos.iter().enumerate() {
        sheet
            .set_column_width(c as u16, *w)
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}

/// Genera un libro Excel (.xlsx) estilizado para el análisis de clústeres, la extrapolación CAGR
/// o un reporte completo con resumen ejecutivo + ambas hojas.
pub fn generar_excel_analisis(
    carpeta_destino: &PathBuf,
    sol: &SolicitudExportarAnalisisExcel,
) -> Result<RespuestaExportacionExcel, String> {
    fs::create_dir_all(carpeta_destino)
        .map_err(|e| format!("No se pudo crear carpeta de exportación: {}", e))?;

    let res = &sol.resultado;
    let tipo = sol.tipo_exportacion.trim().to_uppercase();

    let filas_clusters_filtradas: Vec<&FilaEspecializacionCluster> = res
        .filas_clusters
        .iter()
        .filter(|f| {
            if sol.solo_clusters_positivos && !f.es_cluster {
                return false;
            }
            if sol.descartar_incompletos && !f.datos_completos {
                return false;
            }
            true
        })
        .collect();

    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let prefijo = match tipo.as_str() {
        "CLUSTERS" => format!("SENA_Clusters_CE{}_{}", res.periodo_economico, ts),
        "CAGR" => format!("SENA_Extrapolacion_CAGR_{}_{}", res.anio_demografico, ts),
        _ => format!("SENA_Reporte_Completo_CE{}_{}", res.periodo_economico, ts),
    };
    let nombre_archivo = format!("{}.xlsx", prefijo);
    let ruta_archivo = carpeta_destino.join(&nombre_archivo);

    let mut workbook = Workbook::new();
    let estilos = PaletaEstilos::crear();
    let mut hojas_creadas = Vec::new();
    let mut filas_exportadas = 0usize;

    match tipo.as_str() {
        "CLUSTERS" => {
            let sheet = workbook.add_worksheet();
            escribir_hoja_clusters(sheet, res, &filas_clusters_filtradas, &estilos)?;
            hojas_creadas.push("Especializacion_Clusters".to_string());
            filas_exportadas = filas_clusters_filtradas.len();
        }
        "CAGR" => {
            let sheet = workbook.add_worksheet();
            escribir_hoja_cagr(sheet, res, &res.filas_cagr, &estilos)?;
            hojas_creadas.push("Extrapolacion_CAGR".to_string());
            filas_exportadas = res.filas_cagr.len();
        }
        _ => {
            let sheet_res = workbook.add_worksheet();
            escribir_hoja_resumen(sheet_res, res, &filas_clusters_filtradas, &estilos)?;
            hojas_creadas.push("Resumen_Ejecutivo".to_string());

            let sheet_cl = workbook.add_worksheet();
            escribir_hoja_clusters(sheet_cl, res, &filas_clusters_filtradas, &estilos)?;
            hojas_creadas.push("Especializacion_Clusters".to_string());

            let sheet_cagr = workbook.add_worksheet();
            escribir_hoja_cagr(sheet_cagr, res, &res.filas_cagr, &estilos)?;
            hojas_creadas.push("Extrapolacion_CAGR".to_string());

            filas_exportadas = filas_clusters_filtradas.len() + res.filas_cagr.len();
        }
    }

    workbook
        .save(&ruta_archivo)
        .map_err(|e| format!("Error guardando archivo Excel (.xlsx): {}", e))?;

    Ok(RespuestaExportacionExcel {
        ruta_archivo: ruta_archivo.to_string_lossy().to_string(),
        nombre_archivo,
        hojas_creadas,
        filas_exportadas,
    })
}