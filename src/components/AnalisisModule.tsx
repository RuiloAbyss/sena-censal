import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { RegistroBancoAnalisis, SolicitudEjecucionEstudio } from "../types";
import {
  CheckCircleIcon,
  ChevronRightIcon,
  DownloadIcon,
  RefreshIcon,
} from "./Icons";

interface Props {
  versionDatos?: number;
  estudioPendiente?: SolicitudEjecucionEstudio | null;
  onEstudioConsumido?: () => void;
  onAbrirBanco?: () => void;
  panelGuardarAbierto: boolean;
  onPanelGuardarAbiertoChange: (abierto: boolean) => void;
  onAnalisisRealizado: () => void;
}

interface EntidadOpcionAnalisis {
  cve_ent: string;
  nomgeo: string;
  total_regiones: number;
}

interface RegionOpcionAnalisis {
  cvegeo: string;
  cve_ent: string;
  cve_mun: string;
  nomgeo: string;
  es_estatal: boolean;
  periodos_cpv: number[];
  periodos_saic: number[];
}

interface IndustriaOpcionAnalisis {
  periodo: number;
  codigo_scian: string;
  descripcion_scian: string;
  nivel: number;
}

interface NodoIndustriaAnalisis {
  industria: IndustriaOpcionAnalisis;
  hijos: NodoIndustriaAnalisis[];
}

interface NodoIndustriaVisible
  extends Omit<NodoIndustriaAnalisis, "hijos"> {
  hijos: NodoIndustriaVisible[];
  seleccionable: boolean;
}

interface OpcionesAnalisis {
  entidades: EntidadOpcionAnalisis[];
  regiones: RegionOpcionAnalisis[];
  periodos_saic: number[];
  industrias: IndustriaOpcionAnalisis[];
}

interface FilaPoblacionCAGR {
  cvegeo: string;
  cve_ent: string;
  nomgeo: string;
  es_estatal: boolean;
  anio_censo_1: number;
  poblacion_1: number;
  anio_censo_2: number;
  poblacion_2: number;
  cagr_anual_pct: number;
  periodo_objetivo: number;
  poblacion_estimada: number;
  metodo: string;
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
  descripcion_padre: string;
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
  observacion: string;
}

interface ResultadoAnalisisCAGR {
  periodo_economico: number;
  anio_demografico: number;
  indicador_cpv_label: string;
  modo_padre_label: string;
  modo_pte_label: string;
  regiones_participantes: number;
  regiones_sincronizadas: number;
  regiones_con_advertencia: number;
  poblacion_total_estimada: number;
  total_evaluados: number;
  total_validos: number;
  total_clusters_detectados: number;
  total_descartados_incompletos: number;
  total_unidades_economicas: number;
  total_personal_ocupado: number;
  filas_cagr: FilaPoblacionCAGR[];
  filas_clusters: FilaEspecializacionCluster[];
}

interface RespuestaExportacionExcel {
  ruta_archivo: string;
  nombre_archivo: string;
  hojas_creadas: string[];
  filas_exportadas: number;
}

const BASES_DEMOGRAFICAS = [
  { id: "EDAD_LABORAL", label: "PTE (15 a 64 años)" },
  { id: "1002000001", label: "Población total" },
  { id: "1002000002", label: "Hombres" },
  { id: "1002000003", label: "Mujeres" },
];

const MODOS_PTE = [
  { id: "PROPIO", label: "PTE de cada región" },
  { id: "NACIONAL", label: "PTE Nacional (00)" },
  { id: "ESTATAL", label: "PTE Estatal padre" },
  { id: "SUMA_SELECCION", label: "Suma participantes" },
];

