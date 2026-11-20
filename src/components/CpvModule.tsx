import { useMemo, useState } from "react";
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
}

interface RangoEdadCPV {
  id: string;
  etiqueta: string;
  descripcion: string;
}

const PERIODOS_CPV = [1990, 2000, 2010, 2020];

const INDICADORES_BASE_CPV: IndicadorCPV[] = [
  { id: "1002000001", descripcion: "Población total" },
  { id: "1002000002", descripcion: "Población total hombres" },
  { id: "1002000003", descripcion: "Población total mujeres" },
];

const RANGOS_EDAD_CPV: RangoEdadCPV[] = [
  { id: "1002000058", etiqueta: "0 - 4", descripcion: "Población total de 0 a 4 años" },
  { id: "1002000061", etiqueta: "5 - 9", descripcion: "Población total de 5 a 9 años" },
  { id: "1002000064", etiqueta: "10 - 14", descripcion: "Población total de 10 a 14 años" },
  { id: "1002000067", etiqueta: "15 - 19", descripcion: "Población total de 15 a 19 años" },
  { id: "1002000070", etiqueta: "20 - 24", descripcion: "Población total de 20 a 24 años" },
  { id: "1002000073", etiqueta: "25 - 29", descripcion: "Población total de 25 a 29 años" },
  { id: "1002000076", etiqueta: "30 - 34", descripcion: "Población total de 30 a 34 años" },
  { id: "1002000079", etiqueta: "35 - 39", descripcion: "Población total de 35 a 39 años" },
  { id: "1002000082", etiqueta: "40 - 44", descripcion: "Población total de 40 a 44 años" },
  { id: "1002000085", etiqueta: "45 - 49", descripcion: "Población total de 45 a 49 años" },
  { id: "1002000088", etiqueta: "50 - 54", descripcion: "Población total de 50 a 54 años" },
  { id: "1002000091", etiqueta: "55 - 59", descripcion: "Población total de 55 a 59 años" },
  { id: "1002000094", etiqueta: "60 - 64", descripcion: "Población total de 60 a 64 años" },
  { id: "1002000097", etiqueta: "65 - 69", descripcion: "Población total de 65 a 69 años" },
  { id: "1002000100", etiqueta: "70 - 74", descripcion: "Población total de 70 a 74 años" },
  { id: "1002000103", etiqueta: "75 - 79", descripcion: "Población total de 75 a 79 años" },
  { id: "1002000106", etiqueta: "80 - 84", descripcion: "Población total de 80 a 84 años" },
  { id: "1002000109", etiqueta: "85 - 89", descripcion: "Población total de 85 a 89 años" },
  { id: "1002000112", etiqueta: "90 - 94", descripcion: "Población total de 90 a 94 años" },
  { id: "1002000115", etiqueta: "95 - 99", descripcion: "Población total de 95 a 99 años" },
  { id: "1002000118", etiqueta: "100+", descripcion: "Población total de 100 años y más" },
];

const IDS_EDAD_LABORAL = [
  "1002000067", "1002000070", "1002000073", "1002000076", "1002000079",
  "1002000082", "1002000085", "1002000088", "1002000091", "1002000094",
];

