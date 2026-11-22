import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CheckCircleIcon, DownloadIcon } from "./Icons";

interface Props {
  cveEnt: string;
  nomEnt: string;
  setLlavesSaic: Set<string>;
  onAbrirHud: () => void;
}

const PERIODOS_SAIC = [2004, 2009, 2014, 2019, 2024];

export default function SaicModule({
  cveEnt,
  nomEnt,
  setLlavesSaic,
  onAbrirHud,
}: Props) {
  const [periodosSel, setPeriodosSel] = useState<number[]>([2019, 2024]);
  const [enviando, setEnviando] = useState(false);
  const [errorMsg, setErrorMsg] = useState("");

  const aniosEnBd = useMemo(() => {
    const encontrados = new Set<number>();
    for (const llave of setLlavesSaic) {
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
  }, [setLlavesSaic, cveEnt]);

  function togglePeriodo(anio: number) {
    setPeriodosSel((prev) =>
      prev.includes(anio) ? prev.filter((a) => a !== anio) : [...prev, anio]
    );
  }

  async function handleDescargarSaic() {
    setErrorMsg("");
    if (periodosSel.length === 0) {
      setErrorMsg("Marca al menos un periodo censal SAIC.");
      return;
    }

    setEnviando(true);
    try {
      await invoke("encolar_descarga_saic", {
        solicitud: {
          cve_ent: cveEnt,
          nom_ent: nomEnt,
          periodos: periodosSel,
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
            Censos Económicos SAIC — Datos Abiertos INEGI (Sector{" "}
            <span className="text-emerald-400 font-mono">31-33</span> completo)
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            Entidad seleccionada:{" "}
            <strong className="text-emerald-400 font-mono">
              {cveEnt} - {nomEnt}
            </strong>
            . Descarga directa desde{" "}
            <code className="text-cyan-400 font-mono">
              conjunto_de_datos_ce_{"{estado}"}_{"{año}"}_csv.zip
            </code>{" "}
            con todos los municipios y todas las claves 31-33 (2 a 6 dígitos).
          </p>
        </div>

        <button
          onClick={handleDescargarSaic}
          disabled={enviando || periodosSel.length === 0}
          className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-2 transition shadow"
        >
          <DownloadIcon className="w-4 h-4" />
          <span>
            {enviando
              ? "Encolando..."
              : `Descargar SAIC Completo (${periodosSel.length} año(s))`}
          </span>
        </button>
      </div>

      {errorMsg && (
        <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
          {errorMsg}
        </div>
      )}

      <div className="space-y-3">
        <div className="flex items-center justify-between">
          <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
            Selecciona los periodos económicos a descargar
          </h3>
          <button
            onClick={() =>
              setPeriodosSel(
                periodosSel.length === PERIODOS_SAIC.length ? [] : PERIODOS_SAIC
              )
            }
            className="text-[11px] font-mono text-emerald-400 hover:underline"
          >
            {periodosSel.length === PERIODOS_SAIC.length
              ? "Desmarcar todos"
              : "Marcar todos"}
          </button>
        </div>

        <div className="grid grid-cols-2 sm:grid-cols-5 gap-3">
          {PERIODOS_SAIC.map((anio) => {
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
                  <span>CE {anio}</span>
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

        <p className="text-[11px] text-slate-500">
          Inserta automáticamente Unidades Económicas (`UE`), Personal Ocupado
          (`H001A`), reservas Art. 38 y el catálogo de nombres SCIAN para todo el
          sector manufacturero `31-33` (sin necesidad de sincronizar catálogos
          aparte).
        </p>
      </div>
    </div>
  );
}