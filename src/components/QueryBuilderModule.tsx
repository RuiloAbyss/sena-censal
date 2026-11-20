import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DestinoGeo, ItemCatalogoScian } from "../types";
import { DownloadIcon } from "./Icons";

interface Props {
  fuenteActiva: "CPV" | "SAIC";
  cveEntActiva: string;
  destinosActivos: DestinoGeo[];
  versionDatos: number;
}

interface RegistroCPV {
  cvegeo: string;
  cve_ent: string;
  cve_mun: string;
  nomgeo: string;
  indicador_id: string;
  indicador_nombre: string;
  periodo: number;
  valor: number;
}

interface RegistroSAIC {
  cvegeo: string;
  cve_ent: string;
  cve_mun: string;
  nomgeo: string;
  indicador_id: string;
  codigo_scian: string;
  descripcion_scian: string;
  periodo: number;
  valor: number;
  unidades_economicas: number;
  personal_ocupado: number;
  es_confidencial: boolean;
}

const PERIODOS_CPV = [1990, 2000, 2010, 2020];

const INDICADORES_CPV = [
  { id: "1002000001", etiqueta: "1002000001", descripcion: "Población total" },
  { id: "1002000002", etiqueta: "1002000002", descripcion: "Población total hombres" },
  { id: "1002000003", etiqueta: "1002000003", descripcion: "Población total mujeres" },
  {
    id: "POBLACION_RANGOS_EDAD",
    etiqueta: "RANGOS_EDAD",
    descripcion: "Población en rangos de edad",
  },
];

const RANGOS_EDAD_FILTRO = [
  { id: "1002000058", etiqueta: "0 - 4" },
  { id: "1002000061", etiqueta: "5 - 9" },
  { id: "1002000064", etiqueta: "10 - 14" },
  { id: "1002000067", etiqueta: "15 - 19" },
  { id: "1002000070", etiqueta: "20 - 24" },
  { id: "1002000073", etiqueta: "25 - 29" },
  { id: "1002000076", etiqueta: "30 - 34" },
  { id: "1002000079", etiqueta: "35 - 39" },
  { id: "1002000082", etiqueta: "40 - 44" },
  { id: "1002000085", etiqueta: "45 - 49" },
  { id: "1002000088", etiqueta: "50 - 54" },
  { id: "1002000091", etiqueta: "55 - 59" },
  { id: "1002000094", etiqueta: "60 - 64" },
  { id: "1002000097", etiqueta: "65 - 69" },
  { id: "1002000100", etiqueta: "70 - 74" },
  { id: "1002000103", etiqueta: "75 - 79" },
  { id: "1002000106", etiqueta: "80 - 84" },
  { id: "1002000109", etiqueta: "85 - 89" },
  { id: "1002000112", etiqueta: "90 - 94" },
  { id: "1002000115", etiqueta: "95 - 99" },
  { id: "1002000118", etiqueta: "100+" },
];

const PERIODOS_SAIC = [2004, 2009, 2014, 2019, 2024];

function perteneceA3133(codigo: string): boolean {
  const c = codigo.trim();
  return (
    c === "31-33" ||
    c.startsWith("31") ||
    c.startsWith("32") ||
    c.startsWith("33")
  );
}

function formatearIdIndicadorCpv(indicadorId: string): string {
  return indicadorId
    .replace(/^RANGOS_EDAD_4:/, "EDAD:")
    .replace(/^RANGOS_EDAD:/, "EDAD:")
    .replace(/^POBLACION_RANGOS_EDAD:/, "EDAD:");
}

