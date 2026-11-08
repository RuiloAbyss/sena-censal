import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DestinoGeo, IndicadorMetaCPV } from "../types";
import { CheckCircleIcon, DownloadIcon } from "./Icons";

interface Props {
  destinos: DestinoGeo[];
  setLlavesCpv: Set<string>; // Formato "cvegeo|indicador_id|periodo"
  onAbrirHud: () => void;
}

const CATALOGO_CPV_OFICIAL: (IndicadorMetaCPV & { grupo: string })[] = [
  { id: "1002000001", descripcion: "Población Total", grupo: "TOTAL" },
  { id: "1002000002", descripcion: "Población Total Hombres", grupo: "SEXO" },
  { id: "1002000003", descripcion: "Población Total Mujeres", grupo: "SEXO" },
  { id: "1002000058", descripcion: "Población de 0 a 14 años (Infantil)", grupo: "EDAD" },
  { id: "1002000067", descripcion: "Población de 15 a 29 años (Joven / Productiva)", grupo: "EDAD" },
  { id: "1002000076", descripcion: "Población de 30 a 59 años (Adulta / Productiva)", grupo: "EDAD" },
  { id: "1002000088", descripcion: "Población de 60 años y más (Adultos Mayores)", grupo: "EDAD" },
];

const PERIODOS_CPV_OFICIALES = [1990, 2000, 2010, 2020];

