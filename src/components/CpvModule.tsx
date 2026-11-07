import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DestinoGeo, SerieDescubiertaCPV } from "../types";

interface Props {
  tokenInegi: string;
  destinos: DestinoGeo[];
}

export default function CpvModule({ tokenInegi, destinos }: Props) {
  const [inputIndicadorId, setInputIndicadorId] = useState("1002000001");
  const [consultandoApi, setConsultandoApi] = useState(false);
  const [errorApi, setErrorApi] = useState("");

  // Lista de indicadores consultados realmente en el servidor del INEGI
  const [seriesReales, setSeriesReales] = useState<SerieDescubiertaCPV[]>([]);
  const [periodosMarcados, setPeriodosMarcados] = useState<number[]>([]);

  async function handleDescubrirIndicadorEnInegi() {
    setErrorApi("");
    setConsultandoApi(true);
    try {
      const descubierta = await invoke<SerieDescubiertaCPV>(
        "consultar_metadatos_indicador_cpv",
        {
          indicadorId: inputIndicadorId,
          token: tokenInegi,
        }
      );

      setSeriesReales((prev) => {
        const sinDuplicado = prev.filter((s) => s.indicador.id !== descubierta.indicador.id);
        return [...sinDuplicado, descubierta];
      });

      // Unir los periodos censales reales devueltos por el INEGI
      setPeriodosMarcados((prev) =>
        Array.from(new Set([...prev, ...descubierta.periodos_censales])).sort()
      );
    } catch (err) {
      setErrorApi(String(err));
    } finally {
      setConsultandoApi(false);
    }
  }

  async function handleEncolarDescargaReal() {
    if (seriesReales.length === 0 || periodosMarcados.length === 0 || destinos.length === 0) return;
    setErrorApi("");
    try {
      await invoke("encolar_descarga_cpv", {
        solicitud: {
          destinos,
          indicadores: seriesReales.map((s) => s.indicador),
          periodos_filtro: periodosMarcados,
          token: tokenInegi,
        },
      });
    } catch (err) {
      setErrorApi(String(err));
    }
  }

  // Todos los periodos únicos descubiertos desde el INEGI (sin conteos)
  const todosLosPeriodosDescubiertos = Array.from(
    new Set(seriesReales.flatMap((s) => s.periodos_censales))
  ).sort();

  const todosLosConteosExcluidos = Array.from(
    new Set(seriesReales.flatMap((s) => s.conteos_omitidos))
  ).sort();

  return (
    <div className="space-y-5">
      {/* Buscador en Vivo de Indicadores CPV en BISE-INEGI */}
      <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-3">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-xs font-bold uppercase tracking-wider text-blue-400">
              1. Conectar e Inspeccionar Indicador Real en BISE-INEGI (CPV)
            </h3>
            <p className="text-xs text-slate-400 mt-0.5">
              Ingresa la clave del indicador del Censo de Población y Vivienda (ej. 1002000001 Población Total, o claves por rango quinquenal de edad). El sistema consultará en vivo a INEGI su nombre oficial y qué años censales existen.
            </p>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-3 pt-1">
          <input
            type="text"
            value={inputIndicadorId}
            onChange={(e) => setInputIndicadorId(e.target.value)}
            placeholder="ID Indicador BISE (ej. 1002000001)"
            className="w-72 bg-[#0B0F17] border border-slate-700 rounded px-3 py-2 text-xs font-mono text-white focus:border-blue-500 focus:outline-none"
          />

          <button
            onClick={handleDescubrirIndicadorEnInegi}
            disabled={consultandoApi}
            className="px-4 py-2 bg-blue-600 hover:bg-blue-500 disabled:opacity-50 text-white font-semibold rounded text-xs transition"
          >
            {consultandoApi
              ? "Consultando servidor INEGI..."
              : "Consultar Metadatos y Periodos en INEGI"}
          </button>
        </div>

        {errorApi && (
          <div className="p-3 rounded bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
            {errorApi}
          </div>
        )}
      </div>

      {/* Panel de Series y Periodos Reales Descubiertos */}
      {seriesReales.length > 0 && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
          {/* Columna Izquierda: Periodos Censales Reales Devueltos por el INEGI */}
          <div className="lg:col-span-5 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-4">
            <div className="flex items-center justify-between border-b border-slate-800 pb-2.5">
              <h4 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                2. Periodos Censales Extraídos del INEGI
              </h4>
              {todosLosConteosExcluidos.length > 0 && (
                <span className="text-[10px] font-mono text-amber-400">
                  Conteos omitidos: {todosLosConteosExcluidos.join(", ")}
                </span>
              )}
            </div>

            <div className="grid grid-cols-3 gap-2">
              {todosLosPeriodosDescubiertos.map((anio) => {
                const checked = periodosMarcados.includes(anio);
                return (
                  <label
                    key={anio}
                    className={`flex items-center gap-2 p-2.5 rounded border text-xs cursor-pointer ${
                      checked
                        ? "bg-blue-600/20 border-blue-500 text-white"
                        : "bg-[#0B0F17] border-slate-800 text-slate-400"
                    }`}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() =>
                        setPeriodosMarcados((prev) =>
                          checked ? prev.filter((a) => a !== anio) : [...prev, anio]
                        )
                      }
                    />
                    <span className="font-mono font-bold">{anio}</span>
                  </label>
                );
              })}
            </div>
          </div>

          {/* Columna Derecha: Indicadores Verificados en CL_INDICATOR */}
          <div className="lg:col-span-7 bg-[#111726] border border-slate-800 rounded-lg p-5 flex flex-col justify-between space-y-4">
            <div className="space-y-3">
              <h4 className="text-xs font-bold uppercase tracking-wider text-slate-200 border-b border-slate-800 pb-2.5">
                3. Indicadores CPV Verificados en el INEGI ({seriesReales.length})
              </h4>

              <div className="space-y-2 max-h-56 overflow-y-auto">
                {seriesReales.map((s) => (
                  <div
                    key={s.indicador.id}
                    className="bg-[#0B0F17] border border-slate-800 rounded p-3 flex items-center justify-between text-xs"
                  >
                    <div>
                      <span className="font-mono font-bold text-blue-400 mr-2">
                        [{s.indicador.id}]
                      </span>
                      <span className="text-slate-100 font-medium">
                        {s.indicador.descripcion}
                      </span>
                      <p className="text-[11px] text-slate-400 font-mono mt-1">
                        Años censales en INEGI: {s.periodos_censales.join(", ")}
                      </p>
                    </div>
                    <button
                      onClick={() =>
                        setSeriesReales((prev) =>
                          prev.filter((x) => x.indicador.id !== s.indicador.id)
                        )
                      }
                      className="text-xs text-rose-400 hover:underline ml-3"
                    >
                      Quitar
                    </button>
                  </div>
                ))}
              </div>
            </div>

            <div className="pt-3 border-t border-slate-800 flex items-center justify-between">
              <span className="text-xs text-slate-400">
                Se consultarán{" "}
                <strong className="text-white font-mono">{destinos.length}</strong> áreas ×{" "}
                <strong className="text-white font-mono">{seriesReales.length}</strong>{" "}
                indicadores en el INEGI.
              </span>

              <button
                onClick={handleEncolarDescargaReal}
                className="px-5 py-2.5 bg-emerald-600 hover:bg-emerald-500 text-white font-semibold rounded text-xs transition"
              >
                Descargar del INEGI y Guardar en SQLite
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}