import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RegistroBancoAnalisis, SolicitudGraficoEstudio } from "../types";
import { CheckCircleIcon, DownloadIcon, RefreshIcon } from "./Icons";

interface Props {
  solicitudInicial?: SolicitudGraficoEstudio | null;
  onSolicitudConsumida?: () => void;
}

interface FilaPoblacionCAGR {
  cvegeo: string;
  cve_ent: string;
  nomgeo: string;
  es_estatal: boolean;
  cagr_anual_pct: number;
  periodo_objetivo: number;
  poblacion_estimada: number;
  estatus: string;
}

interface FilaEspecializacionCluster {
  cvegeo: string;
  cve_ent: string;
  nomgeo: string;
  es_estatal: boolean;
  codigo_scian: string;
  descripcion_scian: string;
  codigo_padre: string;
  periodo_economico: number;
  anio_demografico: number;
  ts: number;
  ti: number;
  es: number;
  ei: number;
  pte: number;
  ks: number;
  ki: number;
  kc: number;
  cumple_kc: boolean;
  cumple_cul: boolean;
  es_cluster: boolean;
  es_confidencial: boolean;
  datos_completos: boolean;
}

interface ResultadoAnalisisCAGR {
  periodo_economico: number;
  anio_demografico: number;
  indicador_cpv_label: string;
  modo_padre_label: string;
  modo_pte_label: string;
  filas_cagr: FilaPoblacionCAGR[];
  filas_clusters: FilaEspecializacionCluster[];
}

interface SerieCargada {
  estudio: RegistroBancoAnalisis;
  etiquetaPeriodo: string;
  resultado: ResultadoAnalisisCAGR;
}

interface RespuestaGuardarImagen {
  ruta_archivo: string;
  nombre_archivo: string;
  tamano_kb: number;
}

type TipoGrafico = "BARRAS_H" | "BARRAS_V" | "LINEAS" | "DISPERSION";
type MetricaGrafico = "kc" | "ks" | "ki" | "ts" | "es" | "pte" | "cagr";
type TemaGrafico = "CLARO" | "OSCURO";
type ResolucionKey = "HD" | "300DPI" | "4K";

const RESOLUCIONES: Record<
  ResolucionKey,
  { label: string; w: number; h: number }
> = {
  HD: { label: "Full HD (1920 × 1080)", w: 1920, h: 1080 },
  "300DPI": { label: "Académico 300 DPI (3000 × 1800)", w: 3000, h: 1800 },
  "4K": { label: "Ultra HD 4K (3840 × 2160)", w: 3840, h: 2160 },
};

const METRICAS: { id: MetricaGrafico; label: string; corto: string }[] = [
  { id: "kc", label: "Kc — Coeficiente de Clúster (CC)", corto: "Kc (CC)" },
  { id: "ks", label: "Ks — Densidad Sectorial (CULS = Ts/Es)", corto: "Ks" },
  { id: "ki", label: "Ki — Densidad Padre (CULI = Ti/Ei)", corto: "Ki" },
  { id: "ts", label: "Ts — Personal Ocupado del Sector", corto: "Ts (PO)" },
  { id: "es", label: "Es — Unidades Económicas", corto: "Es (UE)" },
  { id: "pte", label: "PTE — Población Sincronizada (CAGR)", corto: "PTE" },
  { id: "cagr", label: "CAGR Anual (%) — Crecimiento", corto: "CAGR %" },
];

const PALETA_SERIES_CLARO = [
  "#059669", // esmeralda
  "#2563EB", // azul
  "#D97706", // ámbar
  "#7C3AED", // violeta
  "#DC2626", // rojo
  "#0891B2", // cian
];

const PALETA_SERIES_OSCURO = [
  "#34D399",
  "#60A5FA",
  "#FBBF24",
  "#A78BFA",
  "#F87171",
  "#22D3EE",
];

function formatearNumero(val: number, metrica: MetricaGrafico): string {
  if (!Number.isFinite(val)) return "0";
  if (metrica === "cagr") return `${val >= 0 ? "+" : ""}${val.toFixed(2)}%`;
  if (metrica === "kc" || metrica === "ks" || metrica === "ki") {
    return val >= 100
      ? val.toLocaleString("es-MX", { maximumFractionDigits: 1 })
      : val.toLocaleString("es-MX", {
          minimumFractionDigits: 2,
          maximumFractionDigits: 2,
        });
  }
  return Math.round(val).toLocaleString("es-MX");
}

function limpiarNombreRegion(nombre: string, quitarSufijo: boolean): string {
  if (!quitarSufijo) return nombre;
  return nombre.replace(/\s*\(Total Estatal\)\s*/gi, "").trim();
}

