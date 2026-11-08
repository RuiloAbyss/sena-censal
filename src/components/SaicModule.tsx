import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DestinoGeo, ItemCatalogoScian } from "../types";
import { CheckCircleIcon, ChevronRightIcon, DownloadIcon } from "./Icons";

interface Props {
  destinos: DestinoGeo[];
  setLlavesSaic: Set<string>;
  onAbrirHud: () => void;
}

interface NodoArbolScian {
  item: ItemCatalogoScian;
  hijos: NodoArbolScian[];
}

const PERIODOS_SAIC = [2004, 2009, 2014, 2019, 2024];

const ETIQUETA_NIVEL: Record<number, { txt: string; badge: string }> = {
  2: { txt: "Sector (2d)", badge: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30" },
  3: { txt: "Subsector (3d)", badge: "bg-teal-500/15 text-teal-300 border-teal-500/30" },
  4: { txt: "Rama (4d)", badge: "bg-cyan-500/15 text-cyan-300 border-cyan-500/30" },
  5: { txt: "Subrama (5d)", badge: "bg-sky-500/15 text-sky-300 border-sky-500/30" },
  6: { txt: "Clase (6d)", badge: "bg-indigo-500/15 text-indigo-300 border-indigo-500/30" },
};

function construirArbolDesdeSQLite(items: ItemCatalogoScian[]): NodoArbolScian[] {
  const mapa = new Map<string, NodoArbolScian>();
  const raices: NodoArbolScian[] = [];

  for (const it of items) {
    mapa.set(it.codigo_scian, { item: it, hijos: [] });
  }

  for (const it of items) {
    const nodo = mapa.get(it.codigo_scian)!;
    if (it.codigo_padre && mapa.has(it.codigo_padre)) {
      mapa.get(it.codigo_padre)!.hijos.push(nodo);
    } else {
      raices.push(nodo);
    }
  }

  return raices;
}

function obtenerCodigosSubarbol(nodo: NodoArbolScian): string[] {
  let res = [nodo.item.codigo_scian];
  for (const h of nodo.hijos) {
    res = res.concat(obtenerCodigosSubarbol(h));
  }
  return res;
}

export default function SaicModule({ destinos, setLlavesSaic, onAbrirHud }: Props) {
  const [periodoActivo, setPeriodoActivo] = useState<number>(2024);
  const [catalogoPeriodo, setCatalogoPeriodo] = useState<ItemCatalogoScian[]>([]);
  const [sincronizandoClaves, setSincronizandoClaves] = useState(false);
  const [errorApi, setErrorApi] = useState("");

  const [scianSel, setScianSel] = useState<string[]>([]);
  const [expandidos, setExpandidos] = useState<Record<string, boolean>>({});
  const [busqueda, setBusqueda] = useState("");
  const [nivelFiltro, setNivelFiltro] = useState<number>(0);

  // Cada vez que el usuario cambia de periodo censal, consulta la tabla local `cat_scian`
  useEffect(() => {
    consultarClavesGuardadasEnSQLite(periodoActivo);
  }, [periodoActivo]);

  async function consultarClavesGuardadasEnSQLite(periodo: number) {
    setErrorApi("");
    try {
      const guardadas = await invoke<ItemCatalogoScian[]>("obtener_catalogo_scian_local", {
        periodo,
      });
      setCatalogoPeriodo(guardadas);
      setScianSel([]);
    } catch (e) {
      setErrorApi(String(e));
    }
  }

  // Descarga todas las claves SCIAN del periodo desde la API del INEGI y las graba en `cat_scian`
  async function handleDescargarClavesDePeriodo() {
    setSincronizandoClaves(true);
    setErrorApi("");
    onAbrirHud();
    try {
      const nuevasClaves = await invoke<ItemCatalogoScian[]>(
        "sincronizar_catalogo_scian_periodo",
        { periodo: periodoActivo }
      );
      setCatalogoPeriodo(nuevasClaves);
    } catch (e) {
      setErrorApi(String(e));
    } finally {
      setSincronizandoClaves(false);
    }
  }

  const arbolScian = useMemo(
    () => construirArbolDesdeSQLite(catalogoPeriodo),
    [catalogoPeriodo]
  );
  const setSeleccionados = useMemo(() => new Set(scianSel), [scianSel]);

  // Selección y deselección en cascada: Padre <-> Todos los Hijos
  function handleToggleCascadaPadreHijos(nodo: NodoArbolScian) {
    const todosDelSubarbol = obtenerCodigosSubarbol(nodo);
    const estaMarcado = setSeleccionados.has(nodo.item.codigo_scian);

    setScianSel((prev) => {
      if (estaMarcado) {
        const quitar = new Set(todosDelSubarbol);
        return prev.filter((c) => !quitar.has(c));
      } else {
        return Array.from(new Set([...prev, ...todosDelSubarbol]));
      }
    });
  }

  function tieneAlgunosHijosMarcados(nodo: NodoArbolScian): boolean {
    if (nodo.hijos.length === 0) return false;
    const hijos = obtenerCodigosSubarbol(nodo).slice(1);
    const marcados = hijos.filter((c) => setSeleccionados.has(c)).length;
    return marcados > 0 && marcados < hijos.length;
  }

  function estaNodoDescargadoEnSeleccion(nodo: NodoArbolScian): boolean {
    if (destinos.length === 0) return false;
    const codigos = obtenerCodigosSubarbol(nodo);
    for (const d of destinos) {
      for (const cod of codigos) {
        if (!setLlavesSaic.has(`${d.cvegeo}|${cod}|${periodoActivo}`)) {
          return false;
        }
      }
    }
    return true;
  }

  async function handleDescargarDatosEconomicos() {
    if (scianSel.length === 0 || destinos.length === 0) return;
    onAbrirHud();
    const actividades = catalogoPeriodo.filter((it) =>
      setSeleccionados.has(it.codigo_scian)
    );
    await invoke("encolar_descarga_saic", {
      solicitud: {
        destinos,
        actividades,
        periodos_filtro: [periodoActivo],
      },
    });
  }

  function renderNodo(nodo: NodoArbolScian, profundidad = 0) {
    const { codigo_scian, descripcion_scian, nivel } = nodo.item;
    const q = busqueda.trim().toLowerCase();
    const okTexto =
      !q ||
      codigo_scian.toLowerCase().includes(q) ||
      descripcion_scian.toLowerCase().includes(q);
    const okNivel = nivelFiltro === 0 || nivel === nivelFiltro;
    const mostrar = okTexto && okNivel;

    const abierto = Boolean(expandidos[codigo_scian]) || q !== "" || nivelFiltro !== 0;
    const checked = setSeleccionados.has(codigo_scian);
    const parcial = tieneAlgunosHijosMarcados(nodo);
    const descargado = estaNodoDescargadoEnSeleccion(nodo);
    const numHijos = obtenerCodigosSubarbol(nodo).length - 1;
    const info = ETIQUETA_NIVEL[nivel] || {
      txt: `Nivel ${nivel}`,
      badge: "bg-slate-800 text-slate-300",
    };

    return (
      <div key={codigo_scian} className="select-none">
        {mostrar && (
          <div
            style={{ marginLeft: `${nivelFiltro === 0 ? profundidad * 18 : 0}px` }}
            className={`flex items-center justify-between px-3 py-2 my-1 rounded-lg border text-xs transition ${
              checked
                ? "bg-emerald-950/30 border-emerald-500/50 text-white"
                : parcial
                ? "bg-emerald-950/15 border-emerald-500/30 text-slate-200"
                : "bg-[#0B0F17] border-slate-800 text-slate-300"
            }`}
          >
            <div className="flex items-center gap-2 min-w-0 flex-1">
              {nodo.hijos.length > 0 && nivelFiltro === 0 ? (
                <button
                  onClick={() =>
                    setExpandidos((prev) => ({
                      ...prev,
                      [codigo_scian]: !prev[codigo_scian],
                    }))
                  }
                  className="p-1 rounded hover:bg-slate-800 text-slate-400 hover:text-white"
                >
                  <ChevronRightIcon expanded={abierto} />
                </button>
              ) : (
                <span className="w-5 inline-block" />
              )}

              <input
                type="checkbox"
                checked={checked}
                ref={(el) => {
                  if (el) el.indeterminate = !checked && parcial;
                }}
                onChange={() => handleToggleCascadaPadreHijos(nodo)}
                className="cursor-pointer"
              />

              <span className="font-mono font-bold text-[11px] px-2 py-0.5 rounded bg-slate-900 text-emerald-400 border border-slate-800 shrink-0">
                {codigo_scian}
              </span>

              <span
                className={`text-[10px] font-mono px-1.5 py-0.5 rounded border shrink-0 ${info.badge}`}
              >
                {info.txt}
              </span>

              <span className="truncate font-medium" title={descripcion_scian}>
                {descripcion_scian}
              </span>

              {numHijos > 0 && (
                <span className="text-[10px] font-mono text-slate-500 shrink-0">
                  (+{numHijos} hijos)
                </span>
              )}
            </div>

            {descargado && (
              <CheckCircleIcon className="w-4 h-4 text-emerald-400 ml-2" />
            )}
          </div>
        )}

        {abierto &&
          nodo.hijos.length > 0 &&
          nodo.hijos.map((h) => renderNodo(h, profundidad + 1))}
      </div>
    );
  }

  return (
    <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
      {/* Columna Izquierda: Selección de Periodo Censal */}
      <div className="lg:col-span-4 bg-[#111726] border border-slate-800 rounded-lg p-5 flex flex-col justify-between space-y-4">
        <div className="space-y-3">
          <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200 border-b border-slate-800 pb-2">
            1. Periodo Censal SAIC
          </h3>
          <p className="text-[11px] text-slate-400">
            Selecciona el periodo censal. Cada periodo gestiona su propio catálogo de claves SCIAN en SQLite.
          </p>

          <div className="space-y-2">
            {PERIODOS_SAIC.map((anio) => {
              const activo = periodoActivo === anio;
              return (
                <button
                  key={anio}
                  onClick={() => setPeriodoActivo(anio)}
                  className={`w-full flex items-center justify-between p-3 rounded-lg border text-xs transition ${
                    activo
                      ? "bg-emerald-600/20 border-emerald-500 text-white font-bold"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                  }`}
                >
                  <span className="font-mono">Censo Económico {anio}</span>
                  <span className="text-[10px] font-mono text-emerald-400">
                    {activo ? "Activo" : "Seleccionar →"}
                  </span>
                </button>
              );
            })}
          </div>
        </div>

        <button
          onClick={handleDescargarDatosEconomicos}
          disabled={scianSel.length === 0 || destinos.length === 0}
          className="w-full py-3 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white font-semibold rounded-lg text-xs shadow transition flex items-center justify-center gap-2"
        >
          <DownloadIcon className="w-4 h-4" />
          <span>
            Descargar Datos SAIC {periodoActivo} ({scianSel.length} claves)
          </span>
        </button>
      </div>

      {/* Columna Derecha: Sugerencia de Descarga de Claves SCIAN a SQLite o Árbol Cargado */}
      <div className="lg:col-span-8 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-3">
        {errorApi && (
          <div className="p-3 rounded bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
            {errorApi}
          </div>
        )}

        {catalogoPeriodo.length === 0 ? (
          /* ESTADO 1: EL PERIODO NO TIENE CLAVES EN SQLITE -> SUGERIR DESCARGARLAS DE LA API */
          <div className="py-14 px-6 text-center space-y-4">
            <span className="px-3 py-1 rounded-full text-[11px] font-mono font-bold bg-amber-500/15 text-amber-300 border border-amber-500/30">
              Catálogo SCIAN {periodoActivo} no encontrado en SQLite
            </span>
            <h3 className="text-base font-bold text-white">
              Descargar Claves de Actividades Económicas (Periodo {periodoActivo})
            </h3>
            <p className="text-xs text-slate-400 max-w-md mx-auto leading-relaxed">
              Antes de listar o sugerir actividades económicas para el periodo{" "}
              <strong className="text-white">{periodoActivo}</strong>, es necesario consultar la API del INEGI y guardar el catálogo completo de claves SCIAN en la tabla{" "}
              <code className="text-emerald-400">cat_scian</code> de tu base de datos local.
            </p>
            <button
              onClick={handleDescargarClavesDePeriodo}
              disabled={sincronizandoClaves}
              className="inline-flex items-center gap-2 px-5 py-2.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white font-semibold rounded-lg text-xs shadow transition"
            >
              <DownloadIcon className="w-4 h-4" />
              <span>
                {sincronizandoClaves
                  ? `Consultando API INEGI y guardando SCIAN ${periodoActivo}...`
                  : `Descargar Claves SCIAN ${periodoActivo} a la Base de Datos`}
              </span>
            </button>
          </div>
        ) : (
          /* ESTADO 2: CLAVES YA GUARDADAS EN SQLITE PARA ESTE PERIODO -> MOSTRAR ÁRBOL */
          <>
            <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 pb-2.5">
              <div>
                <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                  2. Actividades Económicas del Periodo {periodoActivo} ({catalogoPeriodo.length} claves en BD)
                </h3>
                <p className="text-[11px] text-slate-400">
                  Leídas desde la tabla <code className="text-emerald-400">cat_scian</code>. Seleccionar un nodo padre marca o desmarca automáticamente a todos sus hijos.
                </p>
              </div>

              <button
                onClick={handleDescargarClavesDePeriodo}
                disabled={sincronizandoClaves}
                className="text-[11px] font-mono text-emerald-400 hover:underline"
              >
                ↻ Actualizar catálogo {periodoActivo}
              </button>
            </div>

            <div className="flex items-center justify-between gap-3">
              <input
                type="text"
                value={busqueda}
                onChange={(e) => setBusqueda(e.target.value)}
                placeholder={`Filtrar clave o descripción en SCIAN ${periodoActivo}...`}
                className="flex-1 bg-[#0B0F17] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100"
              />
              <div className="flex gap-1">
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

            <div className="max-h-80 overflow-y-auto pr-1">
              {arbolScian.map((nodo) => renderNodo(nodo, 0))}
            </div>
          </>
        )}
      </div>
    </div>
  );
}