import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DestinoGeo } from "../types";
import { CheckCircleIcon, DownloadIcon } from "./Icons";

interface Props {
  destinos: DestinoGeo[];
  setLlavesCpv: Set<string>;
  onAbrirHud: () => void;
}

interface IndicadorCPV {
  id: string;
  descripcion: string;
  nota?: string;
}

const PERIODOS_CPV = [1990, 2000, 2010, 2020];

const INDICADORES_CPV: IndicadorCPV[] = [
  { id: "1002000001", descripcion: "Población total" },
  { id: "1002000002", descripcion: "Población total hombres" },
  { id: "1002000003", descripcion: "Población total mujeres" },
  {
    id: "RANGOS_EDAD_4",
    descripcion: "Población total en rango de 4 años",
    nota: "Descarga en bloque todos los grupos de edad (0-4, 5-9, ..., 85 y más) para los municipios/estado activos",
  },
];

export default function CpvModule({
  destinos,
  setLlavesCpv,
  onAbrirHud,
}: Props) {
  const [periodosSel, setPeriodosSel] = useState<number[]>([2010, 2020]);
  const [indicadoresSel, setIndicadoresSel] = useState<string[]>([
    "1002000001",
    "RANGOS_EDAD_4",
  ]);
  const [enviando, setEnviando] = useState(false);
  const [errorMsg, setErrorMsg] = useState("");

  function togglePeriodo(anio: number) {
    setPeriodosSel((prev) =>
      prev.includes(anio) ? prev.filter((a) => a !== anio) : [...prev, anio]
    );
  }

  function toggleIndicador(id: string) {
    setIndicadoresSel((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  }

  function estaDescargadoEnPrimerDestino(indId: string): boolean {
    if (destinos.length === 0 || periodosSel.length === 0) return false;
    const cve = destinos[0].cvegeo;
    if (indId === "RANGOS_EDAD_4") {
      for (const llave of setLlavesCpv) {
        if (llave.startsWith(`${cve}|RANGOS_EDAD_4:`)) return true;
      }
      return false;
    }
    return periodosSel.some((p) => setLlavesCpv.has(`${cve}|${indId}|${p}`));
  }

  async function handleDescargarCPV() {
    setErrorMsg("");
    if (destinos.length === 0) {
      setErrorMsg("Selecciona al menos una entidad o municipio arriba.");
      return;
    }
    if (periodosSel.length === 0) {
      setErrorMsg("Marca al menos un año censal.");
      return;
    }
    if (indicadoresSel.length === 0) {
      setErrorMsg("Marca al menos un indicador demográfico.");
      return;
    }

    const indicadoresPayload = INDICADORES_CPV.filter((i) =>
      indicadoresSel.includes(i.id)
    ).map((i) => ({
      id: i.id,
      descripcion: i.descripcion,
    }));

    setEnviando(true);
    try {
      await invoke("encolar_descarga_cpv", {
        solicitud: {
          destinos,
          indicadores: indicadoresPayload,
          periodos_filtro: periodosSel,
        },
      });
      onAbrirHud();
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setEnviando(false);
    }
  }

  return (
    <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
        <div>
          <h2 className="text-sm font-bold text-white">
            Descarga de Censos de Población y Vivienda (CPV - BISE 2.0)
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            Se aplicará sobre las{" "}
            <strong className="text-emerald-400 font-mono">
              {destinos.length}
            </strong>{" "}
            locaciones seleccionadas en el ámbito geográfico superior.
          </p>
        </div>

        <button
          onClick={handleDescargarCPV}
          disabled={enviando || destinos.length === 0}
          className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-2 transition shadow"
        >
          <DownloadIcon className="w-4 h-4" />
          <span>
            {enviando ? "Encolando..." : "Descargar Datos CPV"}
          </span>
        </button>
      </div>

      {errorMsg && (
        <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
          {errorMsg}
        </div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-12 gap-5">
        {/* Años censales */}
        <div className="md:col-span-4 space-y-2.5">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              1. Años Censales
            </h3>
            <button
              onClick={() =>
                setPeriodosSel(
                  periodosSel.length === PERIODOS_CPV.length ? [] : PERIODOS_CPV
                )
              }
              className="text-[11px] font-mono text-emerald-400 hover:underline"
            >
              {periodosSel.length === PERIODOS_CPV.length
                ? "Desmarcar"
                : "Todos"}
            </button>
          </div>

          <div className="grid grid-cols-2 gap-2">
            {PERIODOS_CPV.map((anio) => {
              const sel = periodosSel.includes(anio);
              return (
                <label
                  key={anio}
                  className={`flex items-center gap-2 p-2.5 rounded-lg border text-xs font-mono cursor-pointer transition ${
                    sel
                      ? "bg-emerald-950/30 border-emerald-500/50 text-white font-bold"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                  }`}
                >
                  <input
                    type="checkbox"
                    checked={sel}
                    onChange={() => togglePeriodo(anio)}
                  />
                  <span>Censo {anio}</span>
                </label>
              );
            })}
          </div>
        </div>

        {/* Indicadores Demográficos */}
        <div className="md:col-span-8 space-y-2.5">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              2. Indicadores Demográficos
            </h3>
            <button
              onClick={() =>
                setIndicadoresSel(
                  indicadoresSel.length === INDICADORES_CPV.length
                    ? []
                    : INDICADORES_CPV.map((i) => i.id)
                )
              }
              className="text-[11px] font-mono text-emerald-400 hover:underline"
            >
              {indicadoresSel.length === INDICADORES_CPV.length
                ? "Desmarcar todos"
                : "Marcar todos"}
            </button>
          </div>

          <div className="space-y-2">
            {INDICADORES_CPV.map((ind) => {
              const sel = indicadoresSel.includes(ind.id);
              const yaDescargado = estaDescargadoEnPrimerDestino(ind.id);

              return (
                <label
                  key={ind.id}
                  className={`flex items-start justify-between gap-3 p-3 rounded-lg border text-xs cursor-pointer transition ${
                    sel
                      ? "bg-emerald-950/30 border-emerald-500/50 text-white"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                  }`}
                >
                  <div className="flex items-start gap-2.5">
                    <input
                      type="checkbox"
                      checked={sel}
                      onChange={() => toggleIndicador(ind.id)}
                      className="mt-0.5"
                    />
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="font-mono text-[10px] px-1.5 py-0.5 rounded bg-slate-800 text-emerald-400">
                          {ind.id}
                        </span>
                        <span className="font-semibold">{ind.descripcion}</span>
                      </div>
                      {ind.nota && (
                        <p className="text-[11px] text-slate-400 mt-1">
                          {ind.nota}
                        </p>
                      )}
                    </div>
                  </div>

                  {yaDescargado && (
                    <span className="inline-flex items-center gap-1 text-[10px] font-mono text-emerald-400 shrink-0">
                      <CheckCircleIcon className="w-3.5 h-3.5" />
                      <span>En BD</span>
                    </span>
                  )}
                </label>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}