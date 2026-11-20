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
    2019, 2024,
  ]);
  const [catalogo, setCatalogo] = useState<ItemCatalogoScian[]>([]);
  const [seleccionados, setSeleccionados] = useState<string[]>(["31-33"]);
  const [nivelFiltro, setNivelFiltro] = useState<number>(0);
  const [busqueda, setBusqueda] = useState<string>("");
  const [sincronizando, setSincronizando] = useState<boolean>(false);
  const [enviando, setEnviando] = useState<boolean>(false);
  const [errorMsg, setErrorMsg] = useState<string>("");

  useEffect(() => {
    cargarCatalogoLocal();
  }, []);

  async function cargarCatalogoLocal() {
    try {
      const items = await invoke<ItemCatalogoScian[]>(
        "obtener_catalogo_scian_local",
        { periodo: 2019 }
      );
      let filtrados = items.filter((it) => perteneceA3133(it.codigo_scian));
      if (filtrados.length === 0) {
        const items24 = await invoke<ItemCatalogoScian[]>(
          "obtener_catalogo_scian_local",
          { periodo: 2024 }
        );
        filtrados = items24.filter((it) => perteneceA3133(it.codigo_scian));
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
      const periodoBase = periodosSeleccionados[0] ?? 2024;
      const items = await invoke<ItemCatalogoScian[]>(
        "sincronizar_catalogo_scian_periodo",
        { periodo: periodoBase }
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

  const actividadesPayload: ItemCatalogoScian[] = useMemo(() => {
    const basePeriodo = periodosSeleccionados[0] ?? 2024;
    if (seleccionados.length === 0) {
      return [
        {
          periodo: basePeriodo,
          codigo_scian: "31-33",
          codigo_padre: "",
          descripcion_scian: "Industrias manufactureras",
          nivel: 2,
          indicador_id: "SAIC_DA_UE_H001A",
        },
      ];
    }
    return seleccionados.map((cod) => {
      const encontrado = catalogo.find((c) => c.codigo_scian === cod);
      return (
        encontrado || {
          periodo: basePeriodo,
          codigo_scian: cod,
          codigo_padre: cod === "31-33" ? "" : "31-33",
          descripcion_scian:
            cod === "31-33" ? "Industrias manufactureras" : cod,
          nivel: cod === "31-33" ? 2 : cod.length,
          indicador_id: "SAIC_DA_UE_H001A",
        }
      );
    });
  }, [seleccionados, catalogo, periodosSeleccionados]);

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
            Descarga automática estatal y municipal (2 a 6 dígitos) con Unidades
            Económicas y Personal Ocupado para{" "}
            <strong className="text-emerald-400 font-mono">
              {destinos.length}
            </strong>{" "}
            locaciones.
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

          <div className="p-3 rounded-lg bg-[#0B0F17] border border-slate-800 text-xs space-y-1.5">
            <div className="text-slate-400 font-mono text-[11px]">
              Ramas activas para descarga:
            </div>
            <div className="text-emerald-400 font-mono font-bold break-words">
              {actividadesPayload.map((a) => a.codigo_scian).join(", ")}
            </div>
            <p className="text-[11px] text-slate-500 leading-relaxed">
              Al dejar marcado <strong>31-33</strong> se descargan
              automáticamente todos los subsectores, ramas, subramas y clases
              (2d–6d) de los municipios elegidos.
            </p>
          </div>
        </div>

        <div className="lg:col-span-8 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              2. Claves dentro de 31-33 ({listaVisible.length})
            </h3>
            <div className="flex items-center gap-1">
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

          <input
            type="text"
            value={busqueda}
            onChange={(e) => setBusqueda(e.target.value)}
            placeholder="Filtrar clave 311, 3116, 325, 336..."
            className="w-full bg-[#0B0F17] border border-slate-700 rounded-lg px-3 py-2 text-xs text-white"
          />

          <div className="max-h-64 overflow-y-auto space-y-1.5 bg-[#0B0F17] p-2.5 rounded-lg border border-slate-800">
            {listaVisible.length === 0 ? (
              <div className="p-4 text-center text-xs text-slate-400 space-y-1">
                <div>
                  Presiona <strong>Descargar 31-33</strong> directamente (o{" "}
                  <strong>Sincronizar Catálogo 31-33</strong>) para cargar todas
                  las subclaves oficiales del INEGI.
                </div>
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