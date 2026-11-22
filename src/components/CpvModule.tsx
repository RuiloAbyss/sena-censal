import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { CheckCircleIcon, DownloadIcon } from "./Icons";

interface Props {
  cveEnt: string;
  nomEnt: string;
  setLlavesCpv: Set<string>;
  onAbrirHud: () => void;
}

interface PasoDepuracion {
  fuente: string;
  periodo: number;
  paso_num: number;
  nombre: string;
  estado: "EN_CURSO" | "OK" | "AVISO" | "ERROR" | string;
  detalle: string;
}

const PERIODOS_CPV = [1990, 2000, 2010, 2020];

export default function CpvModule({
  cveEnt,
  nomEnt,
  setLlavesCpv,
  onAbrirHud,
}: Props) {
  const [periodosSel, setPeriodosSel] = useState<number[]>([2010, 2020]);
  const [forzarRedescarga, setForzarRedescarga] = useState(false);
  const [enviando, setEnviando] = useState(false);
  const [errorMsg, setErrorMsg] = useState("");
  const [pasosDebug, setPasosDebug] = useState<PasoDepuracion[]>([]);
  const [copiado, setCopiado] = useState(false);

  useEffect(() => {
    const unlistenReset = listen<string>("pipeline:debug_reset", (ev) => {
      if (ev.payload === "CPV") {
        setPasosDebug([]);
      }
    });

    const unlistenStep = listen<PasoDepuracion>("pipeline:debug_step", (ev) => {
      const nuevo = ev.payload;
      if (nuevo.fuente !== "CPV") return;
      setPasosDebug((prev) => {
        const idx = prev.findIndex(
          (p) => p.periodo === nuevo.periodo && p.paso_num === nuevo.paso_num
        );
        if (idx >= 0) {
          const copia = [...prev];
          copia[idx] = nuevo;
          return copia;
        }
        return [...prev, nuevo].sort((a, b) =>
          a.periodo !== b.periodo
            ? a.periodo - b.periodo
            : a.paso_num - b.paso_num
        );
      });
    });

    return () => {
      unlistenReset.then((f) => f());
      unlistenStep.then((f) => f());
    };
  }, []);

  const aniosEnBd = useMemo(() => {
    const encontrados = new Set<number>();
    for (const llave of setLlavesCpv) {
      const partes = llave.split("|");
      if (partes.length < 3) continue;
      const geo = partes[0];
      const per = Number(partes[2]);
      const coincideEnt =
        cveEnt === "00"
          ? geo === "00"
          : geo === cveEnt || (geo.length === 5 && geo.startsWith(cveEnt));
      if (coincideEnt && !Number.isNaN(per)) {
        encontrados.add(per);
      }
    }
    return encontrados;
  }, [setLlavesCpv, cveEnt]);

  const pasosPorPeriodo = useMemo(() => {
    const mapa = new Map<number, PasoDepuracion[]>();
    for (const p of pasosDebug) {
      const lista = mapa.get(p.periodo) || [];
      lista.push(p);
      mapa.set(p.periodo, lista);
    }
    return Array.from(mapa.entries()).sort((a, b) => a[0] - b[0]);
  }, [pasosDebug]);

  function togglePeriodo(anio: number) {
    setPeriodosSel((prev) =>
      prev.includes(anio) ? prev.filter((a) => a !== anio) : [...prev, anio]
    );
  }

  async function handleDescargarCPV() {
    setErrorMsg("");
    if (periodosSel.length === 0) {
      setErrorMsg("Marca al menos un año censal CPV.");
      return;
    }

    setPasosDebug([]);
    setEnviando(true);
    try {
      await invoke("encolar_descarga_cpv", {
        solicitud: {
          cve_ent: cveEnt,
          nom_ent: nomEnt,
          periodos: periodosSel,
          forzar_redescarga: forzarRedescarga,
        },
      });
      onAbrirHud();
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setEnviando(false);
    }
  }

  function handleCopiarTraza() {
    const texto = pasosPorPeriodo
      .map(([per, lista]) => {
        const encabezado = `=== CPV ${per} (${cveEnt} - ${nomEnt}) ===`;
        const cuerpo = lista
          .map(
            (p) =>
              `[Paso ${p.paso_num} - ${p.estado}] ${p.nombre}: ${p.detalle}`
          )
          .join("\n");
        return `${encabezado}\n${cuerpo}`;
      })
      .join("\n\n");

    navigator.clipboard.writeText(texto).then(() => {
      setCopiado(true);
      setTimeout(() => setCopiado(false), 2000);
    });
  }

  function clasesBadgeEstado(estado: string): string {
    switch (estado) {
      case "OK":
        return "bg-emerald-500/20 text-emerald-300 border-emerald-500/40";
      case "AVISO":
        return "bg-amber-500/20 text-amber-300 border-amber-500/40";
      case "ERROR":
        return "bg-rose-500/20 text-rose-300 border-rose-500/40";
      default:
        return "bg-cyan-500/20 text-cyan-300 border-cyan-500/40 animate-pulse";
    }
  }

  function clasesBordePaso(estado: string): string {
    switch (estado) {
      case "OK":
        return "border-emerald-500/30 bg-emerald-950/10";
      case "AVISO":
        return "border-amber-500/30 bg-amber-950/10";
      case "ERROR":
        return "border-rose-500/40 bg-rose-950/20";
      default:
        return "border-cyan-500/30 bg-cyan-950/15";
    }
  }

  return (
    <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
        <div>
          <h2 className="text-sm font-bold text-white">
            Censos de Población y Vivienda (CPV — Archivos Oficiales INEGI)
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            Entidad seleccionada:{" "}
            <strong className="text-emerald-400 font-mono">
              {cveEnt} - {nomEnt}
            </strong>
            . Descarga directa sin BISE con estado, todos los municipios,
            totales por sexo y los 21 rangos de edad.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <label className="flex items-center gap-1.5 text-[11px] font-mono text-slate-300 cursor-pointer bg-[#0B0F17] border border-slate-700 rounded-lg px-2.5 py-2">
            <input
              type="checkbox"
              checked={forzarRedescarga}
              onChange={(e) => setForzarRedescarga(e.target.checked)}
            />
            <span>Ignorar caché</span>
          </label>

          <button
            onClick={handleDescargarCPV}
            disabled={enviando || periodosSel.length === 0}
            className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-2 transition shadow"
          >
            <DownloadIcon className="w-4 h-4" />
            <span>
              {enviando
                ? "Encolando..."
                : `Descargar CPV Completo (${periodosSel.length} año(s))`}
            </span>
          </button>
        </div>
      </div>

      {errorMsg && (
        <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
          {errorMsg}
        </div>
      )}

      <div className="space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
            Selecciona los periodos censales a descargar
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
              ? "Desmarcar todos"
              : "Marcar todos"}
          </button>
        </div>

        <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
          {PERIODOS_CPV.map((anio) => {
            const sel = periodosSel.includes(anio);
            const yaEnBd = aniosEnBd.has(anio);
            return (
              <label
                key={anio}
                className={`flex items-center justify-between gap-2 p-3.5 rounded-lg border text-xs font-mono cursor-pointer transition ${
                  sel
                    ? "bg-emerald-950/30 border-emerald-500/60 text-white font-bold"
                    : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                }`}
              >
                <div className="flex items-center gap-2.5">
                  <input
                    type="checkbox"
                    checked={sel}
                    onChange={() => togglePeriodo(anio)}
                  />
                  <span>Censo {anio}</span>
                </div>
                {yaEnBd && (
                  <span className="inline-flex items-center gap-1 text-[10px] text-emerald-400">
                    <CheckCircleIcon className="w-3.5 h-3.5" />
                    <span>BD</span>
                  </span>
                )}
              </label>
            );
          })}
        </div>
      </div>

      {/* PANEL VISUAL DE DEPURACIÓN PASO A PASO */}
      {pasosPorPeriodo.length > 0 && (
        <div className="bg-[#0B0F17] border border-slate-800 rounded-lg p-4 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 pb-2.5">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-cyan-300">
                Monitor Visual de Depuración — Pipeline CPV (6 pasos)
              </h3>
              <p className="text-[11px] text-slate-400">
                Inspección en vivo de caché, descarga HTTP, hojas del Excel,
                parsers, mapeo geográfico y SQLite.
              </p>
            </div>
            <div className="flex items-center gap-2">
              <button
                onClick={handleCopiarTraza}
                className="px-2.5 py-1 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 text-[11px] font-mono text-emerald-300"
              >
                {copiado ? "Copiado ✓" : "Copiar traza"}
              </button>
              <button
                onClick={() => setPasosDebug([])}
                className="px-2.5 py-1 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 text-[11px] font-mono text-slate-400"
              >
                Limpiar
              </button>
            </div>
          </div>

          <div className="space-y-4">
            {pasosPorPeriodo.map(([periodo, lista]) => (
              <div key={periodo} className="space-y-2">
                <div className="text-xs font-mono font-bold text-white flex items-center gap-2">
                  <span className="px-2 py-0.5 rounded bg-slate-800 text-cyan-300">
                    CPV {periodo}
                  </span>
                  <span className="text-slate-400 font-normal">
                    ({lista.length} paso(s) registrados)
                  </span>
                </div>

                <div className="space-y-1.5">
                  {lista.map((p) => (
                    <div
                      key={`${p.periodo}-${p.paso_num}`}
                      className={`rounded-lg border p-2.5 text-xs space-y-1 ${clasesBordePaso(
                        p.estado
                      )}`}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <div className="flex items-center gap-2 font-semibold text-slate-100">
                          <span className="w-5 h-5 rounded-full bg-slate-900 border border-slate-700 inline-flex items-center justify-center font-mono text-[10px] text-cyan-300 shrink-0">
                            {p.paso_num}
                          </span>
                          <span>{p.nombre}</span>
                        </div>
                        <span
                          className={`px-2 py-0.5 rounded border text-[10px] font-mono font-bold shrink-0 ${clasesBadgeEstado(
                            p.estado
                          )}`}
                        >
                          {p.estado}
                        </span>
                      </div>
                      <div className="pl-7 font-mono text-[11px] text-slate-300 break-words leading-relaxed">
                        {p.detalle}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}