export default function AnalisisModule({
  versionDatos = 0,
  estudioPendiente = null,
  onEstudioConsumido,
  onAbrirBanco,
  panelGuardarAbierto,
  onPanelGuardarAbiertoChange,
  onAnalisisRealizado,
}: Props) {
  const [opciones, setOpciones] = useState<OpcionesAnalisis>({
    entidades: [],
    regiones: [],
    periodos_saic: [],
    industrias: [],
  });
  const [cargandoOpciones, setCargandoOpciones] = useState(false);

  // Parámetros del modelo
  const [periodoEconomico, setPeriodoEconomico] = useState<number>(2024);
  const [usarAnioFiscal, setUsarAnioFiscal] = useState<boolean>(true);
  const [indicadorCpv, setIndicadorCpv] = useState<string>("EDAD_LABORAL");
  const [modoPte, setModoPte] = useState<string>("PROPIO");
  const [modoPadreScian, setModoPadreScian] = useState<string>("AUTO");

  const [entidadFiltro, setEntidadFiltro] = useState<string>("TODAS");
  const [busquedaRegion, setBusquedaRegion] = useState<string>("");
  const [regionesSel, setRegionesSel] = useState<string[]>([]);

  const [nivelScianFiltro, setNivelScianFiltro] = useState<number>(0);
  const [busquedaIndustria, setBusquedaIndustria] = useState<string>("");
  const [industriasSel, setIndustriasSel] = useState<string[]>([]);

  // Guardado en Banco de Análisis
  const [nombreEstudio, setNombreEstudio] = useState("");
  const [autorEstudio, setAutorEstudio] = useState("");
  const [descripcionEstudio, setDescripcionEstudio] = useState("");
  const [guardandoBanco, setGuardandoBanco] = useState(false);
  const [mensajeBanco, setMensajeBanco] = useState("");
  const [estudioCargadoInfo, setEstudioCargadoInfo] = useState<{
    nombre: string;
    advertencias: string[];
  } | null>(null);

  // Resultados y exportación
  const [calculando, setCalculando] = useState(false);
  const [configuracionVisible, setConfiguracionVisible] = useState(true);
  const [exportando, setExportando] = useState<string | null>(null);
  const [ultimaExportacion, setUltimaExportacion] =
    useState<RespuestaExportacionExcel | null>(null);
  const [errorMsg, setErrorMsg] = useState("");
  const [resultado, setResultado] = useState<ResultadoAnalisisCAGR | null>(null);
  const [vistaTabla, setVistaTabla] = useState<"CLUSTERS" | "CAGR">("CLUSTERS");
  const [soloClustersPositivos, setSoloClustersPositivos] =
    useState<boolean>(false);
  const [descartarIncompletos, setDescartarIncompletos] =
    useState<boolean>(true);
  const [busquedaResultados, setBusquedaResultados] = useState("");

  const resultadosRef = useRef<HTMLDivElement | null>(null);

  async function cargarOpciones(mantenerPeriodo = false) {
    setCargandoOpciones(true);
    setErrorMsg("");
    try {
      const data = await invoke<OpcionesAnalisis>("obtener_opciones_analisis");
      setOpciones(data);
      if (!mantenerPeriodo && data.periodos_saic.length > 0) {
        setPeriodoEconomico((prev) =>
          data.periodos_saic.includes(prev) ? prev : data.periodos_saic[0]
        );
      }
      return data;
    } catch (e) {
      setErrorMsg(String(e));
      return null;
    } finally {
      setCargandoOpciones(false);
    }
  }

  useEffect(() => {
    cargarOpciones(Boolean(estudioPendiente));
  }, [versionDatos]);

  // Hidratación y auto-ejecución cuando llega un estudio desde el Banco de Análisis
  useEffect(() => {
    if (!estudioPendiente) return;
    let cancelado = false;

    async function aplicarYEjecutar() {
      const { estudio, advertencias = [] } = estudioPendiente!;
      const cfg = estudio.configuracion;

      setErrorMsg("");
      setMensajeBanco("");
      setUltimaExportacion(null);
      setEstudioCargadoInfo({ nombre: estudio.nombre, advertencias });

      // Recargar opciones desde SQLite para reflejar datos recién descargados
      await cargarOpciones(true);
      if (cancelado) return;

      // Aplicar todas las configuraciones del estudio como si fueran manuales
      setPeriodoEconomico(cfg.periodo_economico);
      setUsarAnioFiscal(cfg.usar_anio_fiscal);
      setIndicadorCpv(cfg.indicador_cpv);
      setModoPte(cfg.modo_pte);
      setModoPadreScian(cfg.modo_padre_scian);
      setRegionesSel([...cfg.cvegeos]);
      setIndustriasSel([...cfg.codigos_scian]);
      setSoloClustersPositivos(cfg.solo_clusters_positivos);
      setDescartarIncompletos(cfg.descartar_incompletos);

      setNombreEstudio(estudio.nombre);
      setAutorEstudio(estudio.autor);
      setDescripcionEstudio(estudio.descripcion);

      // Ejecutar análisis automáticamente y saltar a resultados
      setCalculando(true);
      try {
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
        if (cancelado) return;
        setResultado(res);
        onAnalisisRealizado();
        setConfiguracionVisible(false);
        setVistaTabla("CLUSTERS");
        setTimeout(() => {
          resultadosRef.current?.scrollIntoView({
            behavior: "smooth",
            block: "start",
          });
        }, 120);
      } catch (e) {
        if (!cancelado) setErrorMsg(String(e));
      } finally {
        if (!cancelado) {
          setCalculando(false);
          onEstudioConsumido?.();
        }
      }
    }

    aplicarYEjecutar();
    return () => {
      cancelado = true;
    };
  }, [estudioPendiente?.nonce]);

  const regionesVisibles = useMemo(() => {
    const q = busquedaRegion.trim().toLowerCase();
    return opciones.regiones.filter((r) => {
      if (entidadFiltro !== "TODAS" && r.cve_ent !== entidadFiltro) {
        return false;
      }
      if (!q) return true;
      return (
        r.cvegeo.toLowerCase().includes(q) ||
        r.nomgeo.toLowerCase().includes(q)
      );
    });
  }, [opciones.regiones, entidadFiltro, busquedaRegion]);

  const industriasDelPeriodo = useMemo(
    () => opciones.industrias.filter((i) => i.periodo === periodoEconomico),
    [opciones.industrias, periodoEconomico]
  );

  const industriasPorCodigo = useMemo(
    () => new Map(industriasDelPeriodo.map((it) => [it.codigo_scian, it])),
    [industriasDelPeriodo]
  );

  const arbolIndustrias = useMemo(() => {
    const nodos = industriasDelPeriodo
      .slice()
      .sort(
        (a, b) =>
          a.nivel - b.nivel || a.codigo_scian.localeCompare(b.codigo_scian)
      )
      .map((industria) => ({ industria, hijos: [] as NodoIndustriaAnalisis[] }));
    const nodosPorCodigo = new Map(
      nodos.map((nodo) => [nodo.industria.codigo_scian, nodo])
    );
    const raices: NodoIndustriaAnalisis[] = [];

    for (const nodo of nodos) {
      const { codigo_scian: codigo, nivel } = nodo.industria;
      if (codigo === "31-33") {
        raices.push(nodo);
        continue;
      }

      let padre: NodoIndustriaAnalisis | undefined;
      for (let nivelPadre = nivel - 1; nivelPadre >= 2; nivelPadre -= 1) {
        padre = nodosPorCodigo.get(codigo.slice(0, nivelPadre));
        if (
          !padre &&
          nivelPadre === 2 &&
          /^(31|32|33)/.test(codigo)
        ) {
          padre = nodosPorCodigo.get("31-33");
        }
        if (padre) break;
      }

      if (padre) {
        padre.hijos.push(nodo);
      } else {
        raices.push(nodo);
      }
    }

    return raices;
  }, [industriasDelPeriodo]);

  const industriasSeleccionadas = useMemo(
    () =>
      industriasSel.map((codigo) => ({
        codigo,
        descripcion: industriasPorCodigo.get(codigo)?.descripcion_scian,
      })),
    [industriasSel, industriasPorCodigo]
  );

  const industriasVisibles = useMemo(() => {
    const q = busquedaIndustria.trim().toLowerCase();
    const normalizar = (texto: string) =>
      texto.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
    const qNormalizada = normalizar(q);

    return industriasDelPeriodo
      .filter((it) => {
        if (nivelScianFiltro > 0 && it.nivel !== nivelScianFiltro) return false;
        if (!q) return true;
        return (
          it.codigo_scian.toLowerCase().includes(q) ||
          normalizar(it.descripcion_scian).includes(qNormalizada)
        );
      })
      .sort((a, b) => {
        if (!q) return a.codigo_scian.localeCompare(b.codigo_scian);
        const codigoA = a.codigo_scian.toLowerCase();
        const codigoB = b.codigo_scian.toLowerCase();
        const descripcionA = normalizar(a.descripcion_scian);
        const descripcionB = normalizar(b.descripcion_scian);
        const rangoA =
          codigoA === q
            ? 0
            : codigoA.startsWith(q)
              ? 1
              : descripcionA.startsWith(qNormalizada)
                ? 2
                : 3;
        const rangoB =
          codigoB === q
            ? 0
            : codigoB.startsWith(q)
              ? 1
              : descripcionB.startsWith(qNormalizada)
                ? 2
                : 3;
        return rangoA - rangoB || a.codigo_scian.localeCompare(b.codigo_scian);
      });
  }, [industriasDelPeriodo, nivelScianFiltro, busquedaIndustria]);

  const arbolIndustriasVisible = useMemo(() => {
    const codigosVisibles = new Set(
      industriasVisibles.map((industria) => industria.codigo_scian)
    );
    const filtrarNodo = (
      nodo: NodoIndustriaAnalisis
    ): NodoIndustriaVisible | null => {
      const hijos = nodo.hijos
        .map(filtrarNodo)
        .filter((hijo): hijo is NodoIndustriaVisible => hijo !== null);
      const seleccionable = codigosVisibles.has(nodo.industria.codigo_scian);

      if (!seleccionable && hijos.length === 0) return null;
      return { ...nodo, hijos, seleccionable };
    };

    return arbolIndustrias
      .map(filtrarNodo)
      .filter((nodo): nodo is NodoIndustriaVisible => nodo !== null);
  }, [arbolIndustrias, industriasVisibles]);

  const nodosIndustriasPorCodigo = useMemo(() => {
    const nodos = new Map<string, NodoIndustriaAnalisis>();
    const recorrer = (nodo: NodoIndustriaAnalisis) => {
      nodos.set(nodo.industria.codigo_scian, nodo);
      nodo.hijos.forEach(recorrer);
    };
    arbolIndustrias.forEach(recorrer);
    return nodos;
  }, [arbolIndustrias]);

  const codigosIndustriasSeleccionadas = useMemo(
    () => new Set(industriasSel),
    [industriasSel]
  );

  const estadosSeleccionIndustrias = useMemo(() => {
    const estados = new Map<string, { total: number; seleccionadas: number }>();
    const contar = (nodo: NodoIndustriaAnalisis) => {
      let total = 1;
      let seleccionadas = codigosIndustriasSeleccionadas.has(
        nodo.industria.codigo_scian
      )
        ? 1
        : 0;

      for (const hijo of nodo.hijos) {
        const estadoHijo = contar(hijo);
        total += estadoHijo.total;
        seleccionadas += estadoHijo.seleccionadas;
      }

      estados.set(nodo.industria.codigo_scian, { total, seleccionadas });
      return { total, seleccionadas };
    };

    arbolIndustrias.forEach(contar);
    return estados;
  }, [arbolIndustrias, codigosIndustriasSeleccionadas]);

  function handleCambiarPeriodo(nuevoPeriodo: number) {
    setPeriodoEconomico(nuevoPeriodo);
    const validas = new Set(
      opciones.industrias
        .filter((i) => i.periodo === nuevoPeriodo)
        .map((i) => i.codigo_scian)
    );
    setIndustriasSel((prev) => prev.filter((c) => validas.has(c)));
  }

  function toggleRegion(cvegeo: string) {
    setRegionesSel((prev) =>
      prev.includes(cvegeo)
        ? prev.filter((g) => g !== cvegeo)
        : [...prev, cvegeo]
    );
  }

  function establecerSeleccionSubarbol(codigo: string, seleccionar: boolean) {
    const nodo = nodosIndustriasPorCodigo.get(codigo);
    const codigosSubarbol: string[] = [];
    const recopilarCodigos = (actual: NodoIndustriaAnalisis) => {
      codigosSubarbol.push(actual.industria.codigo_scian);
      actual.hijos.forEach(recopilarCodigos);
    };

    if (nodo) {
      recopilarCodigos(nodo);
    } else {
      codigosSubarbol.push(codigo);
    }

    setIndustriasSel((prev) => {
      const seleccionadas = new Set(prev);
      for (const cod of codigosSubarbol) {
        if (seleccionar) seleccionadas.add(cod);
        else seleccionadas.delete(cod);
      }

      return Array.from(seleccionadas).sort();
    });
  }

  function agregarRegionesVisibles(modo: "TODAS" | "ESTATALES" | "MUNICIPALES") {
    const filtradas = regionesVisibles.filter((r) => {
      if (modo === "ESTATALES") return r.es_estatal && r.cvegeo !== "00";
      if (modo === "MUNICIPALES") return !r.es_estatal;
      return true;
    });
    setRegionesSel((prev) => {
      const set = new Set(prev);
      for (const r of filtradas) set.add(r.cvegeo);
      return Array.from(set).sort();
    });
  }

  function marcarIndustriasVisibles() {
    setIndustriasSel((prev) => {
      const set = new Set(prev);
      for (const industria of industriasVisibles) {
        const nodo = nodosIndustriasPorCodigo.get(industria.codigo_scian);
        if (!nodo) {
          set.add(industria.codigo_scian);
          continue;
        }

        const agregarSubarbol = (actual: NodoIndustriaAnalisis) => {
          set.add(actual.industria.codigo_scian);
          actual.hijos.forEach(agregarSubarbol);
        };
        agregarSubarbol(nodo);
      }
      return Array.from(set).sort();
    });
  }

  function renderNodoIndustria(nodo: NodoIndustriaVisible): ReactNode {
    const { industria, hijos, seleccionable } = nodo;
    const estadoSeleccion = estadosSeleccionIndustrias.get(
      industria.codigo_scian
    );
    const todasSeleccionadas =
      estadoSeleccion !== undefined &&
      estadoSeleccion.seleccionadas === estadoSeleccion.total;
    const seleccionParcial =
      estadoSeleccion !== undefined &&
      estadoSeleccion.seleccionadas > 0 &&
      !todasSeleccionadas;
    const textoBusquedaActiva = busquedaIndustria.trim() !== "";
    const detalleAbierto =
      textoBusquedaActiva ||
      nivelScianFiltro > 0 ||
      industria.nivel <= 2;

    return (
      <div
        key={industria.codigo_scian}
        className="flex items-start gap-2 rounded px-2 py-1.5 text-xs hover:bg-slate-900/70"
      >
        {seleccionable ? (
          <input
            type="checkbox"
            checked={todasSeleccionadas}
            ref={(checkbox) => {
              if (checkbox) checkbox.indeterminate = seleccionParcial;
            }}
            onChange={(e) =>
              establecerSeleccionSubarbol(
                industria.codigo_scian,
                e.currentTarget.checked
              )
            }
            aria-label={`Seleccionar ${industria.codigo_scian}: ${industria.descripcion_scian}`}
            className="mt-0.5"
          />
        ) : (
          <span className="mt-0.5 h-4 w-4 shrink-0" />
        )}

        <div className="min-w-0 flex-1">
          {hijos.length > 0 ? (
            <details open={detalleAbierto} className="scian-rama">
              <summary className="flex min-w-0 cursor-pointer items-center gap-2 text-slate-200">
                <span className="shrink-0 font-mono font-bold text-cyan-400">
                  {industria.codigo_scian}
                </span>
                <span
                  className="min-w-0 flex-1 truncate"
                  title={industria.descripcion_scian}
                >
                  {industria.descripcion_scian}
                </span>
                <span className="scian-subactividad-count shrink-0 text-[10px] text-slate-500">
                  {hijos.length} subactividad(es)
                </span>
              </summary>
              <div className="ml-2 mt-1 border-l border-slate-700 pl-2">
                {hijos.map(renderNodoIndustria)}
              </div>
            </details>
          ) : (
            <div className="flex min-w-0 items-center gap-2 text-slate-300">
              <span className="shrink-0 font-mono font-bold text-cyan-400">
                {industria.codigo_scian}
              </span>
              <span
                className="min-w-0 flex-1 truncate"
                title={industria.descripcion_scian}
              >
                {industria.descripcion_scian}
              </span>
            </div>
          )}
        </div>
      </div>
    );
  }

  async function handleEjecutarAnalisis() {
    setErrorMsg("");
    setUltimaExportacion(null);
    setEstudioCargadoInfo(null);
    if (regionesSel.length === 0) {
      setErrorMsg("Marca al menos un estado o municipio participante.");
      return;
    }
    if (industriasSel.length === 0) {
      setErrorMsg("Marca al menos una industria SCIAN para el análisis.");
      return;
    }

    setCalculando(true);
    try {
      const res = await invoke<ResultadoAnalisisCAGR>("ejecutar_analisis_cagr", {
        solicitud: {
          cvegeos: regionesSel,
          codigos_scian: industriasSel,
          periodo_economico: periodoEconomico,
          indicador_cpv: indicadorCpv,
          usar_anio_fiscal: usarAnioFiscal,
          modo_padre_scian: modoPadreScian,
          modo_pte: modoPte,
        },
      });
      setResultado(res);
      onAnalisisRealizado();
      setConfiguracionVisible(false);
      setVistaTabla("CLUSTERS");
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setCalculando(false);
    }
  }

  async function handleGuardarEnBanco(exportarScnTrasGuardar = false) {
    setErrorMsg("");
    setMensajeBanco("");
    if (regionesSel.length === 0 || industriasSel.length === 0) {
      setErrorMsg(
        "Selecciona al menos una región y una industria SCIAN antes de guardar el estudio."
      );
      return;
    }
    const nombreFinal =
      nombreEstudio.trim() ||
      `Estudio CE ${periodoEconomico} (${industriasSel.slice(0, 2).join(", ")})`;

    setGuardandoBanco(true);
    try {
      const guardado = await invoke<RegistroBancoAnalisis>(
        "guardar_en_banco_analisis",
        {
          solicitud: {
            id: null,
            nombre: nombreFinal,
            autor: autorEstudio.trim(),
            descripcion: descripcionEstudio.trim(),
            configuracion: {
              cvegeos: regionesSel,
              codigos_scian: industriasSel,
              periodo_economico: periodoEconomico,
              indicador_cpv: indicadorCpv,
              usar_anio_fiscal: usarAnioFiscal,
              modo_padre_scian: modoPadreScian,
              modo_pte: modoPte,
              solo_clusters_positivos: soloClustersPositivos,
              descartar_incompletos: descartarIncompletos,
            },
          },
        }
      );

      if (exportarScnTrasGuardar) {
        const exp = await invoke<{
          ruta_archivo: string;
          nombre_archivo: string;
        }>("exportar_analisis_scn", { id: guardado.id });
        setMensajeBanco(
          `Guardado en el Banco y exportado como ${exp.nombre_archivo} (${exp.ruta_archivo}).`
        );
      } else {
        setMensajeBanco(
          `Estudio "${guardado.nombre}" guardado correctamente en el Banco de Análisis.`
        );
      }
      onPanelGuardarAbiertoChange(false);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setGuardandoBanco(false);
    }
  }

  async function handleExportarExcel(
    tipo: "COMPLETO" | "CLUSTERS" | "CAGR"
  ) {
    if (!resultado) return;
    setErrorMsg("");
    setExportando(tipo);
    try {
      const resp = await invoke<RespuestaExportacionExcel>(
        "exportar_analisis_excel",
        {
          solicitud: {
            tipo_exportacion: tipo,
            solo_clusters_positivos: soloClustersPositivos,
            descartar_incompletos: descartarIncompletos,
            resultado,
          },
        }
      );
      setUltimaExportacion(resp);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setExportando(null);
    }
  }

  async function handleAbrirRuta(ruta: string, soloCarpeta: boolean) {
    try {
      await invoke("abrir_ruta_sistema", { ruta, soloCarpeta });
    } catch (e) {
      setErrorMsg(String(e));
    }
  }

  const filasClustersFiltradas = useMemo(() => {
    if (!resultado) return [];
    const q = busquedaResultados.trim().toLowerCase();
    return resultado.filas_clusters.filter((f) => {
      if (soloClustersPositivos && !f.es_cluster) return false;
      if (descartarIncompletos && !f.datos_completos) return false;
      if (!q) return true;
      return (
        f.cvegeo.toLowerCase().includes(q) ||
        f.nomgeo.toLowerCase().includes(q) ||
        f.codigo_scian.toLowerCase().includes(q) ||
        f.codigo_padre.toLowerCase().includes(q) ||
        f.descripcion_scian.toLowerCase().includes(q) ||
        f.observacion.toLowerCase().includes(q)
      );
    });
  }, [
    resultado,
    busquedaResultados,
    soloClustersPositivos,
    descartarIncompletos,
  ]);

  const filasCagrFiltradas = useMemo(() => {
    if (!resultado) return [];
    const q = busquedaResultados.trim().toLowerCase();
    if (!q) return resultado.filas_cagr;
    return resultado.filas_cagr.filter(
      (f) =>
        f.cvegeo.toLowerCase().includes(q) ||
        f.nomgeo.toLowerCase().includes(q) ||
        f.metodo.toLowerCase().includes(q)
    );
  }, [resultado, busquedaResultados]);

  function exportarCsv() {
    if (!resultado) return;
    let csv = "";
    let filename = "";

    if (vistaTabla === "CLUSTERS") {
      filename = `especializacion_clusters_${resultado.anio_demografico}.csv`;
      csv =
        "CVEGEO,Ubicacion,SCIAN,Actividad_Sector,SCIAN_Padre,Ts,Ti,Es,Ei,PTE,Ks,Ki,Kc,Es_Cluster,Observacion\n";
      for (const r of filasClustersFiltradas) {
        csv += `"${r.cvegeo}","${r.nomgeo.replace(/"/g, '""')}","${r.codigo_scian}","${r.descripcion_scian.replace(/"/g, '""')}","${r.codigo_padre}",${r.ts},${r.ti},${r.es},${r.ei},${r.pte.toFixed(2)},${r.ks.toFixed(3)},${r.ki.toFixed(3)},${r.kc.toFixed(3)},"${r.es_cluster ? "Sí" : "No"}","${r.observacion.replace(/"/g, '""')}"\n`;
      }
    } else {
      filename = `analisis_cagr_pte_${resultado.anio_demografico}.csv`;
      csv =
        "CVEGEO,Region,Tipo,Anio_Censo_1,Poblacion_1,Anio_Censo_2,Poblacion_2,CAGR_Anual_Pct,Anio_Objetivo,PTE_Estimada,Metodo,Estatus\n";
      for (const r of filasCagrFiltradas) {
        csv += `"${r.cvegeo}","${r.nomgeo.replace(/"/g, '""')}","${r.es_estatal ? "Estatal" : "Municipal"}",${r.anio_censo_1},${r.poblacion_1},${r.anio_censo_2},${r.poblacion_2},${r.cagr_anual_pct.toFixed(6)},${r.periodo_objetivo},${r.poblacion_estimada.toFixed(2)},"${r.metodo}","${r.estatus}"\n`;
      }
    }

    const blob = new Blob(["\uFEFF" + csv], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = filename;
    a.click();
    URL.revokeObjectURL(url);
  }

  return (
    <div className="space-y-5">
      {panelGuardarAbierto && (
        <div
          id="panel-guardar-analisis"
          className="p-4 rounded-lg bg-[#0B0F17] border border-cyan-500/40 space-y-3"
        >
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-300">
              Guardar configuración en el Banco de Análisis
            </h3>
            <button
              onClick={() => onPanelGuardarAbiertoChange(false)}
              className="text-xs text-slate-400 hover:text-white"
            >
              Cerrar
            </button>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <input
              type="text"
              value={nombreEstudio}
              onChange={(e) => setNombreEstudio(e.target.value)}
              placeholder="Nombre del estudio (ej. Clústeres Jugueteros 2023)"
              className="bg-[#111726] border border-slate-700 rounded-lg px-3 py-2 text-xs text-white"
            />
            <input
              type="text"
              value={autorEstudio}
              onChange={(e) => setAutorEstudio(e.target.value)}
              placeholder="Autor / Institución (opcional)"
              className="bg-[#111726] border border-slate-700 rounded-lg px-3 py-2 text-xs text-white"
            />
          </div>

          <textarea
            value={descripcionEstudio}
            onChange={(e) => setDescripcionEstudio(e.target.value)}
            rows={2}
            placeholder="Notas metodológicas o hipótesis del estudio (opcional)..."
            className="w-full bg-[#111726] border border-slate-700 rounded-lg px-3 py-2 text-xs text-white"
          />

          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="text-[11px] font-mono text-slate-400">
              Guardará {regionesSel.length} región(es), {industriasSel.length}{" "}
              industria(s), CE {periodoEconomico} y filtros activos.
            </span>
            <div className="flex items-center gap-2">
              <button
                onClick={() => handleGuardarEnBanco(false)}
                disabled={guardandoBanco}
                className="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold"
              >
                {guardandoBanco ? "Guardando..." : "Guardar en Banco"}
              </button>
              <button
                onClick={() => handleGuardarEnBanco(true)}
                disabled={guardandoBanco}
                className="px-3.5 py-1.5 rounded-lg bg-cyan-600 hover:bg-cyan-500 disabled:opacity-40 text-white text-xs font-bold"
              >
                Guardar y Exportar .scn
              </button>
            </div>
          </div>
        </div>
      )}

      {estudioCargadoInfo && (
        <div className="p-3 rounded-lg bg-cyan-950/35 border border-cyan-500/40 text-xs space-y-1">
          <div className="flex flex-wrap items-center justify-between gap-2 text-cyan-200 font-semibold">
            <span>
              Estudio cargado y ejecutado desde el Banco:{" "}
              <strong className="text-white">{estudioCargadoInfo.nombre}</strong>
            </span>
            {onAbrirBanco && (
              <button
                onClick={onAbrirBanco}
                className="text-[11px] font-mono text-emerald-300 hover:underline"
              >
                Volver al Banco
              </button>
            )}
          </div>
          {estudioCargadoInfo.advertencias.length > 0 && (
            <div className="text-[11px] font-mono text-amber-300">
              Avisos durante la descarga previa:{" "}
              {estudioCargadoInfo.advertencias.join(" | ")}
            </div>
          )}
        </div>
      )}

      {mensajeBanco && (
        <div className="p-3 rounded-lg bg-emerald-950/40 border border-emerald-500/40 text-xs text-emerald-200 flex flex-wrap items-center justify-between gap-2">
          <span>{mensajeBanco}</span>
          {onAbrirBanco && (
            <button
              onClick={onAbrirBanco}
              className="text-[11px] font-mono text-cyan-300 hover:underline shrink-0"
            >
              Abrir Banco de Análisis →
            </button>
          )}
        </div>
      )}

      {errorMsg && (
        <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
          {errorMsg}
        </div>
      )}

      {/* PANEL DE CONFIGURACIÓN DEL ANÁLISIS */}
      <div
        id="panel-configuracion-analisis"
        className="overflow-hidden rounded-lg border border-slate-800 bg-[#111726]"
      >
        <div
          className="grid overflow-hidden transition-[grid-template-rows] duration-200 ease-in-out"
          style={{
            gridTemplateRows: configuracionVisible ? "1fr" : "0fr",
          }}
        >
          <div
            className="min-h-0 overflow-hidden"
            aria-hidden={!configuracionVisible}
            inert={!configuracionVisible}
          >
            <div className="space-y-4 p-5">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
          <div>
            <h2 className="text-sm font-bold text-white">
              Análisis de Especialización Económica y Detección de Clústeres
            </h2>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              onClick={() => cargarOpciones(false)}
              disabled={cargandoOpciones}
              className="px-3 py-2 rounded-lg bg-slate-900 border border-slate-700 hover:bg-slate-800 text-xs font-medium text-slate-200 flex items-center gap-1.5"
            >
              <RefreshIcon className="w-3.5 h-3.5 text-emerald-400" />
              <span>{cargandoOpciones ? "Cargando..." : "Actualizar BD"}</span>
            </button>

            <button
              onClick={handleEjecutarAnalisis}
              disabled={
                calculando ||
                regionesSel.length === 0 ||
                industriasSel.length === 0
              }
              className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-2 shadow"
            >
              <CheckCircleIcon className="w-4 h-4" />
              <span>
                {calculando
                  ? "Calculando..."
                  : `Ejecutar Análisis (${regionesSel.length} reg. × ${industriasSel.length} ind.)`}
              </span>
            </button>
          </div>
        </div>

        {/* FILA 1: PARÁMETROS DEL MODELO */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
          <div className="lg:col-span-6 bg-[#0B0F17] border border-slate-800 rounded-lg p-3.5 space-y-2.5">
            <div className="text-[11px] font-bold uppercase tracking-wider text-slate-300">
              Periodo Económico (SAIC)
            </div>
            {opciones.periodos_saic.length === 0 ? (
              <div className="text-xs text-amber-300 font-mono">
                Sin datos SAIC en SQLite. Descarga primero en el módulo SAIC.
              </div>
            ) : (
              <div className="flex flex-wrap gap-1.5">
                {opciones.periodos_saic.map((anio) => {
                  const act = periodoEconomico === anio;
                  return (
                    <button
                      key={anio}
                      onClick={() => handleCambiarPeriodo(anio)}
                      className={`px-3 py-1.5 rounded-lg border text-xs font-mono transition ${
                        act
                          ? "bg-emerald-600/20 border-emerald-500 text-white font-bold"
                          : "bg-[#111726] border-slate-800 text-slate-400 hover:border-slate-700"
                      }`}
                    >
                      CE {anio}
                    </button>
                  );
                })}
              </div>
            )}
            <label className="flex items-center gap-2 text-[11px] text-slate-300 cursor-pointer pt-1">
              <input
                type="checkbox"
                checked={usarAnioFiscal}
                onChange={(e) => setUsarAnioFiscal(e.target.checked)}
              />
              <span>
                Usar año fiscal para CAGR (
                <strong className="font-mono text-cyan-300">
                  {usarAnioFiscal ? periodoEconomico - 1 : periodoEconomico}
                </strong>
                )
              </span>
            </label>
          </div>

          <div className="lg:col-span-6 bg-[#0B0F17] border border-slate-800 rounded-lg p-3.5 space-y-2.5">
            <div className="text-[11px] font-bold uppercase tracking-wider text-slate-300">
              Base Demográfica (PTE) y Referencia
            </div>
            <div className="flex flex-wrap gap-1.5">
              {BASES_DEMOGRAFICAS.map((b) => {
                const act = indicadorCpv === b.id;
                return (
                  <button
                    key={b.id}
                    onClick={() => setIndicadorCpv(b.id)}
                    className={`px-2.5 py-1 rounded-lg border text-[11px] transition ${
                      act
                        ? "bg-cyan-600/20 border-cyan-500 text-white font-semibold"
                        : "bg-[#111726] border-slate-800 text-slate-400 hover:border-slate-700"
                    }`}
                  >
                    {b.label}
                  </button>
                );
              })}
            </div>
            <div className="flex flex-wrap gap-1.5 pt-1 border-t border-slate-800/80">
              {MODOS_PTE.map((m) => {
                const act = modoPte === m.id;
                return (
                  <button
                    key={m.id}
                    onClick={() => setModoPte(m.id)}
                    className={`px-2 py-1 rounded border text-[10px] font-mono transition ${
                      act
                        ? "bg-emerald-600/20 border-emerald-500 text-emerald-200 font-bold"
                        : "bg-[#111726] border-slate-800 text-slate-400 hover:border-slate-700"
                    }`}
                  >
                    {m.label}
                  </button>
                );
              })}
            </div>
          </div>

        </div>

        {/* FILA 2: SELECTORES DE REGIONES E INDUSTRIAS */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
          <div className="lg:col-span-4 space-y-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Estados / Municipios Participantes ({regionesSel.length} sel.)
              </h3>
              <div className="flex flex-wrap items-center gap-1">
                <button
                  onClick={() => agregarRegionesVisibles("TODAS")}
                  className="px-2 py-1 rounded bg-slate-900 border border-slate-700 text-[10px] font-mono text-emerald-300 hover:bg-slate-800"
                >
                  + Visibles
                </button>
                <button
                  onClick={() => agregarRegionesVisibles("ESTATALES")}
                  className="px-2 py-1 rounded bg-slate-900 border border-slate-700 text-[10px] font-mono text-cyan-300 hover:bg-slate-800"
                >
                  + Estatales
                </button>
                <button
                  onClick={() => agregarRegionesVisibles("MUNICIPALES")}
                  className="px-2 py-1 rounded bg-slate-900 border border-slate-700 text-[10px] font-mono text-cyan-300 hover:bg-slate-800"
                >
                  + Municipios
                </button>
                {regionesSel.length > 0 && (
                  <button
                    onClick={() => setRegionesSel([])}
                    className="px-2 py-1 rounded bg-slate-900 border border-slate-700 text-[10px] font-mono text-rose-300 hover:bg-slate-800"
                  >
                    Limpiar
                  </button>
                )}
              </div>
            </div>

            <div className="flex gap-2">
              <select
                value={entidadFiltro}
                onChange={(e) => setEntidadFiltro(e.target.value)}
                className="bg-[#0B0F17] border border-slate-700 rounded-lg px-2.5 py-1.5 text-xs text-white max-w-[200px]"
              >
                <option value="TODAS">
                  Todos los estados ({opciones.entidades.length})
                </option>
                {opciones.entidades.map((e) => (
                  <option key={e.cve_ent} value={e.cve_ent}>
                    {e.cve_ent} - {e.nomgeo} ({e.total_regiones})
                  </option>
                ))}
              </select>

              <input
                type="text"
                value={busquedaRegion}
                onChange={(e) => setBusquedaRegion(e.target.value)}
                placeholder="Buscar clave o municipio..."
                className="flex-1 bg-[#0B0F17] border border-slate-700 rounded-lg px-3 py-1.5 text-xs text-white"
              />
            </div>

            <div className="max-h-60 overflow-y-auto space-y-1 bg-[#0B0F17] p-2.5 rounded-lg border border-slate-800">
              {regionesVisibles.length === 0 ? (
                <div className="p-6 text-center text-xs text-slate-500 font-mono">
                  No hay estados ni municipios descargados en SQLite todavía.
                </div>
              ) : (
                regionesVisibles.map((r) => {
                  const sel = regionesSel.includes(r.cvegeo);
                  const tieneCagrListo = r.periodos_cpv.length >= 2;
                  const tieneSaicPeriodo =
                    r.periodos_saic.includes(periodoEconomico);

                  return (
                    <label
                      key={r.cvegeo}
                      className={`flex items-center justify-between gap-2 px-2.5 py-1.5 rounded text-xs cursor-pointer border ${
                        sel
                          ? "bg-emerald-950/30 border-emerald-500/40 text-white"
                          : "border-transparent text-slate-300 hover:bg-slate-900"
                      }`}
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        <input
                          type="checkbox"
                          checked={sel}
                          onChange={() => toggleRegion(r.cvegeo)}
                        />
                        <span className="font-mono text-[11px] font-bold text-emerald-400 shrink-0">
                          {r.cvegeo}
                        </span>
                        <span className="truncate">
                          {r.nomgeo}
                          {r.es_estatal ? " (Estatal)" : ""}
                        </span>
                      </div>

                      <div className="flex items-center gap-1 shrink-0">
                        <span
                          title={`Censos CPV: ${r.periodos_cpv.join(", ") || "Ninguno"}`}
                          className={`px-1.5 py-0.5 rounded text-[9px] font-mono ${
                            tieneCagrListo
                              ? "bg-emerald-500/15 text-emerald-300"
                              : "bg-amber-500/15 text-amber-300"
                          }`}
                        >
                          {r.periodos_cpv.length} CPV
                        </span>
                        <span
                          className={`px-1.5 py-0.5 rounded text-[9px] font-mono ${
                            tieneSaicPeriodo
                              ? "bg-cyan-500/15 text-cyan-300"
                              : "bg-slate-800 text-slate-500"
                          }`}
                        >
                          {tieneSaicPeriodo
                            ? `CE ${periodoEconomico}`
                            : "Sin SAIC"}
                        </span>
                      </div>
                    </label>
                  );
                })
              )}
            </div>
          </div>

          <div className="lg:col-span-8 space-y-2.5">
            <div className="flex min-h-7 flex-wrap items-center justify-between gap-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                Actividades económicas SCIAN ({industriasSel.length} sel.)
              </h3>
              <div className="h-7 w-36 shrink-0">
                {industriasSel.length > 0 && (
                  <button
                    onClick={() => setIndustriasSel([])}
                    className="h-full w-full rounded-lg border border-slate-700 bg-slate-900 px-2.5 text-[10px] font-mono text-rose-300 hover:bg-slate-800"
                  >
                    Limpiar selección
                  </button>
                )}
              </div>
            </div>

            <div className="space-y-2">
              <div className="flex flex-wrap gap-2">
                <select
                  value={nivelScianFiltro}
                  onChange={(e) => setNivelScianFiltro(Number(e.target.value))}
                  className="bg-[#0B0F17] border border-slate-700 rounded-lg px-2.5 py-2 text-xs text-white"
                  aria-label="Filtrar actividades por nivel SCIAN"
                >
                  <option value={0}>Todos los niveles</option>
                  {[2, 3, 4, 5, 6].map((nivel) => (
                    <option key={nivel} value={nivel}>
                      {nivel} dígitos
                    </option>
                  ))}
                </select>

                <input
                  type="search"
                  value={busquedaIndustria}
                  onChange={(e) => setBusquedaIndustria(e.target.value)}
                  placeholder="Buscar por código o nombre de actividad..."
                  className="min-w-[220px] flex-1 bg-[#0B0F17] border border-slate-700 rounded-lg px-3 py-2 text-xs text-white"
                  aria-label="Buscar actividad económica por nombre o código"
                />
                {(busquedaIndustria.trim() !== "" || nivelScianFiltro > 0) && (
                  <button
                    onClick={marcarIndustriasVisibles}
                    disabled={
                      industriasVisibles.length === 0 ||
                      industriasVisibles.every((it) => {
                        const estado = estadosSeleccionIndustrias.get(
                          it.codigo_scian
                        );
                        return estado
                          ? estado.seleccionadas === estado.total
                          : codigosIndustriasSeleccionadas.has(
                              it.codigo_scian
                            );
                      })
                    }
                    className="rounded-lg border border-slate-700 bg-slate-900 px-2.5 py-2 text-[10px] font-mono text-emerald-300 hover:bg-slate-800 disabled:opacity-40"
                  >
                    Agregar coincidencias ({industriasVisibles.length})
                  </button>
                )}
              </div>

              <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
                <div className="order-2 space-y-1 md:order-1 md:col-span-4">
                  <h4 className="text-[11px] font-semibold text-slate-300">
                    Actividades seleccionadas ({industriasSel.length})
                  </h4>
                  <div className="max-h-80 min-h-24 space-y-1 overflow-y-auto rounded-lg border border-slate-800 bg-[#0B0F17] p-2">
                    {industriasSeleccionadas.length === 0 ? (
                      <p className="p-2 text-xs text-slate-500">
                        Aún no hay actividades seleccionadas.
                      </p>
                    ) : (
                      industriasSeleccionadas.map(({ codigo, descripcion }) => (
                        <div
                          key={codigo}
                          className="flex min-w-0 items-center gap-2 rounded border border-emerald-500/30 bg-emerald-950/20 px-2 py-1.5 text-[10px] text-emerald-100"
                        >
                          <span className="shrink-0 font-mono font-bold text-cyan-300">
                            {codigo}
                          </span>
                          <span
                            className="min-w-0 flex-1 truncate"
                            title={descripcion}
                          >
                            {descripcion ?? "Actividad guardada"}
                          </span>
                          <button
                            type="button"
                            onClick={() =>
                              establecerSeleccionSubarbol(codigo, false)
                            }
                            aria-label={`Quitar actividad ${codigo}`}
                            className="shrink-0 text-rose-300 hover:text-rose-200"
                          >
                            ×
                          </button>
                        </div>
                      ))
                    )}
                  </div>
                </div>

                <div className="order-1 space-y-1 md:order-2 md:col-span-8">
                  <h4 className="text-[11px] font-semibold text-slate-300">
                    Catálogo de actividades
                  </h4>
                  <div className="max-h-80 min-h-24 overflow-y-auto rounded-lg border border-slate-800 bg-[#0B0F17] p-2">
                    {industriasDelPeriodo.length === 0 ? (
                      <p className="p-4 text-center text-xs text-slate-500">
                        No hay actividades disponibles para CE {periodoEconomico}.
                      </p>
                    ) : arbolIndustriasVisible.length === 0 ? (
                      <p className="p-4 text-center text-xs text-slate-500">
                        No se encontraron actividades con esos filtros.
                      </p>
                    ) : (
                      arbolIndustriasVisible.map(renderNodoIndustria)
                    )}
                  </div>
                </div>
              </div>
              <p className="text-[11px] text-slate-500">
                Expande los niveles SCIAN para explorar las actividades y marcar
                las que quieras incluir.
              </p>
            </div>
          </div>
        </div>
            </div>
          </div>
        </div>
        {resultado && (
          <div className="flex justify-end border-t border-slate-800 p-3">
            <button
              type="button"
              onClick={() => setConfiguracionVisible((visible) => !visible)}
              aria-expanded={configuracionVisible}
              aria-controls="panel-configuracion-analisis"
              className="flex items-center gap-2 rounded-lg border border-cyan-500/60 bg-[#111726] px-4 py-2.5 text-xs font-semibold text-cyan-100 transition hover:bg-slate-800"
            >
              <ChevronRightIcon expanded={configuracionVisible} />
              {configuracionVisible
                ? "Ocultar configuración"
                : "Mostrar configuración"}
            </button>
          </div>
        )}
      </div>

      {/* PANEL DE RESULTADOS */}
      {resultado && (
        <div
          ref={resultadosRef}
          className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-4"
        >
          {/* KPIs */}
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
            <div className="p-3.5 rounded-lg bg-[#0B0F17] border border-emerald-500/30">
              <div className="text-[10px] font-mono uppercase text-slate-400">
                Clústeres Detectados (Sí)
              </div>
              <div className="text-xl font-mono font-bold text-emerald-400 mt-1">
                {resultado.total_clusters_detectados}{" "}
                <span className="text-xs font-normal text-slate-400">
                  / {resultado.total_validos} válidos
                </span>
              </div>
              <div className="text-[11px] text-slate-400">
                Cumplen Kc &gt; 1 y Ks &gt; Ki
              </div>
            </div>

            <div className="p-3.5 rounded-lg bg-[#0B0F17] border border-slate-800">
              <div className="text-[10px] font-mono uppercase text-slate-400">
                Corte Temporal Aplicado
              </div>
              <div className="text-lg font-mono font-bold text-cyan-300 mt-1">
                CE {resultado.periodo_economico}{" "}
                <span className="text-xs font-normal text-slate-400">
                  (PTE {resultado.anio_demografico})
                </span>
              </div>
              <div className="text-[11px] text-slate-400 truncate">
                {resultado.modo_pte_label}
              </div>
            </div>

            <div className="p-3.5 rounded-lg bg-[#0B0F17] border border-slate-800">
              <div className="text-[10px] font-mono uppercase text-slate-400">
                Auditoría de Registros
              </div>
              <div className="text-lg font-mono font-bold text-white mt-1">
                {resultado.total_validos} completos
              </div>
              <div className="text-[11px] text-amber-300">
                {resultado.total_descartados_incompletos} incompletos / Art. 38
              </div>
            </div>

            <div className="p-3.5 rounded-lg bg-[#0B0F17] border border-slate-800">
              <div className="text-[10px] font-mono uppercase text-slate-400">
                Masa del Sector Evaluado
              </div>
              <div className="text-lg font-mono font-bold text-white mt-1">
                {resultado.total_personal_ocupado.toLocaleString("es-MX")}{" "}
                <span className="text-xs font-normal text-slate-400">Ts</span>
              </div>
              <div className="text-[11px] text-emerald-300 font-mono">
                {resultado.total_unidades_economicas.toLocaleString("es-MX")} Es
              </div>
            </div>
          </div>

          {/* BARRA DE EXPORTACIÓN ESTILIZADA A EXCEL (.XLSX) */}
          <div className="p-3.5 rounded-lg bg-[#0B0F17] border border-emerald-500/30 flex flex-wrap items-center justify-between gap-3">
            <div>
              <div className="text-xs font-bold text-white">
                Exportar Reportes Estilizados (Excel .xlsx)
              </div>
              <div className="text-[11px] text-slate-400">
                Encabezados agrupados por color según tipo y conclusiones
                resaltadas. Guardado en{" "}
                <span className="font-mono text-emerald-300">
                  Descargas\SENA-Censal
                </span>
                .
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <button
                onClick={() => handleExportarExcel("COMPLETO")}
                disabled={exportando !== null}
                className="px-3.5 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-1.5 shadow"
              >
                <DownloadIcon className="w-3.5 h-3.5" />
                <span>
                  {exportando === "COMPLETO"
                    ? "Generando..."
                    : "Reporte Completo (.xlsx)"}
                </span>
              </button>

              <button
                onClick={() => handleExportarExcel("CLUSTERS")}
                disabled={exportando !== null}
                className="px-3 py-2 rounded-lg bg-indigo-600/25 border border-indigo-500/50 hover:bg-indigo-600/40 disabled:opacity-40 text-indigo-200 text-xs font-semibold flex items-center gap-1.5"
              >
                <DownloadIcon className="w-3.5 h-3.5" />
                <span>
                  {exportando === "CLUSTERS"
                    ? "Generando..."
                    : "Solo Análisis (.xlsx)"}
                </span>
              </button>

              <button
                onClick={() => handleExportarExcel("CAGR")}
                disabled={exportando !== null}
                className="px-3 py-2 rounded-lg bg-cyan-600/25 border border-cyan-500/50 hover:bg-cyan-600/40 disabled:opacity-40 text-cyan-200 text-xs font-semibold flex items-center gap-1.5"
              >
                <DownloadIcon className="w-3.5 h-3.5" />
                <span>
                  {exportando === "CAGR"
                    ? "Generando..."
                    : "Solo Extrapolación (.xlsx)"}
                </span>
              </button>
            </div>
          </div>

          {ultimaExportacion && (
            <div className="p-3.5 rounded-lg bg-emerald-950/35 border border-emerald-500/40 flex flex-wrap items-center justify-between gap-3">
              <div className="space-y-0.5 min-w-0">
                <div className="text-xs font-bold text-emerald-300 flex items-center gap-1.5">
                  <CheckCircleIcon className="w-4 h-4 shrink-0" />
                  <span>
                    Exportado: {ultimaExportacion.nombre_archivo} (
                    {ultimaExportacion.filas_exportadas} filas • Hojas:{" "}
                    {ultimaExportacion.hojas_creadas.join(", ")})
                  </span>
                </div>
                <div className="text-[11px] font-mono text-slate-300 truncate">
                  {ultimaExportacion.ruta_archivo}
                </div>
              </div>

              <div className="flex items-center gap-2 shrink-0">
                <button
                  onClick={() =>
                    handleAbrirRuta(ultimaExportacion.ruta_archivo, false)
                  }
                  className="px-3 py-1.5 rounded bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-semibold"
                >
                  Abrir en Excel
                </button>
                <button
                  onClick={() =>
                    handleAbrirRuta(ultimaExportacion.ruta_archivo, true)
                  }
                  className="px-3 py-1.5 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 text-slate-200 text-xs font-medium"
                >
                  Ver en carpeta
                </button>
              </div>
            </div>
          )}

          {/* Fórmulas del modelo */}
          <div className="px-3.5 py-2.5 rounded-lg bg-[#0B0F17] border border-slate-800/80 text-[11px] font-mono text-slate-300 flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-3">
              <span>
                <strong className="text-emerald-400">Ks (CULS)</strong> = Ts / Es
              </span>
              <span>•</span>
              <span>
                <strong className="text-cyan-400">Ki (CULI)</strong> = Ti / Ei
              </span>
              <span>•</span>
              <span>
                <strong className="text-amber-300">Kc (CC)</strong> = (Ts / Ti) /
                (Ti / PTE)
              </span>
            </div>
            <span className="text-emerald-300">
              ¿Es Clúster? = Sí si Kc &gt; 1 y Ks &gt; Ki
            </span>
          </div>

          {/* Sub-pestañas y filtros */}
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
            <div className="flex items-center gap-2">
              <button
                onClick={() => setVistaTabla("CLUSTERS")}
                className={`px-3 py-1.5 rounded-lg text-xs font-semibold border transition ${
                  vistaTabla === "CLUSTERS"
                    ? "bg-emerald-600/20 border-emerald-500 text-white"
                    : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                }`}
              >
                Tabla de Especialización y Clústeres (
                {filasClustersFiltradas.length})
              </button>
              <button
                onClick={() => setVistaTabla("CAGR")}
                className={`px-3 py-1.5 rounded-lg text-xs font-semibold border transition ${
                  vistaTabla === "CAGR"
                    ? "bg-emerald-600/20 border-emerald-500 text-white"
                    : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                }`}
              >
                Extrapolación Poblacional CAGR ({filasCagrFiltradas.length})
              </button>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {vistaTabla === "CLUSTERS" && (
                <>
                  <label className="flex items-center gap-1.5 text-xs text-emerald-300 cursor-pointer bg-[#0B0F17] border border-emerald-500/30 rounded px-2.5 py-1.5">
                    <input
                      type="checkbox"
                      checked={soloClustersPositivos}
                      onChange={(e) =>
                        setSoloClustersPositivos(e.target.checked)
                      }
                    />
                    <span>Solo Clústeres (Sí)</span>
                  </label>

                  <label className="flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer bg-[#0B0F17] border border-slate-700 rounded px-2.5 py-1.5">
                    <input
                      type="checkbox"
                      checked={descartarIncompletos}
                      onChange={(e) =>
                        setDescartarIncompletos(e.target.checked)
                      }
                    />
                    <span>Descartar incompletos</span>
                  </label>
                </>
              )}

              <input
                type="text"
                value={busquedaResultados}
                onChange={(e) => setBusquedaResultados(e.target.value)}
                placeholder="Filtrar ubicación o clave..."
                className="bg-[#0B0F17] border border-slate-700 rounded px-3 py-1.5 text-xs text-white w-44"
              />

              <button
                onClick={exportarCsv}
                className="px-3 py-1.5 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 text-xs text-slate-300 flex items-center gap-1.5"
              >
                <DownloadIcon className="w-3.5 h-3.5" />
                <span>CSV</span>
              </button>
            </div>
          </div>

          {/* TABLA 1: ESPECIALIZACIÓN Y CLÚSTERES */}
          {vistaTabla === "CLUSTERS" ? (
            <div className="overflow-x-auto max-h-[500px]">
              <table className="w-full text-left border-collapse text-xs">
                <thead className="bg-[#0B0F17] text-slate-400 font-mono uppercase sticky top-0">
                  <tr>
                    <th className="p-2.5 border-b border-slate-800">
                      Ubicación
                    </th>
                    <th className="p-2.5 border-b border-slate-800">
                      SCIAN / Padre
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Ts
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Ti
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Es
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Ei
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Ks
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Ki
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Kc
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-center">
                      ¿Es Clúster?
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {filasClustersFiltradas.length === 0 ? (
                    <tr>
                      <td
                        colSpan={10}
                        className="p-10 text-center text-slate-500 font-mono"
                      >
                        No hay registros que cumplan los filtros actuales. Si
                        aparecen descartados, desmarca "Descartar incompletos"
                        para ver el motivo de auditoría.
                      </td>
                    </tr>
                  ) : (
                    filasClustersFiltradas.map((r, idx) => (
                      <tr
                        key={`${r.cvegeo}-${r.codigo_scian}-${idx}`}
                        className={`hover:bg-slate-900/60 ${
                          r.es_cluster ? "bg-emerald-950/10" : ""
                        }`}
                      >
                        <td className="p-2.5">
                          <div className="font-medium text-slate-100">
                            {r.nomgeo}
                          </div>
                          <div className="font-mono text-[10px] text-slate-500">
                            {r.cvegeo} • PTE:{" "}
                            {r.pte > 0
                              ? Math.round(r.pte).toLocaleString("es-MX")
                              : "0"}
                          </div>
                        </td>
                        <td className="p-2.5">
                          <div className="font-mono text-[11px]">
                            <span className="font-bold text-cyan-400">
                              {r.codigo_scian}
                            </span>
                            <span className="text-slate-500 mx-1">/</span>
                            <span className="text-slate-400">
                              {r.codigo_padre}
                            </span>
                          </div>
                          <div
                            className="text-[10px] text-slate-400 truncate max-w-[180px]"
                            title={r.descripcion_scian}
                          >
                            {r.descripcion_scian}
                          </div>
                        </td>
                        <td className="p-2.5 font-mono text-right text-white">
                          {r.ts.toLocaleString("es-MX")}
                        </td>
                        <td className="p-2.5 font-mono text-right text-slate-300">
                          {r.ti.toLocaleString("es-MX")}
                        </td>
                        <td className="p-2.5 font-mono text-right text-emerald-300">
                          {r.es.toLocaleString("es-MX")}
                        </td>
                        <td className="p-2.5 font-mono text-right text-slate-300">
                          {r.ei.toLocaleString("es-MX")}
                        </td>
                        <td
                          className={`p-2.5 font-mono text-right font-semibold ${
                            r.cumple_cul ? "text-emerald-300" : "text-slate-300"
                          }`}
                        >
                          {r.ks.toFixed(3)}
                        </td>
                        <td className="p-2.5 font-mono text-right text-slate-300">
                          {r.ki.toFixed(3)}
                        </td>
                        <td
                          className={`p-2.5 font-mono text-right font-bold ${
                            r.cumple_kc ? "text-amber-300" : "text-slate-400"
                          }`}
                        >
                          {r.datos_completos
                            ? r.kc.toLocaleString("es-MX", {
                                minimumFractionDigits: 3,
                                maximumFractionDigits: 3,
                              })
                            : "—"}
                        </td>
                        <td className="p-2.5 text-center" title={r.observacion}>
                          {!r.datos_completos ? (
                            <span className="inline-block whitespace-nowrap px-2 py-0.5 rounded text-[10px] font-mono bg-amber-500/15 text-amber-300 border border-amber-500/30">
                              {r.es_confidencial ? "Art. 38" : "Incompleto"}
                            </span>
                          ) : r.es_cluster ? (
                            <span className="px-2.5 py-0.5 rounded text-[11px] font-mono font-bold bg-emerald-500/20 text-emerald-300 border border-emerald-500/40">
                              Sí
                            </span>
                          ) : (
                            <span className="px-2.5 py-0.5 rounded text-[11px] font-mono bg-slate-800 text-slate-400">
                              No
                            </span>
                          )}
                          {!r.datos_completos && (
                            <div className="text-[9px] text-amber-300/80 mt-0.5 max-w-[140px] mx-auto truncate">
                              {r.observacion}
                            </div>
                          )}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          ) : (
            /* TABLA 2: EXTRAPOLACIÓN POBLACIONAL CAGR */
            <div className="overflow-x-auto max-h-[500px]">
              <table className="w-full text-left border-collapse text-xs">
                <thead className="bg-[#0B0F17] text-slate-400 font-mono uppercase sticky top-0">
                  <tr>
                    <th className="p-2.5 border-b border-slate-800">CVEGEO</th>
                    <th className="p-2.5 border-b border-slate-800">Región</th>
                    <th className="p-2.5 border-b border-slate-800 text-center">
                      Censo 1 (t₁)
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Pob. 1 (P₁)
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-center">
                      Censo 2 (t₂)
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Pob. 2 (P₂)
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      CAGR Anual
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      PTE Est. ({resultado.anio_demografico})
                    </th>
                    <th className="p-2.5 border-b border-slate-800">Método</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {filasCagrFiltradas.map((r) => (
                    <tr key={r.cvegeo} className="hover:bg-slate-900/60">
                      <td className="p-2.5 font-mono font-bold text-emerald-400">
                        {r.cvegeo}
                      </td>
                      <td className="p-2.5 text-slate-200">{r.nomgeo}</td>
                      <td className="p-2.5 font-mono text-center text-slate-300">
                        {r.anio_censo_1 || "—"}
                      </td>
                      <td className="p-2.5 font-mono text-right text-slate-300">
                        {r.poblacion_1 > 0
                          ? Math.round(r.poblacion_1).toLocaleString("es-MX")
                          : "—"}
                      </td>
                      <td className="p-2.5 font-mono text-center text-slate-300">
                        {r.anio_censo_2 || "—"}
                      </td>
                      <td className="p-2.5 font-mono text-right text-slate-300">
                        {r.poblacion_2 > 0
                          ? Math.round(r.poblacion_2).toLocaleString("es-MX")
                          : "—"}
                      </td>
                      <td
                        className={`p-2.5 font-mono text-right font-bold ${
                          r.cagr_anual_pct > 0
                            ? "text-emerald-400"
                            : r.cagr_anual_pct < 0
                              ? "text-rose-400"
                              : "text-slate-400"
                        }`}
                      >
                        {r.cagr_anual_pct >= 0 ? "+" : ""}
                        {r.cagr_anual_pct.toFixed(3)}%
                      </td>
                      <td className="p-2.5 font-mono text-right font-bold text-cyan-300">
                        {r.poblacion_estimada > 0
                          ? Math.round(r.poblacion_estimada).toLocaleString(
                              "es-MX"
                            )
                          : "0"}
                      </td>
                      <td className="p-2.5">
                        <span
                          title={r.estatus}
                          className={`px-2 py-0.5 rounded text-[10px] font-mono ${
                            r.estatus === "Sincronizado"
                              ? "bg-emerald-500/15 text-emerald-300"
                              : "bg-amber-500/15 text-amber-300 border border-amber-500/30"
                          }`}
                        >
                          {r.metodo}
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}

        </div>
      )}
    </div>
  );
}