export default function CpvModule({ destinos, setLlavesCpv, onAbrirHud }: Props) {
  const [indicadoresSel, setIndicadoresSel] = useState<string[]>([
    "1002000001",
    "1002000067",
    "1002000076",
  ]);
  const [periodosSel, setPeriodosSel] = useState<number[]>([2000, 2010, 2020]);
  const [filtroGrupo, setFiltroGrupo] = useState<"TODOS" | "TOTAL" | "EDAD" | "SEXO">("TODOS");
  const [busqueda, setBusqueda] = useState("");

  const indicadoresFiltrados = useMemo(() => {
    return CATALOGO_CPV_OFICIAL.filter((item) => {
      const okGrupo = filtroGrupo === "TODOS" || item.grupo === filtroGrupo;
      const q = busqueda.trim().toLowerCase();
      const okTexto =
        !q ||
        item.id.toLowerCase().includes(q) ||
        item.descripcion.toLowerCase().includes(q);
      return okGrupo && okTexto;
    });
  }, [filtroGrupo, busqueda]);

  /**
   * Verifica si un indicador está 100% descargado para TODOS los destinos seleccionados
   * y TODOS los periodos actualmente marcados.
   */
  function estaIndicadorDescargadoEnSeleccion(indicadorId: string): boolean {
    if (destinos.length === 0 || periodosSel.length === 0) return false;
    for (const d of destinos) {
      for (const anio of periodosSel) {
        if (!setLlavesCpv.has(`${d.cvegeo}|${indicadorId}|${anio}`)) {
          return false;
        }
      }
    }
    return true;
  }

  /**
   * Verifica si un año censal está 100% descargado para TODOS los destinos seleccionados
   * y TODOS los indicadores actualmente marcados.
   */
  function estaPeriodoDescargadoEnSeleccion(anio: number): boolean {
    if (destinos.length === 0 || indicadoresSel.length === 0) return false;
    for (const d of destinos) {
      for (const indId of indicadoresSel) {
        if (!setLlavesCpv.has(`${d.cvegeo}|${indId}|${anio}`)) {
          return false;
        }
      }
    }
    return true;
  }

  async function handleDescargarSeleccion() {
    if (indicadoresSel.length === 0 || periodosSel.length === 0 || destinos.length === 0) return;
    onAbrirHud();
    const objetosIndicador = CATALOGO_CPV_OFICIAL.filter((i) =>
      indicadoresSel.includes(i.id)
    );
    await invoke("encolar_descarga_cpv", {
      solicitud: {
        destinos,
        indicadores: objetosIndicador,
        periodos_filtro: periodosSel,
      },
    });
  }

  async function handleDescargarIndividual(ind: IndicadorMetaCPV) {
    if (periodosSel.length === 0 || destinos.length === 0) return;
    onAbrirHud();
    await invoke("encolar_descarga_cpv", {
      solicitud: {
        destinos,
        indicadores: [ind],
        periodos_filtro: periodosSel,
      },
    });
  }

  return (
    <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
      {/* Columna Izquierda: Periodos Censales */}
      <div className="lg:col-span-4 bg-[#111726] border border-slate-800 rounded-lg p-5 flex flex-col justify-between space-y-4">
        <div className="space-y-3">
          <div className="flex items-center justify-between border-b border-slate-800 pb-2.5">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                1. Periodos Censales (CPV)
              </h3>
              <p className="text-[11px] text-slate-400">
                Sin conteos intermedios (1995, 2005 y 2015 excluidos).
              </p>
            </div>
            <button
              onClick={() => setPeriodosSel(PERIODOS_CPV_OFICIALES)}
              className="text-xs text-blue-400 hover:underline"
            >
              Todos
            </button>
          </div>

          <div className="grid grid-cols-2 gap-2.5">
            {PERIODOS_CPV_OFICIALES.map((anio) => {
              const checked = periodosSel.includes(anio);
              const descargadoExacto = estaPeriodoDescargadoEnSeleccion(anio);
              return (
                <label
                  key={anio}
                  className={`flex items-center justify-between p-3 rounded-lg border cursor-pointer transition ${
                    checked
                      ? "bg-blue-600/20 border-blue-500 text-white"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400"
                  }`}
                >
                  <div className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() =>
                        setPeriodosSel((prev) =>
                          checked ? prev.filter((a) => a !== anio) : [...prev, anio]
                        )
                      }
                    />
                    <span className="font-mono font-bold text-sm">{anio}</span>
                  </div>
                  {descargadoExacto && (
                    <CheckCircleIcon
                      className="w-4 h-4 text-emerald-400"
                      title={`Censo ${anio} completo para la locación seleccionada`}
                    />
                  )}
                </label>
              );
            })}
          </div>
        </div>

        <button
          onClick={handleDescargarSeleccion}
          disabled={
            indicadoresSel.length === 0 || periodosSel.length === 0 || destinos.length === 0
          }
          className="w-full py-3 bg-blue-600 hover:bg-blue-500 disabled:opacity-40 text-white font-semibold rounded-lg text-xs shadow-lg transition flex items-center justify-center gap-2"
        >
          <DownloadIcon className="w-4 h-4" />
          <span>
            Descargar Selección CPV ({destinos.length} loc. × {indicadoresSel.length} ind.)
          </span>
        </button>
      </div>

      {/* Columna Derecha: Indicadores con Filtro Preciso y Verificación Exacta */}
      <div className="lg:col-span-8 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 pb-2.5">
          <div>
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
              2. Filtro Permanente: Rango de Edad y Demografía
            </h3>
            <p className="text-[11px] text-slate-400">
              El icono circular verde aparece únicamente si el municipio o estado activo ya tiene descargado ese indicador.
            </p>
          </div>

          <div className="flex items-center gap-1.5">
            {(["TODOS", "EDAD", "SEXO", "TOTAL"] as const).map((g) => (
              <button
                key={g}
                onClick={() => setFiltroGrupo(g)}
                className={`px-2.5 py-1 rounded text-[10px] font-mono uppercase border transition ${
                  filtroGrupo === g
                    ? "bg-blue-600 text-white border-blue-500"
                    : "bg-[#0B0F17] text-slate-400 border-slate-800 hover:text-slate-200"
                }`}
              >
                {g}
              </button>
            ))}
          </div>
        </div>

        <div className="flex items-center justify-between gap-3">
          <input
            type="text"
            value={busqueda}
            onChange={(e) => setBusqueda(e.target.value)}
            placeholder="Filtrar por clave INEGI o rango de edad (ej. 15 a 29, 30 a 59)..."
            className="flex-1 bg-[#0B0F17] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-blue-500"
          />
          <div className="flex gap-2 text-xs">
            <button
              onClick={() => setIndicadoresSel(indicadoresFiltrados.map((i) => i.id))}
              className="text-blue-400 hover:underline"
            >
              Marcar visibles
            </button>
            <span className="text-slate-600">|</span>
            <button
              onClick={() => setIndicadoresSel([])}
              className="text-slate-400 hover:underline"
            >
              Limpiar
            </button>
          </div>
        </div>

        <div className="space-y-2 max-h-72 overflow-y-auto pr-1">
          {indicadoresFiltrados.map((ind) => {
            const checked = indicadoresSel.includes(ind.id);
            const descargadoExacto = estaIndicadorDescargadoEnSeleccion(ind.id);
            return (
              <div
                key={ind.id}
                className={`flex items-center justify-between p-3 rounded-lg border text-xs transition ${
                  checked
                    ? "bg-blue-600/15 border-blue-500/50 text-white"
                    : "bg-[#0B0F17] border-slate-800 text-slate-300"
                }`}
              >
                <label className="flex items-center gap-3 cursor-pointer flex-1 min-w-0">
                  <input
                    type="checkbox"
                    checked={checked}
                    onChange={() =>
                      setIndicadoresSel((prev) =>
                        checked ? prev.filter((x) => x !== ind.id) : [...prev, ind.id]
                      )
                    }
                  />
                  <span className="font-mono text-[11px] px-2 py-0.5 rounded bg-slate-900 text-blue-400 border border-slate-800 shrink-0">
                    {ind.id}
                  </span>
                  <span className="font-medium truncate">{ind.descripcion}</span>
                </label>

                <div className="flex items-center gap-3 shrink-0 ml-2">
                  {descargadoExacto && (
                    <span className="inline-flex items-center gap-1.5 text-[11px] font-mono text-emerald-400 bg-emerald-500/10 px-2 py-0.5 rounded border border-emerald-500/20">
                      <CheckCircleIcon className="w-3.5 h-3.5 text-emerald-400" />
                      <span>Descargado</span>
                    </span>
                  )}

                  <button
                    onClick={() => handleDescargarIndividual(ind)}
                    className="inline-flex items-center gap-1.5 px-3 py-1 rounded bg-slate-800 hover:bg-blue-600 text-slate-200 hover:text-white font-mono text-[11px] border border-slate-700 transition"
                  >
                    <DownloadIcon className="w-3 h-3" />
                    <span>Descargar</span>
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
}