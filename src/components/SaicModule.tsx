import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DestinoGeo, ItemCatalogoScian } from "../types";
import { CheckCircleIcon, DownloadIcon, RefreshIcon } from "./Icons";

interface Props {
  destinos: DestinoGeo[];
  setLlavesSaic: Set<string>;
  onAbrirHud: () => void;
}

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

export default function SaicModule({
  destinos,
  setLlavesSaic,
  onAbrirHud,
}: Props) {
  const [periodosSeleccionados, setPeriodosSeleccionados] = useState<number[]>([
    2019,
  ]);
  const [catalogo, setCatalogo] = useState<ItemCatalogoScian[]>([]);
  const [seleccionados, setSeleccionados] = useState<string[]>(["31-33"]);
  const [nivelFiltro, setNivelFiltro] = useState<number>(0);
  const [busqueda, setBusqueda] = useState<string>("");
  const [sincronizando, setSincronizando] = useState<boolean>(false);
  const [enviando, setEnviando] = useState<boolean>(false);
  const [errorMsg, setErrorMsg] = useState<string>("");

  const periodoCatalogo = useMemo(
    () =>
      periodosSeleccionados.length > 0
        ? Math.max(...periodosSeleccionados)
        : 2019,
    [periodosSeleccionados]
  );

  useEffect(() => {
    cargarCatalogoLocal(periodoCatalogo);
  }, [periodoCatalogo]);

  async function cargarCatalogoLocal(anio: number) {
    try {
      let items = await invoke<ItemCatalogoScian[]>(
        "obtener_catalogo_scian_local",
        { periodo: anio }
      );
      let filtrados = items.filter((it) => perteneceA3133(it.codigo_scian));
      if (filtrados.length === 0 && anio !== 2019) {
        items = await invoke<ItemCatalogoScian[]>(
          "obtener_catalogo_scian_local",
          { periodo: 2019 }
        );
        filtrados = items.filter((it) => perteneceA3133(it.codigo_scian));
      }
      setCatalogo(filtrados);
    } catch (e) {
      console.error(e);
    }
  }

  async function handleSincronizarCatalogo() {
    setErrorMsg("");
    setSincronizando(true);
    try {
      const items = await invoke<ItemCatalogoScian[]>(
        "sincronizar_catalogo_scian_periodo",
        { periodo: periodoCatalogo }
      );
      setCatalogo(items.filter((it) => perteneceA3133(it.codigo_scian)));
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

  function toggleCodigo(codigo: string) {
    setSeleccionados((prev) =>
      prev.includes(codigo)
        ? prev.filter((c) => c !== codigo)
        : [...prev, codigo]
    );
  }

  const listaVisible = useMemo(() => {
    const q = busqueda.trim().toLowerCase();
    return catalogo.filter((it) => {
      if (nivelFiltro > 0 && it.nivel !== nivelFiltro) return false;
      if (!q) return true;
      return (
        it.codigo_scian.toLowerCase().includes(q) ||
        it.descripcion_scian.toLowerCase().includes(q)
      );
    });
  }, [catalogo, nivelFiltro, busqueda]);

  function marcarSoloVisibles() {
    setSeleccionados(listaVisible.map((it) => it.codigo_scian));
  }

  function expandirHijosSeleccionados() {
    if (seleccionados.length === 0) return;
    const expandido = new Set<string>(seleccionados);
    for (const it of catalogo) {
      const cod = it.codigo_scian;
      for (const base of seleccionados) {
        if (base === "31-33" || cod === base || cod.startsWith(base)) {
          expandido.add(cod);
          break;
        }
      }
    }
    setSeleccionados(Array.from(expandido).sort());
  }

  const actividadesPayload: ItemCatalogoScian[] = useMemo(() => {
    return seleccionados.map((cod) => {
      const encontrado = catalogo.find((c) => c.codigo_scian === cod);
      return (
        encontrado || {
          periodo: periodoCatalogo,
          codigo_scian: cod,
          codigo_padre: cod === "31-33" ? "" : "31-33",
          descripcion_scian:
            cod === "31-33" ? "Industrias manufactureras" : cod,
          nivel: cod === "31-33" ? 2 : cod.length,
          indicador_id: "SAIC_DA_UE_H001A",
        }
      );
    });
  }, [seleccionados, catalogo, periodoCatalogo]);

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
    if (actividadesPayload.length === 0) {
      setErrorMsg("Marca al menos una clave SCIAN de la lista antes de descargar.");
      return;
    }

    setEnviando(true);
    try {
      await invoke("encolar_descarga_saic", {
        solicitud: {
          destinos,
          actividades: actividadesPayload,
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

  function estaDescargadoEnPrimero(cod: string): boolean {
    if (destinos.length === 0 || periodosSeleccionados.length === 0)
      return false;
    const cve = destinos[0].cvegeo;
    return periodosSeleccionados.some((p) =>
      setLlavesSaic.has(`${cve}|${cod}|${p}`)
    );
  }

  return (
    <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
        <div>
          <h2 className="text-sm font-bold text-white">
            SAIC (Datos Abiertos INEGI) — Clave{" "}
            <span className="text-emerald-400 font-mono">31-33</span>
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            Descarga con filtrado exacto:{" "}
            <strong className="text-emerald-400 font-mono">
              {seleccionados.length}
            </strong>{" "}
            clave(s) ×{" "}
            <strong className="text-emerald-400 font-mono">
              {destinos.length}
            </strong>{" "}
            locación(es) ×{" "}
            <strong className="text-emerald-400 font-mono">
              {periodosSeleccionados.length}
            </strong>{" "}
            periodo(s).
          </p>
        </div>

        <div className="flex items-center gap-2">
          <button
            onClick={handleSincronizarCatalogo}
            disabled={sincronizando}
            className="px-3 py-2 rounded-lg bg-slate-900 border border-slate-700 hover:bg-slate-800 text-xs font-medium text-slate-200 flex items-center gap-1.5"
          >
            <RefreshIcon className="w-3.5 h-3.5 text-emerald-400" />
            <span>
              {sincronizando
                ? "Descargando catálogo..."
                : "Sincronizar Catálogo 31-33"}
            </span>
          </button>

          <button
            onClick={handleDescargarSaic}
            disabled={
              enviando || destinos.length === 0 || seleccionados.length === 0
            }
            className="px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-2 shadow"
          >
            <DownloadIcon className="w-4 h-4" />
            <span>
              {enviando
                ? "Encolando..."
                : `Descargar (${seleccionados.length} claves)`}
            </span>
          </button>
        </div>
      </div>

      {errorMsg && (
        <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
          {errorMsg}
        </div>
      )}

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
        <div className="lg:col-span-4 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              1. Periodos Censales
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

          <div className="p-3 rounded-lg bg-[#0B0F17] border border-slate-800 text-xs space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-slate-400 font-mono text-[11px]">
                Selección exacta ({seleccionados.length}):
              </span>
              {seleccionados.length > 0 && (
                <button
                  onClick={() => setSeleccionados([])}
                  className="text-[10px] font-mono text-rose-400 hover:underline"
                >
                  Limpiar
                </button>
              )}
            </div>

            <div className="text-emerald-400 font-mono font-bold break-words max-h-24 overflow-y-auto">
              {seleccionados.length === 0
                ? "Ninguna clave marcada"
                : seleccionados.slice(0, 20).join(", ") +
                  (seleccionados.length > 20
                    ? ` ... (+${seleccionados.length - 20})`
                    : "")}
            </div>

            <p className="text-[11px] text-slate-500 leading-relaxed">
              Solo se guardarán en SQLite las claves marcadas aquí. Si deseas
              bajar un nivel completo (ej. solo <strong>3d</strong>), filtra ese
              nivel y pulsa <strong>Marcar visibles</strong>.
            </p>
          </div>
        </div>

        <div className="lg:col-span-8 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              2. Claves dentro de 31-33 ({listaVisible.length})
            </h3>
            <div className="flex flex-wrap items-center gap-1">
              {[0, 2, 3, 4, 5, 6].map((n) => (
                <button
                  key={n}
                  onClick={() => setNivelFiltro(n)}
                  className={`px-2 py-1 rounded text-[10px] font-mono border ${
                    nivelFiltro === n
                      ? "bg-emerald-600 text-white border-emerald-500"
                      : "bg-[#0B0F17] text-slate-400 border-slate-800"
                  }`}
                >
                  {n === 0 ? "Todos" : `${n}d`}
                </button>
              ))}
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <input
              type="text"
              value={busqueda}
              onChange={(e) => setBusqueda(e.target.value)}
              placeholder="Filtrar clave 311, 3116, 325, 336..."
              className="flex-1 min-w-[200px] bg-[#0B0F17] border border-slate-700 rounded-lg px-3 py-2 text-xs text-white"
            />
            <button
              onClick={marcarSoloVisibles}
              disabled={listaVisible.length === 0}
              className="px-2.5 py-2 rounded-lg bg-slate-900 border border-slate-700 hover:bg-slate-800 disabled:opacity-40 text-[11px] font-mono text-emerald-300"
            >
              Marcar visibles ({listaVisible.length})
            </button>
            <button
              onClick={expandirHijosSeleccionados}
              disabled={seleccionados.length === 0 || catalogo.length === 0}
              className="px-2.5 py-2 rounded-lg bg-slate-900 border border-slate-700 hover:bg-slate-800 disabled:opacity-40 text-[11px] font-mono text-cyan-300"
              title="Agrega las subramas y clases hijas de las claves marcadas"
            >
              + Subniveles
            </button>
          </div>

          <div className="max-h-64 overflow-y-auto space-y-1.5 bg-[#0B0F17] p-2.5 rounded-lg border border-slate-800">
            {listaVisible.length === 0 ? (
              <div className="p-4 text-center text-xs text-slate-400">
                Pulsa <strong>Sincronizar Catálogo 31-33</strong> para listar
                todas las subclaves oficiales y elegir exactamente cuáles
                descargar.
              </div>
            ) : (
              listaVisible.map((it) => {
                const sel = seleccionados.includes(it.codigo_scian);
                const yaEnBd = estaDescargadoEnPrimero(it.codigo_scian);
                return (
                  <label
                    key={it.codigo_scian}
                    className={`flex items-center justify-between gap-2 px-3 py-2 rounded text-xs cursor-pointer border ${
                      sel
                        ? "bg-emerald-950/30 border-emerald-500/40 text-white"
                        : "border-transparent text-slate-300 hover:bg-slate-900"
                    }`}
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <input
                        type="checkbox"
                        checked={sel}
                        onChange={() => toggleCodigo(it.codigo_scian)}
                      />
                      <span className="font-mono font-bold text-cyan-400 shrink-0">
                        {it.codigo_scian}
                      </span>
                      <span className="truncate">{it.descripcion_scian}</span>
                    </div>

                    {yaEnBd && (
                      <span className="inline-flex items-center gap-1 text-[10px] font-mono text-emerald-400 shrink-0">
                        <CheckCircleIcon className="w-3.5 h-3.5" />
                        <span>En BD</span>
                      </span>
                    )}
                  </label>
                );
              })
            )}
          </div>
        </div>
      </div>
    </div>
  );
}