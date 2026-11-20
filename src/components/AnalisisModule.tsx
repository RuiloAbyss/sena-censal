import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CheckCircleIcon, DownloadIcon, RefreshIcon } from "./Icons";

interface Props {
  versionDatos?: number;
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

interface FilaMatrizAnalisis {
  cvegeo: string;
  cve_ent: string;
  nomgeo: string;
  codigo_scian: string;
  descripcion_scian: string;
  periodo_economico: number;
  poblacion_estimada: number;
  cagr_anual_pct: number;
  unidades_economicas: number;
  personal_ocupado: number;
  po_por_mil_hab: number;
  es_confidencial: boolean;
  tiene_dato_saic: boolean;
}

interface ResultadoAnalisisCAGR {
  periodo_economico: number;
  indicador_cpv_label: string;
  regiones_participantes: number;
  regiones_sincronizadas: number;
  regiones_con_advertencia: number;
  poblacion_total_estimada: number;
  total_unidades_economicas: number;
  total_personal_ocupado: number;
  filas_cagr: FilaPoblacionCAGR[];
  filas_matriz: FilaMatrizAnalisis[];
}

const BASES_DEMOGRAFICAS = [
  { id: "1002000001", label: "Población total" },
  { id: "EDAD_LABORAL", label: "Edad laboral (15 a 64 años)" },
  { id: "1002000002", label: "Población hombres" },
  { id: "1002000003", label: "Población mujeres" },
];

export default function AnalisisModule({ versionDatos = 0 }: Props) {
  const [opciones, setOpciones] = useState<OpcionesAnalisis>({
    entidades: [],
    regiones: [],
    periodos_saic: [],
    industrias: [],
  });
  const [cargandoOpciones, setCargandoOpciones] = useState(false);

  // Parámetros del análisis
  const [periodoEconomico, setPeriodoEconomico] = useState<number>(2019);
  const [indicadorCpv, setIndicadorCpv] = useState<string>("1002000001");
  const [entidadFiltro, setEntidadFiltro] = useState<string>("TODAS");
  const [busquedaRegion, setBusquedaRegion] = useState<string>("");
  const [regionesSel, setRegionesSel] = useState<string[]>([]);

  const [nivelScianFiltro, setNivelScianFiltro] = useState<number>(0);
  const [busquedaIndustria, setBusquedaIndustria] = useState<string>("");
  const [industriasSel, setIndustriasSel] = useState<string[]>([]);

  // Resultados
  const [calculando, setCalculando] = useState(false);
  const [errorMsg, setErrorMsg] = useState("");
  const [resultado, setResultado] = useState<ResultadoAnalisisCAGR | null>(null);
  const [vistaTabla, setVistaTabla] = useState<"CAGR" | "MATRIZ">("CAGR");
  const [soloConActividadSaic, setSoloConActividadSaic] = useState(false);
  const [busquedaResultados, setBusquedaResultados] = useState("");

  async function cargarOpciones() {
    setCargandoOpciones(true);
    setErrorMsg("");
    try {
      const data = await invoke<OpcionesAnalisis>("obtener_opciones_analisis");
      setOpciones(data);
      if (data.periodos_saic.length > 0) {
        setPeriodoEconomico((prev) =>
          data.periodos_saic.includes(prev) ? prev : data.periodos_saic[0]
        );
      }
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setCargandoOpciones(false);
    }
  }

  useEffect(() => {
    cargarOpciones();
  }, [versionDatos]);

  // Regiones visibles en el selector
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

  // Industrias disponibles para el periodo económico activo
  const industriasDelPeriodo = useMemo(
    () => opciones.industrias.filter((i) => i.periodo === periodoEconomico),
    [opciones.industrias, periodoEconomico]
  );

  // Limpiar selecciones de industrias que no existan en el nuevo periodo
  useEffect(() => {
    const setValidas = new Set(industriasDelPeriodo.map((i) => i.codigo_scian));
    setIndustriasSel((prev) => prev.filter((c) => setValidas.has(c)));
  }, [industriasDelPeriodo]);

  const industriasVisibles = useMemo(() => {
    const q = busquedaIndustria.trim().toLowerCase();
    return industriasDelPeriodo.filter((it) => {
      if (nivelScianFiltro > 0 && it.nivel !== nivelScianFiltro) return false;
      if (!q) return true;
      return (
        it.codigo_scian.toLowerCase().includes(q) ||
        it.descripcion_scian.toLowerCase().includes(q)
      );
    });
  }, [industriasDelPeriodo, nivelScianFiltro, busquedaIndustria]);

  function toggleRegion(cvegeo: string) {
    setRegionesSel((prev) =>
      prev.includes(cvegeo)
        ? prev.filter((g) => g !== cvegeo)
        : [...prev, cvegeo]
    );
  }

  function toggleIndustria(cod: string) {
    setIndustriasSel((prev) =>
      prev.includes(cod) ? prev.filter((c) => c !== cod) : [...prev, cod]
    );
  }

  function agregarRegionesVisibles(modo: "TODAS" | "ESTATALES" | "MUNICIPALES") {
    const filtradas = regionesVisibles.filter((r) => {
      if (modo === "ESTATALES") return r.es_estatal;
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
      for (const it of industriasVisibles) set.add(it.codigo_scian);
      return Array.from(set).sort();
    });
  }

  async function handleEjecutarAnalisis() {
    setErrorMsg("");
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
        },
      });
      setResultado(res);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setCalculando(false);
    }
  }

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

  const filasMatrizFiltradas = useMemo(() => {
    if (!resultado) return [];
    const q = busquedaResultados.trim().toLowerCase();
    return resultado.filas_matriz.filter((f) => {
      if (
        soloConActividadSaic &&
        f.unidades_economicas <= 0 &&
        f.personal_ocupado <= 0
      ) {
        return false;
      }
      if (!q) return true;
      return (
        f.cvegeo.toLowerCase().includes(q) ||
        f.nomgeo.toLowerCase().includes(q) ||
        f.codigo_scian.toLowerCase().includes(q) ||
        f.descripcion_scian.toLowerCase().includes(q)
      );
    });
  }, [resultado, busquedaResultados, soloConActividadSaic]);

  function exportarCsv() {
    if (!resultado) return;
    let csv = "";
    let filename = "";

    if (vistaTabla === "CAGR") {
      filename = `analisis_cagr_cpv_${resultado.periodo_economico}.csv`;
      csv =
        "CVEGEO,Region,Tipo,Anio_Censo_1,Poblacion_1,Anio_Censo_2,Poblacion_2,CAGR_Anual_Pct,Periodo_Objetivo,Poblacion_Estimada,Metodo,Estatus\n";
      for (const r of filasCagrFiltradas) {
        csv += `"${r.cvegeo}","${r.nomgeo.replace(/"/g, '""')}","${r.es_estatal ? "Estatal" : "Municipal"}",${r.anio_censo_1},${r.poblacion_1},${r.anio_censo_2},${r.poblacion_2},${r.cagr_anual_pct.toFixed(6)},${r.periodo_objetivo},${r.poblacion_estimada.toFixed(2)},"${r.metodo}","${r.estatus}"\n`;
      }
    } else {
      filename = `analisis_matriz_cagr_saic_${resultado.periodo_economico}.csv`;
      csv =
        "CVEGEO,Region,Codigo_SCIAN,Actividad_Economica,Periodo_Economico,Poblacion_Estimada_CAGR,CAGR_Anual_Pct,Unidades_Economicas,Personal_Ocupado,PO_por_1000_Hab,Estatus\n";
      for (const r of filasMatrizFiltradas) {
        const estatus = r.es_confidencial
          ? "Reservado Art.38"
          : r.tiene_dato_saic
            ? "Publico"
            : "Sin dato SAIC";
        csv += `"${r.cvegeo}","${r.nomgeo.replace(/"/g, '""')}","${r.codigo_scian}","${r.descripcion_scian.replace(/"/g, '""')}",${r.periodo_economico},${r.poblacion_estimada.toFixed(2)},${r.cagr_anual_pct.toFixed(6)},${r.unidades_economicas},${r.personal_ocupado},${r.po_por_mil_hab.toFixed(4)},"${estatus}"\n`;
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
      {/* CABECERA */}
      <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
          <div>
            <h2 className="text-sm font-bold text-white">
              Análisis Regional — Paso 1: Sincronización Demográfica (CAGR)
            </h2>
            <p className="text-xs text-slate-400 mt-0.5">
              Extrapola o interpola la población al año del Censo Económico usando
              los <strong>2 censos CPV más próximos</strong> para las regiones e
              industrias participantes.
            </p>
          </div>

          <div className="flex items-center gap-2">
            <button
              onClick={cargarOpciones}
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
                  ? "Calculando CAGR..."
                  : `Calcular CAGR (${regionesSel.length} reg. × ${industriasSel.length} ind.)`}
              </span>
            </button>
          </div>
        </div>

        {errorMsg && (
          <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
            {errorMsg}
          </div>
        )}

        {/* FILA 1: PERIODO ECONÓMICO Y BASE DEMOGRÁFICA */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
          <div className="lg:col-span-6 bg-[#0B0F17] border border-slate-800 rounded-lg p-3.5 space-y-2">
            <div className="text-[11px] font-bold uppercase tracking-wider text-slate-300">
              1. Periodo Económico (SAIC descargado)
            </div>
            {opciones.periodos_saic.length === 0 ? (
              <div className="text-xs text-amber-300 font-mono">
                Aún no hay datos SAIC en SQLite. Descarga primero en el módulo SAIC.
              </div>
            ) : (
              <div className="flex flex-wrap gap-1.5">
                {opciones.periodos_saic.map((anio) => {
                  const act = periodoEconomico === anio;
                  return (
                    <button
                      key={anio}
                      onClick={() => setPeriodoEconomico(anio)}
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
          </div>

          <div className="lg:col-span-6 bg-[#0B0F17] border border-slate-800 rounded-lg p-3.5 space-y-2">
            <div className="text-[11px] font-bold uppercase tracking-wider text-slate-300">
              2. Base Demográfica CPV para CAGR
            </div>
            <div className="flex flex-wrap gap-1.5">
              {BASES_DEMOGRAFICAS.map((b) => {
                const act = indicadorCpv === b.id;
                return (
                  <button
                    key={b.id}
                    onClick={() => setIndicadorCpv(b.id)}
                    className={`px-2.5 py-1.5 rounded-lg border text-xs transition ${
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
          </div>
        </div>

        {/* FILA 2: SELECTOR DE REGIONES E INDUSTRIAS */}
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
          {/* Regiones participantes */}
          <div className="lg:col-span-6 space-y-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                3. Estados / Municipios Participantes ({regionesSel.length} sel.)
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

            <div className="max-h-64 overflow-y-auto space-y-1 bg-[#0B0F17] p-2.5 rounded-lg border border-slate-800">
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
                          {tieneSaicPeriodo ? `CE ${periodoEconomico}` : "Sin SAIC"}
                        </span>
                      </div>
                    </label>
                  );
                })
              )}
            </div>
          </div>

          {/* Industrias SCIAN participantes */}
          <div className="lg:col-span-6 space-y-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                4. Industrias SCIAN ({industriasSel.length} sel.)
              </h3>
              <div className="flex items-center gap-1">
                {[0, 2, 3, 4, 5, 6].map((n) => (
                  <button
                    key={n}
                    onClick={() => setNivelScianFiltro(n)}
                    className={`px-2 py-0.5 rounded text-[10px] font-mono border ${
                      nivelScianFiltro === n
                        ? "bg-emerald-600 text-white border-emerald-500"
                        : "bg-[#0B0F17] text-slate-400 border-slate-800"
                    }`}
                  >
                    {n === 0 ? "Todos" : `${n}d`}
                  </button>
                ))}
              </div>
            </div>

            <div className="flex gap-2">
              <input
                type="text"
                value={busquedaIndustria}
                onChange={(e) => setBusquedaIndustria(e.target.value)}
                placeholder="Buscar clave 311, 334, 336..."
                className="flex-1 bg-[#0B0F17] border border-slate-700 rounded-lg px-3 py-1.5 text-xs text-white"
              />
              <button
                onClick={marcarIndustriasVisibles}
                disabled={industriasVisibles.length === 0}
                className="px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-700 hover:bg-slate-800 disabled:opacity-40 text-[10px] font-mono text-emerald-300"
              >
                + Visibles ({industriasVisibles.length})
              </button>
              {industriasSel.length > 0 && (
                <button
                  onClick={() => setIndustriasSel([])}
                  className="px-2.5 py-1.5 rounded-lg bg-slate-900 border border-slate-700 hover:bg-slate-800 text-[10px] font-mono text-rose-300"
                >
                  Limpiar
                </button>
              )}
            </div>

            <div className="max-h-64 overflow-y-auto space-y-1 bg-[#0B0F17] p-2.5 rounded-lg border border-slate-800">
              {industriasVisibles.length === 0 ? (
                <div className="p-6 text-center text-xs text-slate-500 font-mono">
                  No hay industrias descargadas para CE {periodoEconomico}.
                </div>
              ) : (
                industriasVisibles.map((it) => {
                  const sel = industriasSel.includes(it.codigo_scian);
                  return (
                    <label
                      key={it.codigo_scian}
                      className={`flex items-center gap-2 px-2.5 py-1.5 rounded text-xs cursor-pointer border ${
                        sel
                          ? "bg-emerald-950/30 border-emerald-500/40 text-white"
                          : "border-transparent text-slate-300 hover:bg-slate-900"
                      }`}
                    >
                      <input
                        type="checkbox"
                        checked={sel}
                        onChange={() => toggleIndustria(it.codigo_scian)}
                      />
                      <span className="font-mono text-[11px] font-bold text-cyan-400 shrink-0">
                        {it.codigo_scian}
                      </span>
                      <span className="truncate" title={it.descripcion_scian}>
                        {it.descripcion_scian}
                      </span>
                    </label>
                  );
                })
              )}
            </div>
          </div>
        </div>
      </div>

      {/* PANEL DE RESULTADOS */}
      {resultado && (
        <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-4">
          {/* KPIs */}
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
            <div className="p-3.5 rounded-lg bg-[#0B0F17] border border-slate-800">
              <div className="text-[10px] font-mono uppercase text-slate-400">
                Sincronización Objetivo
              </div>
              <div className="text-lg font-mono font-bold text-emerald-400 mt-1">
                CE {resultado.periodo_economico}
              </div>
              <div className="text-[11px] text-slate-400 truncate">
                Base: {resultado.indicador_cpv_label}
              </div>
            </div>

            <div className="p-3.5 rounded-lg bg-[#0B0F17] border border-slate-800">
              <div className="text-[10px] font-mono uppercase text-slate-400">
                Regiones Sincronizadas
              </div>
              <div className="text-lg font-mono font-bold text-white mt-1">
                {resultado.regiones_sincronizadas} /{" "}
                {resultado.regiones_participantes}
              </div>
              <div className="text-[11px] text-slate-400">
                {resultado.regiones_con_advertencia > 0
                  ? `${resultado.regiones_con_advertencia} con advertencia CPV`
                  : "Todas con 2 censos CPV"}
              </div>
            </div>

            <div className="p-3.5 rounded-lg bg-[#0B0F17] border border-slate-800">
              <div className="text-[10px] font-mono uppercase text-slate-400">
                Población Estimada (CAGR)
              </div>
              <div className="text-lg font-mono font-bold text-cyan-300 mt-1">
                {Math.round(resultado.poblacion_total_estimada).toLocaleString(
                  "es-MX"
                )}
              </div>
              <div className="text-[11px] text-slate-400">
                Suma de regiones seleccionadas
              </div>
            </div>

            <div className="p-3.5 rounded-lg bg-[#0B0F17] border border-slate-800">
              <div className="text-[10px] font-mono uppercase text-slate-400">
                Actividad SAIC Seleccionada
              </div>
              <div className="text-lg font-mono font-bold text-white mt-1">
                {resultado.total_personal_ocupado.toLocaleString("es-MX")}{" "}
                <span className="text-xs font-normal text-slate-400">PO</span>
              </div>
              <div className="text-[11px] text-emerald-300 font-mono">
                {resultado.total_unidades_economicas.toLocaleString("es-MX")} UE
              </div>
            </div>
          </div>

          {/* Fórmula aplicada */}
          <div className="px-3.5 py-2 rounded-lg bg-[#0B0F17] border border-slate-800/80 text-[11px] font-mono text-slate-300 flex flex-wrap items-center justify-between gap-2">
            <span>
              Fórmula CAGR:{" "}
              <strong className="text-emerald-400">
                r = (P₂ / P₁)^(1 / (t₂ - t₁)) - 1
              </strong>{" "}
              •{" "}
              <strong className="text-cyan-400">
                P_est({resultado.periodo_economico}) = P₁ × (1 + r)^({resultado.periodo_economico} - t₁)
              </strong>
            </span>
            <span className="text-slate-500">
              t₁ y t₂ = 2 censos CPV más próximos
            </span>
          </div>

          {/* Barra de sub-pestañas y exportación */}
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
            <div className="flex items-center gap-2">
              <button
                onClick={() => setVistaTabla("CAGR")}
                className={`px-3 py-1.5 rounded-lg text-xs font-semibold border transition ${
                  vistaTabla === "CAGR"
                    ? "bg-emerald-600/20 border-emerald-500 text-white"
                    : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                }`}
              >
                1. Extrapolación Poblacional ({filasCagrFiltradas.length})
              </button>
              <button
                onClick={() => setVistaTabla("MATRIZ")}
                className={`px-3 py-1.5 rounded-lg text-xs font-semibold border transition ${
                  vistaTabla === "MATRIZ"
                    ? "bg-emerald-600/20 border-emerald-500 text-white"
                    : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                }`}
              >
                2. Matriz Población × Industria ({filasMatrizFiltradas.length})
              </button>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {vistaTabla === "MATRIZ" && (
                <label className="flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer bg-[#0B0F17] border border-slate-700 rounded px-2.5 py-1.5">
                  <input
                    type="checkbox"
                    checked={soloConActividadSaic}
                    onChange={(e) => setSoloConActividadSaic(e.target.checked)}
                  />
                  <span>Solo con actividad SAIC</span>
                </label>
              )}

              <input
                type="text"
                value={busquedaResultados}
                onChange={(e) => setBusquedaResultados(e.target.value)}
                placeholder="Filtrar resultados..."
                className="bg-[#0B0F17] border border-slate-700 rounded px-3 py-1.5 text-xs text-white w-48"
              />

              <button
                onClick={exportarCsv}
                className="px-3 py-1.5 rounded bg-emerald-600/20 border border-emerald-500/40 hover:bg-emerald-600/30 text-xs text-emerald-300 flex items-center gap-1.5"
              >
                <DownloadIcon className="w-3.5 h-3.5" />
                <span>Exportar CSV</span>
              </button>
            </div>
          </div>

          {/* TABLA 1: EXTRAPOLACIÓN POBLACIONAL CAGR */}
          {vistaTabla === "CAGR" ? (
            <div className="overflow-x-auto max-h-[460px]">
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
                      Pob. Est. ({resultado.periodo_economico})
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
          ) : (
            /* TABLA 2: MATRIZ INTEGRADA POBLACIÓN SINCRONIZADA × INDUSTRIA */
            <div className="overflow-x-auto max-h-[460px]">
              <table className="w-full text-left border-collapse text-xs">
                <thead className="bg-[#0B0F17] text-slate-400 font-mono uppercase sticky top-0">
                  <tr>
                    <th className="p-2.5 border-b border-slate-800">CVEGEO</th>
                    <th className="p-2.5 border-b border-slate-800">Región</th>
                    <th className="p-2.5 border-b border-slate-800">SCIAN</th>
                    <th className="p-2.5 border-b border-slate-800">
                      Industria
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Pob. CAGR ({resultado.periodo_economico})
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Unidades Econ.
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      Personal Ocup.
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-right">
                      PO / 1,000 hab.
                    </th>
                    <th className="p-2.5 border-b border-slate-800 text-center">
                      Estatus
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {filasMatrizFiltradas.map((r, idx) => (
                    <tr
                      key={`${r.cvegeo}-${r.codigo_scian}-${idx}`}
                      className="hover:bg-slate-900/60"
                    >
                      <td className="p-2.5 font-mono font-bold text-emerald-400">
                        {r.cvegeo}
                      </td>
                      <td className="p-2.5 text-slate-200">{r.nomgeo}</td>
                      <td className="p-2.5 font-mono font-bold text-cyan-400">
                        {r.codigo_scian}
                      </td>
                      <td className="p-2.5 text-slate-300">
                        {r.descripcion_scian}
                      </td>
                      <td className="p-2.5 font-mono text-right text-cyan-300">
                        {r.poblacion_estimada > 0
                          ? Math.round(r.poblacion_estimada).toLocaleString(
                              "es-MX"
                            )
                          : "—"}
                      </td>
                      <td className="p-2.5 font-mono text-right font-bold text-emerald-300">
                        {r.unidades_economicas.toLocaleString("es-MX")}
                      </td>
                      <td className="p-2.5 font-mono text-right font-bold text-white">
                        {r.personal_ocupado.toLocaleString("es-MX")}
                      </td>
                      <td className="p-2.5 font-mono text-right text-slate-200">
                        {r.po_por_mil_hab > 0
                          ? r.po_por_mil_hab.toFixed(2)
                          : "0.00"}
                      </td>
                      <td className="p-2.5 text-center">
                        {r.es_confidencial ? (
                          <span className="px-2 py-0.5 rounded text-[10px] font-mono bg-amber-500/15 text-amber-300 border border-amber-500/30">
                            Art. 38
                          </span>
                        ) : r.tiene_dato_saic ? (
                          <span className="px-2 py-0.5 rounded text-[10px] font-mono bg-emerald-500/15 text-emerald-300">
                            Público
                          </span>
                        ) : (
                          <span className="px-2 py-0.5 rounded text-[10px] font-mono bg-slate-800 text-slate-500">
                            Sin SAIC
                          </span>
                        )}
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