export default function GraficosModule({
  solicitudInicial = null,
  onSolicitudConsumida,
}: Props) {
  const [estudios, setEstudios] = useState<RegistroBancoAnalisis[]>([]);
  const [estudiosSelIds, setEstudiosSelIds] = useState<number[]>([]);
  const [seriesCargadas, setSeriesCargadas] = useState<SerieCargada[]>([]);
  const [cargando, setCargando] = useState(false);
  const [descargandoFaltantes, setDescargandoFaltantes] = useState(false);
  const [errorMsg, setErrorMsg] = useState("");
  const [avisoDatos, setAvisoDatos] = useState("");

  // Controles de datos y regiones
  const [scianActivo, setScianActivo] = useState<string>("");
  const [regionesVisiblesIds, setRegionesVisiblesIds] = useState<string[]>([]);
  const [aliasRegiones, setAliasRegiones] = useState<Record<string, string>>(
    {}
  );
  const [busquedaRegion, setBusquedaRegion] = useState("");
  const [soloClustersSi, setSoloClustersSi] = useState(false);

  // Controles visuales de la gráfica
  const [tipoGrafico, setTipoGrafico] = useState<TipoGrafico>("BARRAS_H");
  const [metrica, setMetrica] = useState<MetricaGrafico>("kc");
  const [tema, setTema] = useState<TemaGrafico>("CLARO");
  const [resolucion, setResolucion] = useState<ResolucionKey>("300DPI");
  const [escalaLog, setEscalaLog] = useState(false);
  const [mostrarValores, setMostrarValores] = useState(true);
  const [mostrarUmbral, setMostrarUmbral] = useState(true);
  const [limpiarSufijoEstatal, setLimpiarSufijoEstatal] = useState(true);
  const [orden, setOrden] = useState<"DESC" | "ASC" | "ALPHA">("DESC");
  const [tituloCustom, setTituloCustom] = useState("");
  const [subtituloCustom, setSubtituloCustom] = useState("");

  // Exportación
  const [exportando, setExportando] = useState(false);
  const [ultimaImagen, setUltimaImagen] =
    useState<RespuestaGuardarImagen | null>(null);

  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  async function cargarListaBanco() {
    try {
      const lista = await invoke<RegistroBancoAnalisis[]>(
        "listar_banco_analisis"
      );
      setEstudios(lista);
      return lista;
    } catch (e) {
      setErrorMsg(String(e));
      return [];
    }
  }

  useEffect(() => {
    cargarListaBanco().then((lista) => {
      if (solicitudInicial && solicitudInicial.estudioIds.length > 0) {
        setEstudiosSelIds(solicitudInicial.estudioIds);
        cargarDatosEstudios(solicitudInicial.estudioIds, lista);
        onSolicitudConsumida?.();
      } else if (lista.length > 0 && estudiosSelIds.length === 0) {
        const primero = lista[0];
        const ids = primero.serie_id
          ? lista
              .filter((e) => e.serie_id === primero.serie_id)
              .map((e) => e.id)
          : [primero.id];
        setEstudiosSelIds(ids);
        cargarDatosEstudios(ids, lista);
      }
    });
  }, [solicitudInicial?.nonce]);

  async function cargarDatosEstudios(
    ids: number[],
    listaBase?: RegistroBancoAnalisis[]
  ) {
    const catalogo = listaBase || estudios;
    const seleccionados = catalogo
      .filter((e) => ids.includes(e.id))
      .sort(
        (a, b) =>
          a.configuracion.periodo_economico - b.configuracion.periodo_economico
      );

    if (seleccionados.length === 0) {
      setSeriesCargadas([]);
      return;
    }

    setCargando(true);
    setErrorMsg("");
    setAvisoDatos("");

    try {
      const cargadas: SerieCargada[] = [];
      let sinDatosCount = 0;

      for (const est of seleccionados) {
        const cfg = est.configuracion;
        const res = await invoke<ResultadoAnalisisCAGR>(
          "ejecutar_analisis_cagr",
          {
            solicitud: {
              cvegeos: cfg.cvegeos,
              codigos_scian: cfg.codigos_scian,
              periodo_economico: cfg.periodo_economico,
              indicador_cpv: cfg.indicador_cpv,
              usar_anio_fiscal: cfg.usar_anio_fiscal,
              modo_padre_scian: cfg.modo_padre_scian,
              modo_pte: cfg.modo_pte,
            },
          }
        );

        if (
          res.filas_clusters.filter((f) => f.datos_completos).length === 0 &&
          res.filas_cagr.filter((f) => f.poblacion_estimada > 0).length === 0
        ) {
          sinDatosCount += 1;
        }

        const etiq = cfg.usar_anio_fiscal
          ? `${res.anio_demografico} (CE ${res.periodo_economico})`
          : `CE ${res.periodo_economico}`;

        cargadas.push({
          estudio: est,
          etiquetaPeriodo: etiq,
          resultado: res,
        });
      }

      setSeriesCargadas(cargadas);

      // Seleccionar industria SCIAN inicial
      const cods = new Set<string>();
      for (const s of cargadas) {
        for (const f of s.resultado.filas_clusters) cods.add(f.codigo_scian);
      }
      const listaCods = Array.from(cods).sort();
      setScianActivo((prev) =>
        prev && cods.has(prev) ? prev : listaCods[0] || ""
      );

      // Inicializar todas las regiones presentes
      const mapaReg = new Map<string, string>();
      for (const s of cargadas) {
        for (const f of s.resultado.filas_cagr) {
          mapaReg.set(f.cvegeo, f.nomgeo);
        }
      }
      setRegionesVisiblesIds(Array.from(mapaReg.keys()));

      if (sinDatosCount > 0) {
        setAvisoDatos(
          `${sinDatosCount} periodo(s) seleccionado(s) no tienen todos sus datos CPV/SAIC descargados en SQLite todavía. Puedes descargarlos con un clic abajo.`
        );
      }
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setCargando(false);
    }
  }

  async function handleDescargarDatosFaltantes() {
    if (estudiosSelIds.length === 0) return;
    setDescargandoFaltantes(true);
    setErrorMsg("");
    try {
      for (const id of estudiosSelIds) {
        await invoke("preparar_datos_banco_analisis", {
          id,
          forzarRedescarga: false,
        });
      }
      await cargarDatosEstudios(estudiosSelIds);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setDescargandoFaltantes(false);
    }
  }

  function handleElegirEstudioPrincipal(id: number) {
    const est = estudios.find((e) => e.id === id);
    if (!est) return;
    const ids = est.serie_id
      ? estudios.filter((e) => e.serie_id === est.serie_id).map((e) => e.id)
      : [est.id];
    setEstudiosSelIds(ids);
    cargarDatosEstudios(ids);
  }

  function toggleEstudioEnGrafico(id: number) {
    const next = estudiosSelIds.includes(id)
      ? estudiosSelIds.filter((x) => x !== id)
      : [...estudiosSelIds, id];
    setEstudiosSelIds(next);
    if (next.length > 0) {
      cargarDatosEstudios(next);
    } else {
      setSeriesCargadas([]);
    }
  }

  // Opciones SCIAN disponibles en las series cargadas
  const industriasDisponibles = useMemo(() => {
    const mapa = new Map<string, string>();
    for (const s of seriesCargadas) {
      for (const f of s.resultado.filas_clusters) {
        if (!mapa.has(f.codigo_scian)) {
          mapa.set(f.codigo_scian, f.descripcion_scian);
        }
      }
    }
    return Array.from(mapa.entries()).sort((a, b) => a[0].localeCompare(b[0]));
  }, [seriesCargadas]);

  // Catálogo unificado de regiones presentes en las series cargadas
  const todasLasRegiones = useMemo(() => {
    const mapa = new Map<
      string,
      { cvegeo: string; nomgeo: string; esClusterAlgunPeriodo: boolean; maxVal: number }
    >();

    for (const s of seriesCargadas) {
      for (const c of s.resultado.filas_cagr) {
        if (!mapa.has(c.cvegeo)) {
          mapa.set(c.cvegeo, {
            cvegeo: c.cvegeo,
            nomgeo: c.nomgeo,
            esClusterAlgunPeriodo: false,
            maxVal: 0,
          });
        }
      }
      for (const cl of s.resultado.filas_clusters) {
        if (scianActivo && cl.codigo_scian !== scianActivo) continue;
        const item = mapa.get(cl.cvegeo);
        if (item) {
          if (cl.es_cluster) item.esClusterAlgunPeriodo = true;
          const v =
            metrica === "kc"
              ? cl.kc
              : metrica === "ks"
                ? cl.ks
                : metrica === "ki"
                  ? cl.ki
                  : metrica === "ts"
                    ? cl.ts
                    : metrica === "es"
                      ? cl.es
                      : cl.pte;
          if (v > item.maxVal) item.maxVal = v;
        }
      }
    }
    return Array.from(mapa.values());
  }, [seriesCargadas, scianActivo, metrica]);

  // Datos estructurados listos para renderizar en Canvas
  const datosGrafico = useMemo(() => {
    const setVisibles = new Set(regionesVisiblesIds);

    const registros = todasLasRegiones
      .filter((reg) => {
        if (!setVisibles.has(reg.cvegeo)) return false;
        if (soloClustersSi && !reg.esClusterAlgunPeriodo) return false;
        return true;
      })
      .map((reg) => {
        const nombreBase = limpiarNombreRegion(
          reg.nomgeo,
          limpiarSufijoEstatal
        );
        const etiqueta = (aliasRegiones[reg.cvegeo] || "").trim() || nombreBase;

        const puntos = seriesCargadas.map((s) => {
          const filaCl = s.resultado.filas_clusters.find(
            (f) =>
              f.cvegeo === reg.cvegeo &&
              (!scianActivo || f.codigo_scian === scianActivo)
          );
          const filaCagr = s.resultado.filas_cagr.find(
            (f) => f.cvegeo === reg.cvegeo
          );

          let valor = 0;
          if (metrica === "cagr") {
            valor = filaCagr?.cagr_anual_pct ?? 0;
          } else if (metrica === "pte") {
            valor = filaCagr?.poblacion_estimada ?? filaCl?.pte ?? 0;
          } else if (filaCl) {
            valor =
              metrica === "kc"
                ? filaCl.kc
                : metrica === "ks"
                  ? filaCl.ks
                  : metrica === "ki"
                    ? filaCl.ki
                    : metrica === "ts"
                      ? filaCl.ts
                      : filaCl.es;
          }

          return {
            valor,
            esCluster: filaCl?.es_cluster ?? false,
            datosCompletos:
              metrica === "cagr" || metrica === "pte"
                ? (filaCagr?.poblacion_estimada ?? 0) > 0
                : (filaCl?.datos_completos ?? false),
            ks: filaCl?.ks ?? 0,
            ki: filaCl?.ki ?? 0,
            ts: filaCl?.ts ?? 0,
            kc: filaCl?.kc ?? 0,
          };
        });

        const ultimoValor = puntos[puntos.length - 1]?.valor ?? 0;
        const maxValor = Math.max(...puntos.map((p) => p.valor), 0);

        return {
          cvegeo: reg.cvegeo,
          etiqueta,
          puntos,
          ultimoValor,
          maxValor,
        };
      });

    registros.sort((a, b) => {
      if (orden === "ALPHA") return a.etiqueta.localeCompare(b.etiqueta, "es");
      if (orden === "ASC") return a.ultimoValor - b.ultimoValor;
      return b.ultimoValor - a.ultimoValor;
    });

    return registros;
  }, [
    todasLasRegiones,
    regionesVisiblesIds,
    soloClustersSi,
    aliasRegiones,
    limpiarSufijoEstatal,
    seriesCargadas,
    scianActivo,
    metrica,
    orden,
  ]);

  const metricaMeta =
    METRICAS.find((m) => m.id === metrica) || METRICAS[0];

  const tituloEfectivo = useMemo(() => {
    if (tituloCustom.trim()) return tituloCustom.trim();
    const baseEst = seriesCargadas[0]?.estudio.nombre || "Análisis Regional";
    if (tipoGrafico === "DISPERSION") {
      return `Matriz de Especialización y Clústeres (Ki vs Ks) — ${baseEst}`;
    }
    return `${metricaMeta.label} — ${baseEst}`;
  }, [tituloCustom, seriesCargadas, tipoGrafico, metricaMeta]);

  const subtituloEfectivo = useMemo(() => {
    if (subtituloCustom.trim()) return subtituloCustom.trim();
    const descInd =
      industriasDisponibles.find(([c]) => c === scianActivo)?.[1] || "";
    const periodosTxt = seriesCargadas
      .map((s) => s.etiquetaPeriodo)
      .join("  vs  ");
    const parteInd = scianActivo
      ? `SCIAN ${scianActivo}${descInd ? ` (${descInd})` : ""}`
      : "";
    return [parteInd, periodosTxt].filter(Boolean).join("  •  ");
  }, [subtituloCustom, industriasDisponibles, scianActivo, seriesCargadas]);

  // =========================================================================
  // MOTOR DE RENDERIZADO CANVAS EN ALTA RESOLUCIÓN
  // =========================================================================
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const { w: W, h: H } = RESOLUCIONES[resolucion];
    canvas.width = W;
    canvas.height = H;

    const s = W / 1920; // Factor de escala proporcional (1.0 en HD, 1.56 en 300DPI, 2.0 en 4K)
    const claro = tema === "CLARO";
    const bg = claro ? "#FFFFFF" : "#0B0F17";
    const panelBg = claro ? "#F8FAFC" : "#111726";
    const txtPrimary = claro ? "#0F172A" : "#F8FAFC";
    const txtSecondary = claro ? "#475569" : "#94A3B8";
    const gridColor = claro ? "#E2E8F0" : "#1E293B";
    const axisColor = claro ? "#64748B" : "#475569";
    const paleta = claro ? PALETA_SERIES_CLARO : PALETA_SERIES_OSCURO;

    // Fondo
    ctx.fillStyle = bg;
    ctx.fillRect(0, 0, W, H);

    // Barra superior de acento
    ctx.fillStyle = claro ? "#047857" : "#10B981";
    ctx.fillRect(0, 0, W, Math.round(10 * s));

    // Título y subtítulo
    const padX = Math.round(90 * s);
    ctx.fillStyle = txtPrimary;
    ctx.font = `700 ${Math.round(36 * s)}px "Segoe UI", Calibri, sans-serif`;
    ctx.textAlign = "left";
    ctx.textBaseline = "top";
    ctx.fillText(tituloEfectivo, padX, Math.round(38 * s), W - padX * 2);

    ctx.fillStyle = txtSecondary;
    ctx.font = `400 ${Math.round(21 * s)}px "Segoe UI", Calibri, sans-serif`;
    ctx.fillText(subtituloEfectivo, padX, Math.round(86 * s), W - padX * 2);

    // Pie de fuente
    ctx.fillStyle = txtSecondary;
    ctx.font = `italic ${Math.round(16 * s)}px "Segoe UI", Calibri, sans-serif`;
    ctx.textBaseline = "bottom";
    ctx.fillText(
      `Fuente: Elaboración propia en SENA-Censal con microdatos SAIC y CPV del INEGI • ${datosGrafico.length} región(es) mostradas.`,
      padX,
      H - Math.round(24 * s)
    );

    if (seriesCargadas.length === 0 || datosGrafico.length === 0) {
      ctx.fillStyle = txtSecondary;
      ctx.font = `600 ${Math.round(28 * s)}px "Segoe UI", Calibri, sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText(
        "Selecciona un estudio del Banco y al menos una región para generar el gráfico.",
        W / 2,
        H / 2
      );
      return;
    }

    // Leyenda de periodos (arriba derecha)
    const legendY = Math.round(136 * s);
    let legendX = padX;
    ctx.font = `600 ${Math.round(18 * s)}px "Segoe UI", Calibri, sans-serif`;
    ctx.textAlign = "left";
    ctx.textBaseline = "middle";

    if (tipoGrafico === "DISPERSION") {
      const itemsLey = [
        { label: "Clúster positivo (Kc > 1 y Ks > Ki)", color: "#059669" },
        { label: "No clúster", color: claro ? "#94A3B8" : "#64748B" },
        { label: "Tamaño de burbuja = Ts (Personal Ocupado)", color: "#2563EB" },
      ];
      for (const it of itemsLey) {
        ctx.fillStyle = it.color;
        ctx.beginPath();
        ctx.arc(legendX + 8 * s, legendY, 7 * s, 0, Math.PI * 2);
        ctx.fill();
        ctx.fillStyle = txtPrimary;
        ctx.fillText(it.label, legendX + 22 * s, legendY);
        legendX += ctx.measureText(it.label).width + 52 * s;
      }
    } else {
      seriesCargadas.forEach((ser, idx) => {
        const col = paleta[idx % paleta.length];
        ctx.fillStyle = col;
        ctx.fillRect(legendX, legendY - 8 * s, 18 * s, 16 * s);
        ctx.fillStyle = txtPrimary;
        ctx.fillText(ser.etiquetaPeriodo, legendX + 26 * s, legendY);
        legendX += ctx.measureText(ser.etiquetaPeriodo).width + 54 * s;
      });
    }

    // Área de trazado
    const plotTop = Math.round(176 * s);
    const plotBottom =
      H - Math.round((tipoGrafico === "BARRAS_V" ? 185 : 105) * s);
    const plotLeft =
      tipoGrafico === "BARRAS_H" ? Math.round(330 * s) : Math.round(145 * s);
    const plotRight = W - Math.round(95 * s);
    const plotW = Math.max(100, plotRight - plotLeft);
    const plotH = Math.max(100, plotBottom - plotTop);

    // Fondo sutil del área de gráfica
    ctx.fillStyle = panelBg;
    ctx.fillRect(plotLeft, plotTop, plotW, plotH);

    // Helper de transformación lineal o logarítmica
    const allVals = datosGrafico.flatMap((d) => d.puntos.map((p) => p.valor));
    const rawMin = Math.min(0, ...allVals);
    const rawMax = Math.max(1, ...allVals);
    const usarLog = escalaLog && rawMin >= 0 && metrica !== "cagr";

    const mapVal = (v: number): number => {
      if (usarLog) {
        const lv = v > 0 ? Math.log10(v + 1) : 0;
        const lmax = Math.log10(rawMax * 1.15 + 1);
        return lmax > 0 ? lv / lmax : 0;
      }
      const span = rawMax * 1.12 - rawMin;
      return span > 0 ? (v - rawMin) / span : 0;
    };

    // =========================================================================
    // TIPO 1: BARRAS HORIZONTALES COMPARATIVAS
    // =========================================================================
    if (tipoGrafico === "BARRAS_H") {
      const nTicks = 5;
      ctx.font = `500 ${Math.round(16 * s)}px "Segoe UI", Calibri, sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "top";

      for (let t = 0; t <= nTicks; t++) {
        const frac = t / nTicks;
        const x = plotLeft + frac * plotW;
        ctx.strokeStyle = gridColor;
        ctx.lineWidth = Math.max(1, 1.2 * s);
        ctx.beginPath();
        ctx.moveTo(x, plotTop);
        ctx.lineTo(x, plotBottom);
        ctx.stroke();

        const valTick = usarLog
          ? Math.pow(10, frac * Math.log10(rawMax * 1.15 + 1)) - 1
          : rawMin + frac * (rawMax * 1.12 - rawMin);
        ctx.fillStyle = txtSecondary;
        ctx.fillText(
          formatearNumero(valTick, metrica),
          x,
          plotBottom + Math.round(10 * s)
        );
      }

      // Línea de umbral Kc = 1
      if (mostrarUmbral && metrica === "kc") {
        const xUmbral = plotLeft + mapVal(1) * plotW;
        ctx.save();
        ctx.strokeStyle = "#EF4444";
        ctx.lineWidth = 2 * s;
        ctx.setLineDash([8 * s, 6 * s]);
        ctx.beginPath();
        ctx.moveTo(xUmbral, plotTop);
        ctx.lineTo(xUmbral, plotBottom);
        ctx.stroke();
        ctx.fillStyle = "#EF4444";
        ctx.font = `700 ${Math.round(14 * s)}px "Segoe UI", sans-serif`;
        ctx.textAlign = "left";
        ctx.textBaseline = "bottom";
        ctx.fillText("Umbral Kc = 1", xUmbral + 6 * s, plotTop - 4 * s);
        ctx.restore();
      }

      const nRegs = datosGrafico.length;
      const nSers = seriesCargadas.length;
      const groupH = plotH / nRegs;
      const barPad = Math.max(4 * s, groupH * 0.16);
      const barH = Math.max(4 * s, (groupH - barPad * 2) / nSers);
      const xZero = plotLeft + mapVal(0) * plotW;
      const fontLabel = Math.min(20 * s, Math.max(12 * s, groupH * 0.42));

      datosGrafico.forEach((reg, idx) => {
        const yGroup = plotTop + idx * groupH;

        // Etiqueta de región
        ctx.fillStyle = txtPrimary;
        ctx.font = `600 ${Math.round(fontLabel)}px "Segoe UI", Calibri, sans-serif`;
        ctx.textAlign = "right";
        ctx.textBaseline = "middle";
        ctx.fillText(
          reg.etiqueta,
          plotLeft - 14 * s,
          yGroup + groupH / 2,
          plotLeft - 36 * s
        );

        reg.puntos.forEach((pt, sIdx) => {
          const yBar = yGroup + barPad + sIdx * barH;
          const xVal = plotLeft + mapVal(pt.valor) * plotW;
          const bx = Math.min(xZero, xVal);
          const bw = Math.max(2 * s, Math.abs(xVal - xZero));

          ctx.fillStyle =
            nSers === 1 && metrica === "kc" && !pt.esCluster
              ? claro
                ? "#94A3B8"
                : "#475569"
              : paleta[sIdx % paleta.length];
          ctx.fillRect(bx, yBar, bw, Math.max(2 * s, barH - 2 * s));

          if (mostrarValores && barH >= 10 * s) {
            ctx.fillStyle = txtPrimary;
            ctx.font = `600 ${Math.round(Math.min(16 * s, barH * 0.78))}px "Segoe UI", monospace`;
            ctx.textAlign = pt.valor >= 0 ? "left" : "right";
            ctx.textBaseline = "middle";
            const txtVal = formatearNumero(pt.valor, metrica);
            ctx.fillText(
              txtVal,
              pt.valor >= 0 ? xVal + 8 * s : xVal - 8 * s,
              yBar + barH / 2
            );
          }
        });
      });

      // Ejes
      ctx.strokeStyle = axisColor;
      ctx.lineWidth = 2 * s;
      ctx.beginPath();
      ctx.moveTo(xZero, plotTop);
      ctx.lineTo(xZero, plotBottom);
      ctx.lineTo(plotRight, plotBottom);
      ctx.stroke();
    }

    // =========================================================================
    // TIPO 2: BARRAS VERTICALES AGRUPADAS
    // =========================================================================
    else if (tipoGrafico === "BARRAS_V") {
      const nTicks = 5;
      ctx.font = `500 ${Math.round(16 * s)}px "Segoe UI", Calibri, sans-serif`;
      ctx.textAlign = "right";
      ctx.textBaseline = "middle";

      for (let t = 0; t <= nTicks; t++) {
        const frac = t / nTicks;
        const y = plotBottom - frac * plotH;
        ctx.strokeStyle = gridColor;
        ctx.lineWidth = Math.max(1, 1.2 * s);
        ctx.beginPath();
        ctx.moveTo(plotLeft, y);
        ctx.lineTo(plotRight, y);
        ctx.stroke();

        const valTick = usarLog
          ? Math.pow(10, frac * Math.log10(rawMax * 1.15 + 1)) - 1
          : rawMin + frac * (rawMax * 1.12 - rawMin);
        ctx.fillStyle = txtSecondary;
        ctx.fillText(formatearNumero(valTick, metrica), plotLeft - 12 * s, y);
      }

      if (mostrarUmbral && metrica === "kc") {
        const yUmbral = plotBottom - mapVal(1) * plotH;
        ctx.save();
        ctx.strokeStyle = "#EF4444";
        ctx.lineWidth = 2 * s;
        ctx.setLineDash([8 * s, 6 * s]);
        ctx.beginPath();
        ctx.moveTo(plotLeft, yUmbral);
        ctx.lineTo(plotRight, yUmbral);
        ctx.stroke();
        ctx.fillStyle = "#EF4444";
        ctx.font = `700 ${Math.round(14 * s)}px "Segoe UI", sans-serif`;
        ctx.textAlign = "right";
        ctx.textBaseline = "bottom";
        ctx.fillText("Umbral Kc = 1", plotRight - 8 * s, yUmbral - 5 * s);
        ctx.restore();
      }

      const nRegs = datosGrafico.length;
      const nSers = seriesCargadas.length;
      const groupW = plotW / nRegs;
      const barPad = Math.max(6 * s, groupW * 0.14);
      const barW = Math.max(4 * s, (groupW - barPad * 2) / nSers);
      const yZero = plotBottom - mapVal(0) * plotH;

      datosGrafico.forEach((reg, idx) => {
        const xGroup = plotLeft + idx * groupW;

        reg.puntos.forEach((pt, sIdx) => {
          const xBar = xGroup + barPad + sIdx * barW;
          const yVal = plotBottom - mapVal(pt.valor) * plotH;
          const by = Math.min(yZero, yVal);
          const bh = Math.max(2 * s, Math.abs(yZero - yVal));

          ctx.fillStyle =
            nSers === 1 && metrica === "kc" && !pt.esCluster
              ? claro
                ? "#94A3B8"
                : "#475569"
              : paleta[sIdx % paleta.length];
          ctx.fillRect(xBar, by, Math.max(2 * s, barW - 2 * s), bh);

          if (mostrarValores && barW >= 18 * s) {
            ctx.fillStyle = txtPrimary;
            ctx.font = `600 ${Math.round(Math.min(15 * s, barW * 0.48))}px "Segoe UI", monospace`;
            ctx.textAlign = "center";
            ctx.textBaseline = pt.valor >= 0 ? "bottom" : "top";
            ctx.fillText(
              formatearNumero(pt.valor, metrica),
              xBar + barW / 2,
              pt.valor >= 0 ? yVal - 6 * s : yVal + 6 * s
            );
          }
        });

        // Etiqueta rotada abajo
        ctx.save();
        ctx.translate(xGroup + groupW / 2, plotBottom + 14 * s);
        ctx.rotate(-Math.PI / 5);
        ctx.fillStyle = txtPrimary;
        ctx.font = `600 ${Math.round(Math.min(18 * s, Math.max(12 * s, groupW * 0.25)))}px "Segoe UI", Calibri, sans-serif`;
        ctx.textAlign = "right";
        ctx.textBaseline = "middle";
        ctx.fillText(reg.etiqueta, 0, 0, 180 * s);
        ctx.restore();
      });

      ctx.strokeStyle = axisColor;
      ctx.lineWidth = 2 * s;
      ctx.beginPath();
      ctx.moveTo(plotLeft, plotTop);
      ctx.lineTo(plotLeft, yZero);
      ctx.lineTo(plotRight, yZero);
      ctx.stroke();
    }

    // =========================================================================
    // TIPO 3: EVOLUCIÓN LONGITUDINAL (LÍNEAS MULTI-PERIODO)
    // =========================================================================
    else if (tipoGrafico === "LINEAS") {
      const nTicks = 5;
      ctx.font = `500 ${Math.round(16 * s)}px "Segoe UI", Calibri, sans-serif`;
      ctx.textAlign = "right";
      ctx.textBaseline = "middle";

      for (let t = 0; t <= nTicks; t++) {
        const frac = t / nTicks;
        const y = plotBottom - frac * plotH;
        ctx.strokeStyle = gridColor;
        ctx.lineWidth = Math.max(1, 1.2 * s);
        ctx.beginPath();
        ctx.moveTo(plotLeft, y);
        ctx.lineTo(plotRight, y);
        ctx.stroke();

        const valTick = usarLog
          ? Math.pow(10, frac * Math.log10(rawMax * 1.15 + 1)) - 1
          : rawMin + frac * (rawMax * 1.12 - rawMin);
        ctx.fillStyle = txtSecondary;
        ctx.fillText(formatearNumero(valTick, metrica), plotLeft - 12 * s, y);
      }

      const nSers = seriesCargadas.length;
      const xPos = (sIdx: number) =>
        nSers === 1
          ? plotLeft + plotW / 2
          : plotLeft + 80 * s + (sIdx / (nSers - 1)) * (plotW - 260 * s);

      // Etiquetas de periodos en eje X
      ctx.textAlign = "center";
      ctx.textBaseline = "top";
      ctx.font = `700 ${Math.round(18 * s)}px "Segoe UI", Calibri, sans-serif`;
      seriesCargadas.forEach((ser, sIdx) => {
        const x = xPos(sIdx);
        ctx.strokeStyle = gridColor;
        ctx.beginPath();
        ctx.moveTo(x, plotTop);
        ctx.lineTo(x, plotBottom);
        ctx.stroke();
        ctx.fillStyle = txtPrimary;
        ctx.fillText(ser.etiquetaPeriodo, x, plotBottom + 14 * s);
      });

      const coloresLinea = [
        "#059669",
        "#2563EB",
        "#D97706",
        "#7C3AED",
        "#DC2626",
        "#0891B2",
        "#DB2777",
        "#4F46E5",
        "#65A30D",
        "#EA580C",
      ];

      datosGrafico.forEach((reg, idx) => {
        const col = coloresLinea[idx % coloresLinea.length];
        ctx.strokeStyle = col;
        ctx.lineWidth = 3.2 * s;
        ctx.beginPath();
        reg.puntos.forEach((pt, sIdx) => {
          const x = xPos(sIdx);
          const y = plotBottom - mapVal(pt.valor) * plotH;
          if (sIdx === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        });
        ctx.stroke();

        reg.puntos.forEach((pt, sIdx) => {
          const x = xPos(sIdx);
          const y = plotBottom - mapVal(pt.valor) * plotH;
          ctx.fillStyle = col;
          ctx.beginPath();
          ctx.arc(x, y, 6.5 * s, 0, Math.PI * 2);
          ctx.fill();
          ctx.strokeStyle = bg;
          ctx.lineWidth = 2 * s;
          ctx.stroke();

          if (mostrarValores) {
            ctx.fillStyle = txtSecondary;
            ctx.font = `600 ${Math.round(14 * s)}px "Segoe UI", monospace`;
            ctx.textAlign = "center";
            ctx.textBaseline = "bottom";
            ctx.fillText(formatearNumero(pt.valor, metrica), x, y - 10 * s);
          }

          if (sIdx === reg.puntos.length - 1) {
            ctx.fillStyle = col;
            ctx.font = `700 ${Math.round(16 * s)}px "Segoe UI", Calibri, sans-serif`;
            ctx.textAlign = "left";
            ctx.textBaseline = "middle";
            ctx.fillText(reg.etiqueta, x + 14 * s, y, 165 * s);
          }
        });
      });

      ctx.strokeStyle = axisColor;
      ctx.lineWidth = 2 * s;
      ctx.beginPath();
      ctx.moveTo(plotLeft, plotTop);
      ctx.lineTo(plotLeft, plotBottom);
      ctx.lineTo(plotRight, plotBottom);
      ctx.stroke();
    }

    // =========================================================================
    // TIPO 4: MATRIZ DE ESPECIALIZACIÓN (DISPERSIÓN Ki vs Ks, BURBUJAS DE Ts)
    // =========================================================================
    else if (tipoGrafico === "DISPERSION") {
      // Usar el último periodo seleccionado (o todos si se muestran como puntos)
      const sIdx = seriesCargadas.length - 1;
      const pts = datosGrafico
        .map((r) => ({
          etiqueta: r.etiqueta,
          ...r.puntos[sIdx],
        }))
        .filter((p) => p.ki > 0 || p.ks > 0);

      const maxEje = Math.max(
        10,
        ...pts.map((p) => Math.max(p.ki, p.ks))
      ) * 1.12;
      const maxTs = Math.max(1, ...pts.map((p) => p.ts));

      const mapX = (ki: number) =>
        plotLeft +
        (escalaLog
          ? (Math.log10(ki + 1) / Math.log10(maxEje + 1)) * plotW
          : (ki / maxEje) * plotW);
      const mapY = (ks: number) =>
        plotBottom -
        (escalaLog
          ? (Math.log10(ks + 1) / Math.log10(maxEje + 1)) * plotH
          : (ks / maxEje) * plotH);

      // Sombrear zona superior Ks > Ki (especialización sectorial positiva)
      ctx.save();
      ctx.fillStyle = claro
        ? "rgba(16, 185, 129, 0.08)"
        : "rgba(16, 185, 129, 0.12)";
      ctx.beginPath();
      ctx.moveTo(plotLeft, plotBottom);
      ctx.lineTo(plotRight, plotTop);
      ctx.lineTo(plotLeft, plotTop);
      ctx.closePath();
      ctx.fill();

      // Cuadrícula
      const nTicks = 5;
      ctx.font = `500 ${Math.round(16 * s)}px "Segoe UI", Calibri, sans-serif`;
      for (let t = 0; t <= nTicks; t++) {
        const frac = t / nTicks;
        const x = plotLeft + frac * plotW;
        const y = plotBottom - frac * plotH;
        const val = escalaLog
          ? Math.pow(10, frac * Math.log10(maxEje + 1)) - 1
          : frac * maxEje;

        ctx.strokeStyle = gridColor;
        ctx.lineWidth = 1.2 * s;
        ctx.beginPath();
        ctx.moveTo(x, plotTop);
        ctx.lineTo(x, plotBottom);
        ctx.moveTo(plotLeft, y);
        ctx.lineTo(plotRight, y);
        ctx.stroke();

        ctx.fillStyle = txtSecondary;
        ctx.textAlign = "center";
        ctx.textBaseline = "top";
        ctx.fillText(val.toFixed(1), x, plotBottom + 10 * s);
        ctx.textAlign = "right";
        ctx.textBaseline = "middle";
        ctx.fillText(val.toFixed(1), plotLeft - 12 * s, y);
      }

      // Línea diagonal Ks = Ki
      ctx.strokeStyle = "#059669";
      ctx.lineWidth = 2.2 * s;
      ctx.setLineDash([10 * s, 6 * s]);
      ctx.beginPath();
      ctx.moveTo(plotLeft, plotBottom);
      ctx.lineTo(plotRight, plotTop);
      ctx.stroke();
      ctx.setLineDash([]);

      // Etiquetas de ejes
      ctx.fillStyle = txtPrimary;
      ctx.font = `700 ${Math.round(18 * s)}px "Segoe UI", Calibri, sans-serif`;
      ctx.textAlign = "center";
      ctx.textBaseline = "top";
      ctx.fillText(
        "Ki — Coeficiente Industrial Padre (Ti / Ei)",
        plotLeft + plotW / 2,
        plotBottom + 42 * s
      );

      ctx.save();
      ctx.translate(plotLeft - 82 * s, plotTop + plotH / 2);
      ctx.rotate(-Math.PI / 2);
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText("Ks — Coeficiente Sectorial (Ts / Es)", 0, 0);
      ctx.restore();

      // Burbujas
      for (const p of pts) {
        const cx = mapX(p.ki);
        const cy = mapY(p.ks);
        const radio = (10 + Math.sqrt(p.ts / maxTs) * 32) * s;

        ctx.fillStyle = p.esCluster
          ? "rgba(5, 150, 105, 0.72)"
          : claro
            ? "rgba(100, 116, 139, 0.55)"
            : "rgba(148, 163, 184, 0.45)";
        ctx.beginPath();
        ctx.arc(cx, cy, radio, 0, Math.PI * 2);
        ctx.fill();

        ctx.strokeStyle = p.esCluster ? "#047857" : axisColor;
        ctx.lineWidth = 2.2 * s;
        ctx.stroke();

        ctx.fillStyle = txtPrimary;
        ctx.font = `700 ${Math.round(15 * s)}px "Segoe UI", Calibri, sans-serif`;
        ctx.textAlign = "left";
        ctx.textBaseline = "middle";
        const etiqCompleta = mostrarValores
          ? `${p.etiqueta} (Kc: ${p.kc.toFixed(1)})`
          : p.etiqueta;
        ctx.fillText(etiqCompleta, cx + radio + 8 * s, cy);
      }

      ctx.strokeStyle = axisColor;
      ctx.lineWidth = 2 * s;
      ctx.beginPath();
      ctx.moveTo(plotLeft, plotTop);
      ctx.lineTo(plotLeft, plotBottom);
      ctx.lineTo(plotRight, plotBottom);
      ctx.stroke();
      ctx.restore();
    }
  }, [
    seriesCargadas,
    datosGrafico,
    tipoGrafico,
    metrica,
    tema,
    resolucion,
    escalaLog,
    mostrarValores,
    mostrarUmbral,
    tituloEfectivo,
    subtituloEfectivo,
  ]);

  async function handleExportarPng() {
    const canvas = canvasRef.current;
    if (!canvas) return;
    setErrorMsg("");
    setExportando(true);
    try {
      const dataUrl = canvas.toDataURL("image/png");
      const nombreBase = `Grafico_${metrica.toUpperCase()}_${scianActivo || "SENA"}`;
      const resp = await invoke<RespuestaGuardarImagen>(
        "guardar_imagen_grafico",
        {
          nombreBase,
          dataBase64: dataUrl,
        }
      );
      setUltimaImagen(resp);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setExportando(false);
    }
  }

  async function handleAbrirImagen(ruta: string, soloCarpeta: boolean) {
    try {
      await invoke("abrir_ruta_sistema", { ruta, soloCarpeta });
    } catch (e) {
      setErrorMsg(String(e));
    }
  }

  const regionesPanelFiltradas = useMemo(() => {
    const q = busquedaRegion.trim().toLowerCase();
    return todasLasRegiones.filter((r) => {
      if (!q) return true;
      return (
        r.cvegeo.toLowerCase().includes(q) ||
        r.nomgeo.toLowerCase().includes(q) ||
        (aliasRegiones[r.cvegeo] || "").toLowerCase().includes(q)
      );
    });
  }, [todasLasRegiones, busquedaRegion, aliasRegiones]);

  const estudioPrincipalId = estudiosSelIds[0] || 0;

  return (
    <div className="space-y-5">
      {/* BARRA SUPERIOR */}
      <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
          <div>
            <h2 className="text-sm font-bold text-white">
              Generador de Gráficos de Alta Resolución (.png)
            </h2>
            <p className="text-xs text-slate-400 mt-0.5">
              Construye gráficos listos para publicaciones y presentaciones a
              partir del <strong>Banco de Análisis</strong>, editando regiones y
              comparando múltiples periodos vinculados.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={() => cargarListaBanco()}
              className="px-3 py-2 rounded-lg bg-slate-900 border border-slate-700 hover:bg-slate-800 text-xs text-slate-200 flex items-center gap-1.5"
            >
              <RefreshIcon className="w-3.5 h-3.5 text-emerald-400" />
              <span>Recargar Banco</span>
            </button>

            <button
              onClick={handleExportarPng}
              disabled={exportando || datosGrafico.length === 0}
              className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-2 shadow"
            >
              <DownloadIcon className="w-4 h-4" />
              <span>
                {exportando
                  ? "Guardando PNG..."
                  : `Exportar PNG (${RESOLUCIONES[resolucion].w}×${RESOLUCIONES[resolucion].h})`}
              </span>
            </button>
          </div>
        </div>

        {errorMsg && (
          <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
            {errorMsg}
          </div>
        )}

        {avisoDatos && (
          <div className="p-3 rounded-lg bg-amber-950/40 border border-amber-500/40 flex flex-wrap items-center justify-between gap-3 text-xs text-amber-200">
            <span>{avisoDatos}</span>
            <button
              onClick={handleDescargarDatosFaltantes}
              disabled={descargandoFaltantes}
              className="px-3 py-1.5 rounded bg-amber-600 hover:bg-amber-500 disabled:opacity-40 text-white font-bold shrink-0"
            >
              {descargandoFaltantes
                ? "Descargando faltantes..."
                : "Descargar datos faltantes automáticamente"}
            </button>
          </div>
        )}

        {ultimaImagen && (
          <div className="p-3.5 rounded-lg bg-emerald-950/35 border border-emerald-500/40 flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-0.5 min-w-0">
              <div className="text-xs font-bold text-emerald-300 flex items-center gap-1.5">
                <CheckCircleIcon className="w-4 h-4 shrink-0" />
                <span>
                  Imagen exportada: {ultimaImagen.nombre_archivo} (
                  {ultimaImagen.tamano_kb} KB)
                </span>
              </div>
              <div className="text-[11px] font-mono text-slate-300 truncate">
                {ultimaImagen.ruta_archivo}
              </div>
            </div>
            <div className="flex items-center gap-2 shrink-0">
              <button
                onClick={() => handleAbrirImagen(ultimaImagen.ruta_archivo, false)}
                className="px-3 py-1.5 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold"
              >
                Abrir imagen
              </button>
              <button
                onClick={() => handleAbrirImagen(ultimaImagen.ruta_archivo, true)}
                className="px-3 py-1.5 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 text-slate-200 text-xs"
              >
                Ver en carpeta
              </button>
            </div>
          </div>
        )}

        {/* SELECTOR DE BANCO Y PERIODOS A COMPARAR */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
          <div className="lg:col-span-5 bg-[#0B0F17] border border-slate-800 rounded-lg p-3.5 space-y-2.5">
            <div className="text-[11px] font-bold uppercase tracking-wider text-slate-300">
              1. Estudio del Banco de Análisis
            </div>
            {estudios.length === 0 ? (
              <div className="text-xs text-slate-400">
                Guarda primero un estudio en{" "}
                <strong>3. Análisis Regional</strong> para graficarlo aquí.
              </div>
            ) : (
              <>
                <select
                  value={estudioPrincipalId}
                  onChange={(e) =>
                    handleElegirEstudioPrincipal(Number(e.target.value))
                  }
                  className="w-full bg-[#111726] border border-slate-700 rounded-lg px-3 py-2 text-xs text-white"
                >
                  {estudios.map((e) => (
                    <option key={e.id} value={e.id}>
                      {e.nombre} (CE {e.configuracion.periodo_economico})
                      {e.serie_id ? ` [${e.serie_id}]` : ""}
                    </option>
                  ))}
                </select>

                <div className="space-y-1.5 pt-1">
                  <div className="text-[10px] font-mono uppercase text-slate-400">
                    Periodos / Versiones incluidos en la gráfica (
                    {estudiosSelIds.length}):
                  </div>
                  <div className="max-h-28 overflow-y-auto space-y-1">
                    {estudios.map((e) => {
                      const sel = estudiosSelIds.includes(e.id);
                      return (
                        <label
                          key={e.id}
                          className={`flex items-center justify-between gap-2 px-2 py-1 rounded text-[11px] cursor-pointer border ${
                            sel
                              ? "bg-emerald-950/30 border-emerald-500/40 text-white"
                              : "border-transparent text-slate-400 hover:bg-slate-900"
                          }`}
                        >
                          <div className="flex items-center gap-2 min-w-0">
                            <input
                              type="checkbox"
                              checked={sel}
                              onChange={() => toggleEstudioEnGrafico(e.id)}
                            />
                            <span className="truncate">{e.nombre}</span>
                          </div>
                          <span className="font-mono text-[10px] text-cyan-300 shrink-0">
                            CE {e.configuracion.periodo_economico}
                          </span>
                        </label>
                      );
                    })}
                  </div>
                </div>
              </>
            )}
          </div>

          <div className="lg:col-span-7 bg-[#0B0F17] border border-slate-800 rounded-lg p-3.5 space-y-3">
            <div className="text-[11px] font-bold uppercase tracking-wider text-slate-300">
              2. Tipo de Gráfico, Variable y Estilo
            </div>

            <div className="grid grid-cols-2 sm:grid-cols-4 gap-1.5">
              {(
                [
                  ["BARRAS_H", "Barras Horizontales"],
                  ["BARRAS_V", "Barras Verticales"],
                  ["LINEAS", "Líneas Multi-Periodo"],
                  ["DISPERSION", "Matriz Ki vs Ks"],
                ] as [TipoGrafico, string][]
              ).map(([id, lbl]) => (
                <button
                  key={id}
                  onClick={() => setTipoGrafico(id)}
                  className={`px-2.5 py-2 rounded-lg border text-xs font-semibold transition ${
                    tipoGrafico === id
                      ? "bg-emerald-600/20 border-emerald-500 text-white"
                      : "bg-[#111726] border-slate-800 text-slate-400 hover:border-slate-700"
                  }`}
                >
                  {lbl}
                </button>
              ))}
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
              <div>
                <label className="text-[10px] font-mono text-slate-400 block mb-1">
                  Variable / Coeficiente
                </label>
                <select
                  value={metrica}
                  onChange={(e) => setMetrica(e.target.value as MetricaGrafico)}
                  disabled={tipoGrafico === "DISPERSION"}
                  className="w-full bg-[#111726] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-white disabled:opacity-40"
                >
                  {METRICAS.map((m) => (
                    <option key={m.id} value={m.id}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label className="text-[10px] font-mono text-slate-400 block mb-1">
                  Industria SCIAN
                </label>
                <select
                  value={scianActivo}
                  onChange={(e) => setScianActivo(e.target.value)}
                  className="w-full bg-[#111726] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-white"
                >
                  {industriasDisponibles.map(([cod, desc]) => (
                    <option key={cod} value={cod}>
                      {cod} — {desc}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <label className="text-[10px] font-mono text-slate-400 block mb-1">
                  Resolución PNG
                </label>
                <select
                  value={resolucion}
                  onChange={(e) =>
                    setResolucion(e.target.value as ResolucionKey)
                  }
                  className="w-full bg-[#111726] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-white"
                >
                  {Object.entries(RESOLUCIONES).map(([k, info]) => (
                    <option key={k} value={k}>
                      {info.label}
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
              <input
                type="text"
                value={tituloCustom}
                onChange={(e) => setTituloCustom(e.target.value)}
                placeholder="Título personalizado (opcional, auto si queda vacío)"
                className="bg-[#111726] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-white"
              />
              <input
                type="text"
                value={subtituloCustom}
                onChange={(e) => setSubtituloCustom(e.target.value)}
                placeholder="Subtítulo personalizado (opcional)"
                className="bg-[#111726] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-white"
              />
            </div>

            <div className="flex flex-wrap items-center gap-3 text-[11px] text-slate-300 pt-1">
              <div className="flex items-center gap-1 bg-[#111726] border border-slate-800 rounded p-0.5">
                <button
                  onClick={() => setTema("CLARO")}
                  className={`px-2 py-1 rounded text-[10px] font-bold ${
                    tema === "CLARO"
                      ? "bg-white text-slate-900"
                      : "text-slate-400"
                  }`}
                >
                  Claro (Artículo)
                </button>
                <button
                  onClick={() => setTema("OSCURO")}
                  className={`px-2 py-1 rounded text-[10px] font-bold ${
                    tema === "OSCURO"
                      ? "bg-emerald-600 text-white"
                      : "text-slate-400"
                  }`}
                >
                  Oscuro
                </button>
              </div>

              <select
                value={orden}
                onChange={(e) =>
                  setOrden(e.target.value as "DESC" | "ASC" | "ALPHA")
                }
                className="bg-[#111726] border border-slate-700 rounded px-2 py-1 text-[11px] text-slate-200"
              >
                <option value="DESC">Orden: Mayor a menor</option>
                <option value="ASC">Orden: Menor a mayor</option>
                <option value="ALPHA">Orden: Alfabético</option>
              </select>

              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={escalaLog}
                  onChange={(e) => setEscalaLog(e.target.checked)}
                />
                <span>Escala Log₁₀</span>
              </label>

              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={mostrarValores}
                  onChange={(e) => setMostrarValores(e.target.checked)}
                />
                <span>Mostrar valores</span>
              </label>

              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={mostrarUmbral}
                  onChange={(e) => setMostrarUmbral(e.target.checked)}
                />
                <span>Umbral Kc=1</span>
              </label>

              <label className="flex items-center gap-1.5 cursor-pointer">
                <input
                  type="checkbox"
                  checked={limpiarSufijoEstatal}
                  onChange={(e) => setLimpiarSufijoEstatal(e.target.checked)}
                />
                <span>Limpiar "(Total Estatal)"</span>
              </label>
            </div>
          </div>
        </div>
      </div>

      {/* ZONA PRINCIPAL: EDITOR DE REGIONES + PREVISUALIZACIÓN HD */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        {/* Editor de estados / municipios visibles en la gráfica */}
        <div className="lg:col-span-4 bg-[#111726] border border-slate-800 rounded-lg p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 pb-2">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
              3. Editar Regiones ({datosGrafico.length} visibles)
            </h3>
            <label className="flex items-center gap-1.5 text-[11px] text-emerald-300 cursor-pointer">
              <input
                type="checkbox"
                checked={soloClustersSi}
                onChange={(e) => setSoloClustersSi(e.target.checked)}
              />
              <span>Solo Clúster (Sí)</span>
            </label>
          </div>

          <div className="flex flex-wrap gap-1.5">
            <button
              onClick={() =>
                setRegionesVisiblesIds(todasLasRegiones.map((r) => r.cvegeo))
              }
              className="px-2 py-1 rounded bg-slate-900 border border-slate-700 text-[10px] font-mono text-emerald-300 hover:bg-slate-800"
            >
              Todos
            </button>
            <button
              onClick={() =>
                setRegionesVisiblesIds(
                  todasLasRegiones
                    .filter((r) => r.esClusterAlgunPeriodo)
                    .map((r) => r.cvegeo)
                )
              }
              className="px-2 py-1 rounded bg-slate-900 border border-slate-700 text-[10px] font-mono text-cyan-300 hover:bg-slate-800"
            >
              Solo Clústeres
            </button>
            <button
              onClick={() => {
                const top10 = [...todasLasRegiones]
                  .sort((a, b) => b.maxVal - a.maxVal)
                  .slice(0, 10)
                  .map((r) => r.cvegeo);
                setRegionesVisiblesIds(top10);
              }}
              className="px-2 py-1 rounded bg-slate-900 border border-slate-700 text-[10px] font-mono text-amber-300 hover:bg-slate-800"
            >
              Top 10
            </button>
            <button
              onClick={() => setRegionesVisiblesIds([])}
              className="px-2 py-1 rounded bg-slate-900 border border-slate-700 text-[10px] font-mono text-rose-300 hover:bg-slate-800"
            >
              Ninguno
            </button>
          </div>

          <input
            type="text"
            value={busquedaRegion}
            onChange={(e) => setBusquedaRegion(e.target.value)}
            placeholder="Filtrar estado o municipio..."
            className="w-full bg-[#0B0F17] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-white"
          />

          <div className="max-h-[460px] overflow-y-auto space-y-1.5 bg-[#0B0F17] p-2 rounded border border-slate-800">
            {regionesPanelFiltradas.map((r) => {
              const sel = regionesVisiblesIds.includes(r.cvegeo);
              return (
                <div
                  key={r.cvegeo}
                  className={`p-2 rounded border space-y-1 ${
                    sel
                      ? "bg-emerald-950/20 border-emerald-500/35"
                      : "border-transparent bg-[#111726]/40 opacity-70"
                  }`}
                >
                  <label className="flex items-center justify-between gap-2 text-xs cursor-pointer">
                    <div className="flex items-center gap-2 min-w-0">
                      <input
                        type="checkbox"
                        checked={sel}
                        onChange={() =>
                          setRegionesVisiblesIds((prev) =>
                            prev.includes(r.cvegeo)
                              ? prev.filter((x) => x !== r.cvegeo)
                              : [...prev, r.cvegeo]
                          )
                        }
                      />
                      <span className="font-mono text-[10px] text-emerald-400 shrink-0">
                        {r.cvegeo}
                      </span>
                      <span className="truncate text-slate-200">
                        {limpiarNombreRegion(r.nomgeo, limpiarSufijoEstatal)}
                      </span>
                    </div>
                    {r.esClusterAlgunPeriodo && (
                      <span className="px-1.5 py-0.5 rounded bg-emerald-500/20 text-emerald-300 text-[9px] font-mono shrink-0">
                        Clúster
                      </span>
                    )}
                  </label>

                  {sel && (
                    <input
                      type="text"
                      value={aliasRegiones[r.cvegeo] || ""}
                      onChange={(e) =>
                        setAliasRegiones((prev) => ({
                          ...prev,
                          [r.cvegeo]: e.target.value,
                        }))
                      }
                      placeholder="Etiqueta corta en gráfica (opcional)..."
                      className="w-full bg-[#0B0F17] border border-slate-800 rounded px-2 py-1 text-[10px] text-cyan-200 placeholder-slate-600"
                    />
                  )}
                </div>
              );
            })}
          </div>
        </div>

        {/* Vista previa en vivo (Canvas de alta resolución) */}
        <div className="lg:col-span-8 bg-[#111726] border border-slate-800 rounded-lg p-4 space-y-3">
          <div className="flex items-center justify-between border-b border-slate-800 pb-2">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
              Vista Previa en Alta Resolución (
              {RESOLUCIONES[resolucion].w} × {RESOLUCIONES[resolucion].h} px)
            </h3>
            {cargando && (
              <span className="text-[11px] font-mono text-cyan-300 animate-pulse">
                Recalculando series...
              </span>
            )}
          </div>

          <div className="bg-[#0B0F17] border border-slate-800 rounded-lg p-2 overflow-hidden">
            <canvas
              ref={canvasRef}
              className="w-full h-auto rounded shadow-lg block"
            />
          </div>
        </div>
      </div>
    </div>
  );
}