export default function QueryBuilderModule({
  fuenteActiva,
  cveEntActiva,
  destinosActivos,
  versionDatos,
}: Props) {
  // === FILTROS CPV ===
  const [periodosCpvSel, setPeriodosCpvSel] = useState<number[]>(PERIODOS_CPV);
  const [indicadoresCpvSel, setIndicadoresCpvSel] = useState<string[]>(
    INDICADORES_CPV.map((i) => i.id)
  );
  const [subRangosFiltro, setSubRangosFiltro] = useState<string[]>([]);
  const [busquedaCpv, setBusquedaCpv] = useState<string>("");
  const [filasCpv, setFilasCpv] = useState<RegistroCPV[]>([]);

  // === FILTROS SAIC (DATOS ABIERTOS 31-33) ===
  const [periodoSaicActivo, setPeriodoSaicActivo] = useState<number>(0);
  const [catalogoScian, setCatalogoScian] = useState<ItemCatalogoScian[]>([]);
  const [clavesScianSel, setClavesScianSel] = useState<string[]>([]);
  const [nivelScianFiltro, setNivelScianFiltro] = useState<number>(0);
  const [soloConValor, setSoloConValor] = useState<boolean>(false);
  const [busquedaSaic, setBusquedaSaic] = useState<string>("");
  const [filasSaic, setFilasSaic] = useState<RegistroSAIC[]>([]);

  const [cargando, setCargando] = useState<boolean>(false);

  const cvegeosActivos = useMemo(
    () => destinosActivos.map((d) => d.cvegeo),
    [destinosActivos]
  );

  const rangosEdadActivo = indicadoresCpvSel.includes("POBLACION_RANGOS_EDAD");

  const indicadoresPayloadConsulta = useMemo(() => {
    const salida: string[] = [];
    for (const id of indicadoresCpvSel) {
      if (id === "POBLACION_RANGOS_EDAD") {
        if (subRangosFiltro.length > 0) {
          for (const rid of subRangosFiltro) {
            salida.push(`RANGOS_EDAD:${rid}`);
          }
        } else {
          salida.push("POBLACION_RANGOS_EDAD");
        }
      } else {
        salida.push(id);
      }
    }
    return salida;
  }, [indicadoresCpvSel, subRangosFiltro]);

  useEffect(() => {
    if (fuenteActiva !== "SAIC") return;
    const perCat = periodoSaicActivo === 0 ? 2019 : periodoSaicActivo;
    invoke<ItemCatalogoScian[]>("obtener_catalogo_scian_local", {
      periodo: perCat,
    })
      .then((items) =>
        setCatalogoScian(items.filter((it) => perteneceA3133(it.codigo_scian)))
      )
      .catch(console.error);
  }, [fuenteActiva, periodoSaicActivo, versionDatos]);

  useEffect(() => {
    if (fuenteActiva !== "CPV") return;
    if (periodosCpvSel.length === 0 || indicadoresPayloadConsulta.length === 0) {
      setFilasCpv([]);
      return;
    }
    setCargando(true);
    invoke<RegistroCPV[]>("consultar_cpv_dinamico", {
      cveEnt: cveEntActiva,
      cvegeosFiltro: cvegeosActivos,
      periodosFiltro: periodosCpvSel,
      indicadoresFiltro: indicadoresPayloadConsulta,
    })
      .then((res) => setFilasCpv(res))
      .catch(console.error)
      .finally(() => setCargando(false));
  }, [
    fuenteActiva,
    cveEntActiva,
    cvegeosActivos,
    periodosCpvSel,
    indicadoresPayloadConsulta,
    versionDatos,
  ]);

  useEffect(() => {
    if (fuenteActiva !== "SAIC") return;
    setCargando(true);
    invoke<RegistroSAIC[]>("consultar_saic_dinamico", {
      cveEnt: cveEntActiva,
      cvegeosFiltro: cvegeosActivos,
      periodo: periodoSaicActivo,
      codigosScianFiltro: clavesScianSel,
      nivelScian: nivelScianFiltro,
    })
      .then((res) =>
        setFilasSaic(res.filter((r) => perteneceA3133(r.codigo_scian)))
      )
      .catch(console.error)
      .finally(() => setCargando(false));
  }, [
    fuenteActiva,
    cveEntActiva,
    cvegeosActivos,
    periodoSaicActivo,
    clavesScianSel,
    nivelScianFiltro,
    versionDatos,
  ]);

  function togglePeriodoCpv(anio: number) {
    setPeriodosCpvSel((prev) =>
      prev.includes(anio) ? prev.filter((a) => a !== anio) : [...prev, anio]
    );
  }

  function toggleIndicadorCpv(id: string) {
    setIndicadoresCpvSel((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  }

  function toggleSubRango(rid: string) {
    setSubRangosFiltro((prev) =>
      prev.includes(rid) ? prev.filter((x) => x !== rid) : [...prev, rid]
    );
  }

  function toggleClaveScian(codigo: string) {
    setClavesScianSel((prev) =>
      prev.includes(codigo)
        ? prev.filter((c) => c !== codigo)
        : [...prev, codigo]
    );
  }

  const cpvFiltradasTexto = useMemo(() => {
    const q = busquedaCpv.trim().toLowerCase();
    if (!q) return filasCpv;
    return filasCpv.filter(
      (r) =>
        r.cvegeo.toLowerCase().includes(q) ||
        r.nomgeo.toLowerCase().includes(q) ||
        r.indicador_nombre.toLowerCase().includes(q) ||
        r.indicador_id.toLowerCase().includes(q)
    );
  }, [filasCpv, busquedaCpv]);

  const saicFiltradasTexto = useMemo(() => {
    const q = busquedaSaic.trim().toLowerCase();
    return filasSaic.filter((r) => {
      if (!perteneceA3133(r.codigo_scian)) return false;
      if (
        soloConValor &&
        r.unidades_economicas <= 0 &&
        r.personal_ocupado <= 0 &&
        r.valor <= 0
      ) {
        return false;
      }
      if (!q) return true;
      return (
        r.cvegeo.toLowerCase().includes(q) ||
        r.nomgeo.toLowerCase().includes(q) ||
        r.codigo_scian.toLowerCase().includes(q) ||
        r.descripcion_scian.toLowerCase().includes(q)
      );
    });
  }, [filasSaic, busquedaSaic, soloConValor]);

  function exportarTablaCsv() {
    let csv = "";
    let filename = "";
    if (fuenteActiva === "CPV") {
      filename = `cpv_${cveEntActiva}.csv`;
      csv = "CVEGEO,Municipio_Locacion,ID_Indicador,Indicador,Periodo,Valor\n";
      for (const r of cpvFiltradasTexto) {
        csv += `"${r.cvegeo}","${r.nomgeo.replace(/"/g, '""')}","${formatearIdIndicadorCpv(r.indicador_id)}","${r.indicador_nombre.replace(/"/g, '""')}",${r.periodo},${r.valor}\n`;
      }
    } else {
      const sufPeriodo = periodoSaicActivo === 0 ? "todos" : periodoSaicActivo;
      filename = `saic_31_33_${cveEntActiva}_${sufPeriodo}.csv`;
      csv =
        "CVEGEO,Municipio_Locacion,Codigo_SCIAN,Actividad_Economica,Periodo,Unidades_Economicas,Personal_Ocupado,Estatus\n";
      for (const r of saicFiltradasTexto) {
        csv += `"${r.cvegeo}","${r.nomgeo.replace(/"/g, '""')}","${r.codigo_scian}","${r.descripcion_scian.replace(/"/g, '""')}",${r.periodo},${r.unidades_economicas},${r.personal_ocupado},"${r.es_confidencial ? "Reservado Art.38" : "Publico"}"\n`;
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

  // ===========================================================================
  // VISTA 1: CONSULTA DINÁMICA CPV
  // ===========================================================================
  if (fuenteActiva === "CPV") {
    return (
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        <div className="lg:col-span-4 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-5">
          <div className="space-y-2.5">
            <div className="flex items-center justify-between border-b border-slate-800 pb-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                1. Años Censales CPV
              </h3>
              <button
                onClick={() =>
                  setPeriodosCpvSel(
                    periodosCpvSel.length === PERIODOS_CPV.length
                      ? []
                      : PERIODOS_CPV
                  )
                }
                className="text-[11px] font-mono text-emerald-400 hover:underline"
              >
                {periodosCpvSel.length === PERIODOS_CPV.length
                  ? "Desmarcar"
                  : "Todos"}
              </button>
            </div>
            <div className="grid grid-cols-2 gap-2">
              {PERIODOS_CPV.map((anio) => {
                const act = periodosCpvSel.includes(anio);
                return (
                  <label
                    key={anio}
                    className={`flex items-center gap-2 p-2.5 rounded-lg border text-xs font-mono cursor-pointer transition ${
                      act
                        ? "bg-emerald-950/30 border-emerald-500/50 text-white font-bold"
                        : "bg-[#0B0F17] border-slate-800 text-slate-400"
                    }`}
                  >
                    <input
                      type="checkbox"
                      checked={act}
                      onChange={() => togglePeriodoCpv(anio)}
                    />
                    <span>Censo {anio}</span>
                  </label>
                );
              })}
            </div>
          </div>

          <div className="space-y-2.5">
            <div className="flex items-center justify-between border-b border-slate-800 pb-2">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                2. Indicadores Demográficos
              </h3>
              <button
                onClick={() =>
                  setIndicadoresCpvSel(
                    indicadoresCpvSel.length === INDICADORES_CPV.length
                      ? []
                      : INDICADORES_CPV.map((i) => i.id)
                  )
                }
                className="text-[11px] font-mono text-emerald-400 hover:underline"
              >
                {indicadoresCpvSel.length === INDICADORES_CPV.length
                  ? "Desmarcar"
                  : "Todos"}
              </button>
            </div>
            <div className="space-y-1.5">
              {INDICADORES_CPV.map((ind) => {
                const act = indicadoresCpvSel.includes(ind.id);
                return (
                  <label
                    key={ind.id}
                    className={`flex items-center gap-2.5 p-2.5 rounded-lg border text-xs cursor-pointer transition ${
                      act
                        ? "bg-emerald-950/30 border-emerald-500/50 text-white"
                        : "bg-[#0B0F17] border-slate-800 text-slate-400"
                    }`}
                  >
                    <input
                      type="checkbox"
                      checked={act}
                      onChange={() => toggleIndicadorCpv(ind.id)}
                    />
                    <span className="font-mono text-[10px] text-emerald-400 shrink-0">
                      {ind.etiqueta}
                    </span>
                    <span className="truncate">{ind.descripcion}</span>
                  </label>
                );
              })}
            </div>
          </div>

          {rangosEdadActivo && (
            <div className="space-y-2">
              <div className="flex items-center justify-between border-b border-slate-800 pb-1.5">
                <h4 className="text-[11px] font-bold uppercase tracking-wider text-slate-300">
                  Filtrar rangos ({subRangosFiltro.length === 0 ? "Todos" : subRangosFiltro.length})
                </h4>
                {subRangosFiltro.length > 0 && (
                  <button
                    onClick={() => setSubRangosFiltro([])}
                    className="text-[10px] font-mono text-emerald-400 hover:underline"
                  >
                    Ver todos
                  </button>
                )}
              </div>
              <div className="grid grid-cols-3 gap-1 max-h-40 overflow-y-auto bg-[#0B0F17] p-2 rounded border border-slate-800">
                {RANGOS_EDAD_FILTRO.map((r) => {
                  const sel = subRangosFiltro.includes(r.id);
                  return (
                    <button
                      key={r.id}
                      onClick={() => toggleSubRango(r.id)}
                      className={`px-1.5 py-1 rounded text-[10px] font-mono border transition ${
                        sel
                          ? "bg-emerald-600 text-white border-emerald-500 font-bold"
                          : "bg-[#111726] text-slate-400 border-slate-800 hover:border-slate-700"
                      }`}
                    >
                      {r.etiqueta}
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>

        <div className="lg:col-span-8 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-white">
                Datos Descargados en Tabla CPV ({cpvFiltradasTexto.length}{" "}
                registros)
              </h3>
              <p className="text-[11px] text-slate-400">
                Actualización dinámica según entidad, municipios, años e
                indicadores marcados.
              </p>
            </div>

            <div className="flex items-center gap-2">
              <input
                type="text"
                value={busquedaCpv}
                onChange={(e) => setBusquedaCpv(e.target.value)}
                placeholder="Buscar municipio o rango..."
                className="bg-[#0B0F17] border border-slate-700 rounded px-3 py-1.5 text-xs text-white w-56"
              />
              <button
                onClick={exportarTablaCsv}
                disabled={cpvFiltradasTexto.length === 0}
                className="px-3 py-1.5 rounded bg-emerald-600/20 border border-emerald-500/40 hover:bg-emerald-600/30 disabled:opacity-40 text-xs text-emerald-300 flex items-center gap-1.5"
              >
                <DownloadIcon className="w-3.5 h-3.5" />
                <span>CSV</span>
              </button>
            </div>
          </div>

          <div className="overflow-x-auto max-h-[500px]">
            <table className="w-full text-left border-collapse text-xs">
              <thead className="bg-[#0B0F17] text-slate-400 font-mono uppercase sticky top-0">
                <tr>
                  <th className="p-2.5 border-b border-slate-800">CVEGEO</th>
                  <th className="p-2.5 border-b border-slate-800">
                    Municipio / Locación
                  </th>
                  <th className="p-2.5 border-b border-slate-800">Indicador</th>
                  <th className="p-2.5 border-b border-slate-800 text-center">
                    Año
                  </th>
                  <th className="p-2.5 border-b border-slate-800 text-right">
                    Valor
                  </th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800/60">
                {cargando ? (
                  <tr>
                    <td
                      colSpan={5}
                      className="p-10 text-center text-slate-400 font-mono"
                    >
                      Actualizando tabla CPV desde SQLite...
                    </td>
                  </tr>
                ) : cpvFiltradasTexto.length === 0 ? (
                  <tr>
                    <td
                      colSpan={5}
                      className="p-10 text-center text-slate-500 font-mono"
                    >
                      No hay registros descargados en cpv_demografia para el
                      estado y filtros seleccionados.
                    </td>
                  </tr>
                ) : (
                  cpvFiltradasTexto.map((r, idx) => (
                    <tr
                      key={`${r.cvegeo}-${r.indicador_id}-${r.periodo}-${idx}`}
                      className="hover:bg-slate-900/60"
                    >
                      <td className="p-2.5 font-mono font-bold text-emerald-400">
                        {r.cvegeo}
                      </td>
                      <td className="p-2.5 text-slate-200">{r.nomgeo}</td>
                      <td className="p-2.5 text-slate-300">
                        <span className="font-mono text-[10px] text-slate-500 mr-1.5">
                          [{formatearIdIndicadorCpv(r.indicador_id)}]
                        </span>
                        {r.indicador_nombre}
                      </td>
                      <td className="p-2.5 font-mono text-center text-slate-300">
                        {r.periodo}
                      </td>
                      <td className="p-2.5 font-mono text-right font-bold text-white">
                        {r.valor.toLocaleString("es-MX")}
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      </div>
    );
  }

  // ===========================================================================
  // VISTA 2: CONSULTA DINÁMICA SAIC (DATOS ABIERTOS 31-33 COMPLETO)
  // ===========================================================================
  return (
    <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
      <div className="lg:col-span-4 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-4">
        <div className="space-y-2">
          <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200 border-b border-slate-800 pb-2">
            1. Periodo Censal SAIC (31-33)
          </h3>
          <div className="grid grid-cols-2 gap-1.5">
            <button
              onClick={() => setPeriodoSaicActivo(0)}
              className={`col-span-2 p-2 rounded-lg border text-xs font-mono transition ${
                periodoSaicActivo === 0
                  ? "bg-emerald-600/20 border-emerald-500 text-white font-bold"
                  : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
              }`}
            >
              Todos los periodos
            </button>
            {PERIODOS_SAIC.map((anio) => {
              const act = periodoSaicActivo === anio;
              return (
                <button
                  key={anio}
                  onClick={() => setPeriodoSaicActivo(anio)}
                  className={`p-2 rounded-lg border text-xs font-mono transition ${
                    act
                      ? "bg-emerald-600/20 border-emerald-500 text-white font-bold"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                  }`}
                >
                  CE {anio}
                </button>
              );
            })}
          </div>
        </div>

        <div className="space-y-2">
          <div className="flex items-center justify-between border-b border-slate-800 pb-2">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
              2. Nivel / Subclaves 31-33
            </h3>
            {clavesScianSel.length > 0 && (
              <button
                onClick={() => setClavesScianSel([])}
                className="text-[11px] font-mono text-emerald-400 hover:underline"
              >
                Ver todas ({clavesScianSel.length})
              </button>
            )}
          </div>

          <div className="flex gap-1">
            {[0, 2, 3, 4, 5, 6].map((n) => (
              <button
                key={n}
                onClick={() => setNivelScianFiltro(n)}
                className={`flex-1 py-1 rounded text-[10px] font-mono border ${
                  nivelScianFiltro === n
                    ? "bg-emerald-600 text-white border-emerald-500"
                    : "bg-[#0B0F17] text-slate-400 border-slate-800"
                }`}
              >
                {n === 0 ? "Todos" : `${n}d`}
              </button>
            ))}
          </div>

          <div className="max-h-64 overflow-y-auto space-y-1 pr-1 bg-[#0B0F17] p-2 rounded border border-slate-800">
            {catalogoScian
              .filter(
                (it) => nivelScianFiltro === 0 || it.nivel === nivelScianFiltro
              )
              .map((it) => {
                const sel = clavesScianSel.includes(it.codigo_scian);
                return (
                  <label
                    key={it.codigo_scian}
                    className={`flex items-center gap-2 px-2 py-1.5 rounded text-xs cursor-pointer border ${
                      sel
                        ? "bg-emerald-950/30 border-emerald-500/40 text-white"
                        : "border-transparent text-slate-400 hover:bg-slate-900"
                    }`}
                  >
                    <input
                      type="checkbox"
                      checked={sel}
                      onChange={() => toggleClaveScian(it.codigo_scian)}
                    />
                    <span className="font-mono text-[10px] text-emerald-400 font-bold shrink-0">
                      {it.codigo_scian}
                    </span>
                    <span className="truncate" title={it.descripcion_scian}>
                      {it.descripcion_scian}
                    </span>
                  </label>
                );
              })}
          </div>
        </div>
      </div>

      <div className="lg:col-span-8 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-3">
          <div>
            <h3 className="text-xs font-bold uppercase tracking-wider text-white">
              Datos Descargados SAIC • Clave 31-33 ({saicFiltradasTexto.length}{" "}
              registros)
            </h3>
            <p className="text-[11px] text-slate-400">
              Unidades Económicas y Personal Ocupado (Datos Abiertos INEGI) —{" "}
              {periodoSaicActivo === 0
                ? "Todos los periodos"
                : `CE ${periodoSaicActivo}`}
              .
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <label className="flex items-center gap-1.5 text-xs text-slate-300 cursor-pointer bg-[#0B0F17] border border-slate-700 rounded px-2.5 py-1.5">
              <input
                type="checkbox"
                checked={soloConValor}
                onChange={(e) => setSoloConValor(e.target.checked)}
              />
              <span>Solo con dato &gt; 0</span>
            </label>

            <input
              type="text"
              value={busquedaSaic}
              onChange={(e) => setBusquedaSaic(e.target.value)}
              placeholder="Buscar municipio o clave..."
              className="bg-[#0B0F17] border border-slate-700 rounded px-3 py-1.5 text-xs text-white w-48"
            />

            <button
              onClick={exportarTablaCsv}
              disabled={saicFiltradasTexto.length === 0}
              className="px-3 py-1.5 rounded bg-emerald-600/20 border border-emerald-500/40 hover:bg-emerald-600/30 disabled:opacity-40 text-xs text-emerald-300 flex items-center gap-1.5"
            >
              <DownloadIcon className="w-3.5 h-3.5" />
              <span>CSV</span>
            </button>
          </div>
        </div>

        <div className="overflow-x-auto max-h-[500px]">
          <table className="w-full text-left border-collapse text-xs">
            <thead className="bg-[#0B0F17] text-slate-400 font-mono uppercase sticky top-0">
              <tr>
                <th className="p-2.5 border-b border-slate-800">CVEGEO</th>
                <th className="p-2.5 border-b border-slate-800">
                  Municipio / Locación
                </th>
                <th className="p-2.5 border-b border-slate-800">SCIAN</th>
                <th className="p-2.5 border-b border-slate-800">
                  Actividad (31-33)
                </th>
                <th className="p-2.5 border-b border-slate-800 text-center">
                  Periodo
                </th>
                <th className="p-2.5 border-b border-slate-800 text-right">
                  Unidades Econ.
                </th>
                <th className="p-2.5 border-b border-slate-800 text-right">
                  Personal Ocup.
                </th>
                <th className="p-2.5 border-b border-slate-800 text-center">
                  Estatus
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/60">
              {cargando ? (
                <tr>
                  <td
                    colSpan={8}
                    className="p-10 text-center text-slate-400 font-mono"
                  >
                    Actualizando tabla SAIC 31-33 desde SQLite...
                  </td>
                </tr>
              ) : saicFiltradasTexto.length === 0 ? (
                <tr>
                  <td
                    colSpan={8}
                    className="p-10 text-center text-slate-500 font-mono"
                  >
                    No hay registros descargados de la clave 31-33 para los
                    filtros seleccionados.
                  </td>
                </tr>
              ) : (
                saicFiltradasTexto.map((r, idx) => (
                  <tr
                    key={`${r.cvegeo}-${r.codigo_scian}-${r.periodo}-${idx}`}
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
                    <td className="p-2.5 font-mono text-center text-slate-300">
                      {r.periodo}
                    </td>
                    <td className="p-2.5 font-mono text-right font-bold text-emerald-300">
                      {r.unidades_economicas.toLocaleString("es-MX")}
                    </td>
                    <td className="p-2.5 font-mono text-right font-bold text-white">
                      {r.personal_ocupado.toLocaleString("es-MX")}
                    </td>
                    <td className="p-2.5 text-center">
                      {r.es_confidencial ? (
                        <span className="px-2 py-0.5 rounded text-[10px] font-mono bg-amber-500/15 text-amber-300 border border-amber-500/30">
                          Art. 38
                        </span>
                      ) : r.unidades_economicas > 0 ||
                        r.personal_ocupado > 0 ? (
                        <span className="px-2 py-0.5 rounded text-[10px] font-mono bg-emerald-500/15 text-emerald-300">
                          Público
                        </span>
                      ) : (
                        <span className="px-2 py-0.5 rounded text-[10px] font-mono bg-slate-800 text-slate-400">
                          0
                        </span>
                      )}
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}