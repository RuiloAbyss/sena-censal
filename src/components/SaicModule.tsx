import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DestinoGeo, ItemCatalogoScian } from "../types";
import { CheckCircleIcon, DownloadIcon, RefreshIcon } from "./Icons";

interface Props {
  destinos: DestinoGeo[];
  setLlavesSaic: Set<string>;
  onAbrirHud: () => void;
}

const PERIODOS_SAIC = [2004, 2009, 2014, 2019, 2024];

export default function SaicModule({
  destinos,
  setLlavesSaic,
  onAbrirHud,
}: Props) {
  const [periodosSeleccionados, setPeriodosSeleccionados] = useState<number[]>([
    2019, 2024,
  ]);
  const [itemSector, setItemSector] = useState<ItemCatalogoScian>({
    periodo: 2024,
    codigo_scian: "31-33",
    codigo_padre: "",
    descripcion_scian: "Sector 31-33. Industrias manufactureras",
    nivel: 2,
    indicador_id: "5300000018",
  });
  const [sincronizando, setSincronizando] = useState<boolean>(false);
  const [enviando, setEnviando] = useState<boolean>(false);
  const [errorMsg, setErrorMsg] = useState<string>("");

  useEffect(() => {
    invoke<ItemCatalogoScian[]>("obtener_catalogo_scian_local", {
      periodo: 2024,
    })
      .then((items) => {
        const nodo = items.find((i) => i.codigo_scian === "31-33");
        if (nodo) setItemSector(nodo);
      })
      .catch(console.error);
  }, []);

  async function handleSincronizarBise() {
    setErrorMsg("");
    setSincronizando(true);
    try {
      const periodoBase = periodosSeleccionados[0] ?? 2024;
      const items = await invoke<ItemCatalogoScian[]>(
        "sincronizar_catalogo_scian_periodo",
        { periodo: periodoBase }
      );
      const nodo = items.find((i) => i.codigo_scian === "31-33");
      if (nodo) setItemSector(nodo);
      onAbrirHud();
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setSincronizando(false);
    }
  }

  function togglePeriodoDescarga(anio: number) {
    setPeriodosSeleccionados((prev) =>
      prev.includes(anio) ? prev.filter((a) => a !== anio) : [...prev, anio]
    );
  }

  async function handleDescargarSaic() {
    setErrorMsg("");
    if (destinos.length === 0) {
      setErrorMsg("Selecciona al menos una locación geográfica arriba.");
      return;
    }
    if (periodosSeleccionados.length === 0) {
      setErrorMsg("Selecciona al menos un periodo censal.");
      return;
    }

    setEnviando(true);
    try {
      await invoke("encolar_descarga_saic", {
        solicitud: {
          destinos,
          actividades: [itemSector],
          periodos_filtro: periodosSeleccionados,
        },
      });
      onAbrirHud();
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setEnviando(false);
    }
  }

  const yaDescargado =
    destinos.length > 0 &&
    periodosSeleccionados.some((p) =>
      setLlavesSaic.has(`${destinos[0].cvegeo}|31-33|${p}`)
    );

  return (
    <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
        <div>
          <h2 className="text-sm font-bold text-white">
            SAIC (BISE 2.0) — Clave{" "}
            <span className="text-emerald-400 font-mono">31-33</span>
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            Descarga directa desde BISE 2.0 de Unidades Económicas y Personal
            Ocupado Total para{" "}
            <strong className="text-emerald-400 font-mono">
              {destinos.length}
            </strong>{" "}
            locaciones.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={handleSincronizarBise}
            disabled={sincronizando}
            className="px-3 py-2 rounded-lg bg-slate-900 border border-slate-700 hover:bg-slate-800 text-xs font-medium text-slate-200 flex items-center gap-1.5"
          >
            <RefreshIcon className="w-3.5 h-3.5 text-emerald-400" />
            <span>
              {sincronizando ? "Verificando BISE..." : "Verificar IDs BISE"}
            </span>
          </button>

          <button
            onClick={handleDescargarSaic}
            disabled={enviando || destinos.length === 0}
            className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-2 shadow"
          >
            <DownloadIcon className="w-4 h-4" />
            <span>{enviando ? "Encolando..." : "Descargar 31-33"}</span>
          </button>
        </div>
      </div>

      {errorMsg && (
        <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
          {errorMsg}
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        <div className="lg:col-span-5 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              1. Periodos Censales SAIC
            </h3>
            <button
              onClick={() =>
                setPeriodosSeleccionados(
                  periodosSeleccionados.length === PERIODOS_SAIC.length
                    ? []
                    : PERIODOS_SAIC
                )
              }
              className="text-[11px] font-mono text-emerald-400 hover:underline"
            >
              {periodosSeleccionados.length === PERIODOS_SAIC.length
                ? "Desmarcar"
                : "Todos"}
            </button>
          </div>
          <div className="grid grid-cols-2 gap-2">
            {PERIODOS_SAIC.map((anio) => {
              const sel = periodosSeleccionados.includes(anio);
              return (
                <label
                  key={anio}
                  className={`flex items-center gap-2 p-2.5 rounded-lg border text-xs font-mono cursor-pointer transition ${
                    sel
                      ? "bg-emerald-950/30 border-emerald-500/50 text-white font-bold"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400"
                  }`}
                >
                  <input
                    type="checkbox"
                    checked={sel}
                    onChange={() => togglePeriodoDescarga(anio)}
                  />
                  <span>CE {anio}</span>
                </label>
              );
            })}
          </div>
        </div>

        <div className="lg:col-span-7 space-y-3">
          <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
            2. Indicador Activo en BISE 2.0
          </h3>

          <div className="p-4 rounded-lg bg-[#0B0F17] border border-emerald-500/30 space-y-2.5">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2.5">
                <span className="px-2 py-0.5 rounded bg-cyan-500/15 border border-cyan-500/30 font-mono text-xs font-bold text-cyan-300">
                  {itemSector.codigo_scian}
                </span>
                <span className="text-sm font-semibold text-white">
                  {itemSector.descripcion_scian}
                </span>
              </div>

              {yaDescargado && (
                <span className="inline-flex items-center gap-1 text-[11px] font-mono text-emerald-400 shrink-0">
                  <CheckCircleIcon className="w-4 h-4" />
                  <span>En BD</span>
                </span>
              )}
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 pt-1 text-xs">
              <div className="p-2.5 rounded bg-[#111726] border border-slate-800">
                <div className="text-[10px] font-mono uppercase text-slate-400">
                  Variable 1
                </div>
                <div className="text-emerald-300 font-medium mt-0.5">
                  Unidades Económicas (BISE 2.0)
                </div>
              </div>
              <div className="p-2.5 rounded bg-[#111726] border border-slate-800">
                <div className="text-[10px] font-mono uppercase text-slate-400">
                  Variable 2
                </div>
                <div className="text-white font-medium mt-0.5">
                  Personal Ocupado Total (BISE 2.0)
                </div>
              </div>
            </div>

            <div className="text-[11px] font-mono text-slate-500">
              IDs BISE detectados: {itemSector.indicador_id}
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}