export default function CpvModule({
  destinos,
  setLlavesCpv,
  onAbrirHud,
}: Props) {
  const [periodosSel, setPeriodosSel] = useState<number[]>([2010, 2020]);
  const [baseSel, setBaseSel] = useState<string[]>(["1002000001"]);
  const [rangosSel, setRangosSel] = useState<string[]>(
    RANGOS_EDAD_CPV.map((r) => r.id)
  );
  const [enviando, setEnviando] = useState(false);
  const [errorMsg, setErrorMsg] = useState("");

  function togglePeriodo(anio: number) {
    setPeriodosSel((prev) =>
      prev.includes(anio) ? prev.filter((a) => a !== anio) : [...prev, anio]
    );
  }

  function toggleBase(id: string) {
    setBaseSel((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  }

  function toggleRango(id: string) {
    setRangosSel((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  }

  function estaBaseDescargada(indId: string): boolean {
    if (destinos.length === 0 || periodosSel.length === 0) return false;
    const cve = destinos[0].cvegeo;
    return periodosSel.some((p) => setLlavesCpv.has(`${cve}|${indId}|${p}`));
  }

  function estaRangoDescargado(rangoId: string): boolean {
    if (destinos.length === 0 || periodosSel.length === 0) return false;
    const cve = destinos[0].cvegeo;
    return periodosSel.some((p) =>
      setLlavesCpv.has(`${cve}|RANGOS_EDAD_4:${rangoId}|${p}`)
    );
  }

  const totalIndicadoresSel = baseSel.length + rangosSel.length;

  const indicadoresPayload = useMemo(() => {
    const listaBase = INDICADORES_BASE_CPV.filter((i) =>
      baseSel.includes(i.id)
    ).map((i) => ({
      id: i.id,
      descripcion: i.descripcion,
    }));

    const listaRangos = RANGOS_EDAD_CPV.filter((r) =>
      rangosSel.includes(r.id)
    ).map((r) => ({
      id: `RANGOS_EDAD_4:${r.id}`,
      descripcion: r.descripcion,
    }));

    return [...listaBase, ...listaRangos];
  }, [baseSel, rangosSel]);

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
    if (indicadoresPayload.length === 0) {
      setErrorMsg("Marca al menos un indicador o rango de edad.");
      return;
    }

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
            Censos de Población y Vivienda (CPV — ITER + BISE 2.0)
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            Descarga masiva con filtrado exacto:{" "}
            <strong className="text-emerald-400 font-mono">
              {totalIndicadoresSel}
            </strong>{" "}
            indicador(es) ×{" "}
            <strong className="text-emerald-400 font-mono">
              {destinos.length}
            </strong>{" "}
            locación(es) ×{" "}
            <strong className="text-emerald-400 font-mono">
              {periodosSel.length}
            </strong>{" "}
            año(s).
          </p>
        </div>

        <button
          onClick={handleDescargarCPV}
          disabled={
            enviando || destinos.length === 0 || totalIndicadoresSel === 0
          }
          className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-2 transition shadow"
        >
          <DownloadIcon className="w-4 h-4" />
          <span>
            {enviando
              ? "Encolando..."
              : `Descargar CPV (${totalIndicadoresSel} ind.)`}
          </span>
        </button>
      </div>

      {errorMsg && (
        <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
          {errorMsg}
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        {/* Columna izquierda: Años + Totales base */}
        <div className="lg:col-span-4 space-y-5">
          <div className="space-y-2.5">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
                1. Años Censales
              </h3>
              <button
                onClick={() =>
                  setPeriodosSel(
                    periodosSel.length === PERIODOS_CPV.length
                      ? []
                      : PERIODOS_CPV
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

          <div className="space-y-2.5">
            <div className="flex items-center justify-between">
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
                2. Totales Base (ITER / BISE)
              </h3>
              <button
                onClick={() =>
                  setBaseSel(
                    baseSel.length === INDICADORES_BASE_CPV.length
                      ? []
                      : INDICADORES_BASE_CPV.map((i) => i.id)
                  )
                }
                className="text-[11px] font-mono text-emerald-400 hover:underline"
              >
                {baseSel.length === INDICADORES_BASE_CPV.length
                  ? "Ninguno"
                  : "Todos"}
              </button>
            </div>

            <div className="space-y-1.5">
              {INDICADORES_BASE_CPV.map((ind) => {
                const sel = baseSel.includes(ind.id);
                const yaEnBd = estaBaseDescargada(ind.id);
                return (
                  <label
                    key={ind.id}
                    className={`flex items-center justify-between gap-2 p-2.5 rounded-lg border text-xs cursor-pointer transition ${
                      sel
                        ? "bg-emerald-950/30 border-emerald-500/50 text-white"
                        : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                    }`}
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <input
                        type="checkbox"
                        checked={sel}
                        onChange={() => toggleBase(ind.id)}
                      />
                      <span className="font-mono text-[10px] text-emerald-400 shrink-0">
                        {ind.id}
                      </span>
                      <span className="truncate font-medium">
                        {ind.descripcion}
                      </span>
                    </div>

                    {yaEnBd && (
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

        {/* Columna derecha: 21 Rangos quinquenales de edad */}
        <div className="lg:col-span-8 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              3. Rangos Quinquenales de Edad ({rangosSel.length} /{" "}
              {RANGOS_EDAD_CPV.length})
            </h3>
            <div className="flex flex-wrap items-center gap-1.5">
              <button
                onClick={() => setRangosSel(RANGOS_EDAD_CPV.map((r) => r.id))}
                className="px-2 py-1 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 text-[10px] font-mono text-emerald-300"
              >
                Todos (21)
              </button>
              <button
                onClick={() => setRangosSel(IDS_EDAD_LABORAL)}
                className="px-2 py-1 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 text-[10px] font-mono text-cyan-300"
              >
                Edad laboral (15–64)
              </button>
              <button
                onClick={() => setRangosSel([])}
                className="px-2 py-1 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 text-[10px] font-mono text-rose-300"
              >
                Ninguno
              </button>
            </div>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-2 bg-[#0B0F17] p-3 rounded-lg border border-slate-800">
            {RANGOS_EDAD_CPV.map((r) => {
              const sel = rangosSel.includes(r.id);
              const yaEnBd = estaRangoDescargado(r.id);
              return (
                <label
                  key={r.id}
                  title={r.descripcion}
                  className={`flex items-center justify-between gap-1.5 px-2.5 py-2 rounded-lg border text-xs font-mono cursor-pointer transition ${
                    sel
                      ? "bg-emerald-950/30 border-emerald-500/50 text-white font-bold"
                      : "bg-[#111726] border-slate-800 text-slate-400 hover:border-slate-700"
                  }`}
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <input
                      type="checkbox"
                      checked={sel}
                      onChange={() => toggleRango(r.id)}
                    />
                    <span className="truncate">{r.etiqueta} años</span>
                  </div>
                  {yaEnBd && (
                    <CheckCircleIcon className="w-3.5 h-3.5 text-emerald-400 shrink-0" />
                  )}
                </label>
              );
            })}
          </div>

          <p className="text-[11px] text-slate-500">
            Los totales de 2010 y 2020 se cargan en bloque desde los paquetes
            estatales ITER del INEGI y los rangos quinquenales por municipio se
            descargan en lotes paralelos desde BISE 2.0 con caché local en
            disco.
          </p>
        </div>
      </div>
    </div>
  );
}