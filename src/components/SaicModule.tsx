import { useState } from "react";
import { ActividadSeleccionada, DestinoGeo, MetadatosSAIC, NodoScian } from "../types";

interface Props {
  metadatos: MetadatosSAIC | null;
  periodosSeleccionados: number[];
  setPeriodosSeleccionados: (p: number[]) => void;
  actividadesSeleccionadas: Record<string, ActividadSeleccionada>;
  setActividadesSeleccionadas: React.Dispatch<
    React.SetStateAction<Record<string, ActividadSeleccionada>>
  >;
  destinos: DestinoGeo[];
  onEncolarDescarga: () => void;
}

const ETIQUETA_NIVEL: Record<number, { nombre: string; color: string }> = {
  2: { nombre: "Sector", color: "bg-emerald-500/20 text-emerald-300 border-emerald-500/30" },
  3: { nombre: "Subsector", color: "bg-teal-500/20 text-teal-300 border-teal-500/30" },
  4: { nombre: "Rama", color: "bg-cyan-500/20 text-cyan-300 border-cyan-500/30" },
  5: { nombre: "Subrama", color: "bg-sky-500/20 text-sky-300 border-sky-500/30" },
  6: { nombre: "Clase", color: "bg-indigo-500/20 text-indigo-300 border-indigo-500/30" },
};

export default function SaicModule({
  metadatos,
  periodosSeleccionados,
  setPeriodosSeleccionados,
  actividadesSeleccionadas,
  setActividadesSeleccionadas,
  destinos,
  onEncolarDescarga,
}: Props) {
  const [nodosExpandidos, setNodosExpandidos] = useState<Record<string, boolean>>({
    "31-33": true,
    "311": true,
    "3118": true,
  });
  const [filtroTexto, setFiltroTexto] = useState("");

  if (!metadatos) {
    return (
      <div className="bg-[#111726] border border-slate-800 rounded-lg p-8 text-center text-xs text-slate-400 font-mono">
        Cargando jerarquía SCIAN y periodos de Censos Económicos (SAIC)...
      </div>
    );
  }

  function toggleExpandir(codigo: string) {
    setNodosExpandidos((prev) => ({ ...prev, [codigo]: !prev[codigo] }));
  }

  // Recolecta un nodo y recursivamente todos sus descendientes anidados
  function recolectarSubarbol(nodo: NodoScian): ActividadSeleccionada[] {
    let lista: ActividadSeleccionada[] = [
      { codigo: nodo.codigo, descripcion: nodo.descripcion, nivel: nodo.nivel },
    ];
    for (const h of nodo.hijos) {
      lista = lista.concat(recolectarSubarbol(h));
    }
    return lista;
  }

  function toggleSeleccionNodo(nodo: NodoScian, incluirHijos: boolean) {
    const yaSeleccionado = Boolean(actividadesSeleccionadas[nodo.codigo]);
    const items = incluirHijos
      ? recolectarSubarbol(nodo)
      : [{ codigo: nodo.codigo, descripcion: nodo.descripcion, nivel: nodo.nivel }];

    setActividadesSeleccionadas((prev) => {
      const copia = { ...prev };
      for (const item of items) {
        if (yaSeleccionado) {
          delete copia[item.codigo];
        } else {
          copia[item.codigo] = item;
        }
      }
      return copia;
    });
  }

  function seleccionarPorNivel(nivelObjetivo: number) {
    const encontrados: ActividadSeleccionada[] = [];
    function recorrer(nodos: NodoScian[]) {
      for (const n of nodos) {
        if (n.nivel === nivelObjetivo) {
          encontrados.push({ codigo: n.codigo, descripcion: n.descripcion, nivel: n.nivel });
        }
        if (n.hijos.length > 0) recorrer(n.hijos);
      }
    }
    recorrer(metadatos!.arbol_scian);
    setActividadesSeleccionadas((prev) => {
      const copia = { ...prev };
      for (const item of encontrados) {
        copia[item.codigo] = item;
      }
      return copia;
    });
  }

  function renderizarNodoScian(nodo: NodoScian, profundidad = 0) {
    const coincideBusqueda =
      filtroTexto.trim() === "" ||
      nodo.codigo.toLowerCase().includes(filtroTexto.toLowerCase()) ||
      nodo.descripcion.toLowerCase().includes(filtroTexto.toLowerCase());

    const expandido = Boolean(nodosExpandidos[nodo.codigo]) || filtroTexto.trim() !== "";
    const seleccionado = Boolean(actividadesSeleccionadas[nodo.codigo]);
    const badge = ETIQUETA_NIVEL[nodo.nivel] || {
      nombre: `Nivel ${nodo.nivel}`,
      color: "bg-slate-800 text-slate-300",
    };

    return (
      <div key={nodo.codigo} className="select-none">
        {coincideBusqueda && (
          <div
            style={{ marginLeft: `${profundidad * 20}px` }}
            className={`flex items-center justify-between px-3 py-2 my-1 rounded-lg border text-xs transition ${
              seleccionado
                ? "bg-emerald-950/30 border-emerald-500/50 text-white"
                : "bg-[#0B0F17] border-slate-800/90 text-slate-300 hover:border-slate-700"
            }`}
          >
            <div className="flex items-center gap-2.5 min-w-0">
              {/* Botón de Despliegue Jerárquico */}
              {nodo.hijos.length > 0 ? (
                <button
                  onClick={() => toggleExpandir(nodo.codigo)}
                  className="w-5 h-5 flex items-center justify-center rounded bg-slate-900 border border-slate-700 text-slate-300 hover:text-white font-mono text-[10px]"
                  title="Expandir / Contraer subniveles SCIAN"
                >
                  {expandido ? "▼" : "▶"}
                </button>
              ) : (
                <span className="w-5 h-5 flex items-center justify-center text-slate-600 font-mono text-[10px]">
                  •
                </span>
              )}

              {/* Casilla de selección individual */}
              <input
                type="checkbox"
                checked={seleccionado}
                onChange={() => toggleSeleccionNodo(nodo, false)}
                className="rounded text-emerald-600 cursor-pointer"
              />

              {/* Clave SCIAN */}
              <span className="font-mono font-bold text-xs px-2 py-0.5 rounded bg-slate-900 text-emerald-400 border border-slate-800 shrink-0">
                {nodo.codigo}
              </span>

              {/* Etiqueta de Nivel (Sector, Subsector, Rama, Subrama, Clase) */}
              <span
                className={`text-[10px] font-mono px-1.5 py-0.5 rounded border shrink-0 ${badge.color}`}
              >
                {badge.nombre}
              </span>

              {/* Descripción Oficial SCIAN */}
              <span className="truncate font-medium" title={nodo.descripcion}>
                {nodo.descripcion}
              </span>
            </div>

            {/* Acción rápida para marcar toda la rama anidada */}
            {nodo.hijos.length > 0 && (
              <button
                onClick={() => toggleSeleccionNodo(nodo, true)}
                className="text-[10px] font-mono text-slate-400 hover:text-emerald-300 px-2 py-0.5 rounded bg-slate-900 border border-slate-800 shrink-0 ml-2"
              >
                + Subramas ({nodo.hijos.length})
              </button>
            )}
          </div>
        )}

        {/* Hijos anidados */}
        {expandido &&
          nodo.hijos.length > 0 &&
          nodo.hijos.map((hijo) => renderizarNodoScian(hijo, profundidad + 1))}
      </div>
    );
  }

  const totalActividades = Object.keys(actividadesSeleccionadas).length;
  const totalRegistrosLote =
    destinos.length * periodosSeleccionados.length * totalActividades;

  return (
    <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
      {/* Columna Izquierda: Periodos Censos Económicos SAIC */}
      <div className="lg:col-span-4 bg-[#111726] border border-slate-800 rounded-lg p-5 flex flex-col justify-between space-y-4">
        <div className="space-y-3">
          <div className="flex items-center justify-between border-b border-slate-800 pb-2.5">
            <div>
              <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
                1. Periodos Censales (SAIC)
              </h3>
              <p className="text-[11px] text-slate-400 mt-0.5">
                Censos Económicos Nacionales INEGI.
              </p>
            </div>
            <button
              onClick={() => setPeriodosSeleccionados(metadatos.periodos_censales)}
              className="text-[11px] text-emerald-400 hover:underline"
            >
              Todos
            </button>
          </div>

          <div className="grid grid-cols-2 gap-2 pt-1">
            {metadatos.periodos_censales.map((anio) => {
              const checked = periodosSeleccionados.includes(anio);
              return (
                <label
                  key={anio}
                  className={`flex items-center justify-between p-2.5 rounded-lg border cursor-pointer transition ${
                    checked
                      ? "bg-emerald-600/15 border-emerald-500 text-white"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                  }`}
                >
                  <div className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() =>
                        setPeriodosSeleccionados(
                          checked
                            ? periodosSeleccionados.filter((a) => a !== anio)
                            : [...periodosSeleccionados, anio]
                        )
                      }
                    />
                    <span className="font-mono font-bold text-xs">CE {anio}</span>
                  </div>
                  <span className="text-[9px] font-mono text-slate-500">SAIC</span>
                </label>
              );
            })}
          </div>
        </div>

        {/* Resumen del lote SAIC y botón de ejecución */}
        <div className="space-y-3 pt-3 border-t border-slate-800">
          <div className="bg-[#0B0F17] p-3 rounded border border-slate-800 text-[11px] space-y-1 text-slate-400">
            <div className="flex justify-between">
              <span>Unidades Geográficas:</span>
              <span className="font-mono text-slate-200">{destinos.length}</span>
            </div>
            <div className="flex justify-between">
              <span>Periodos SAIC:</span>
              <span className="font-mono text-slate-200">{periodosSeleccionados.length}</span>
            </div>
            <div className="flex justify-between">
              <span>Claves SCIAN Anidadas:</span>
              <span className="font-mono text-emerald-400 font-bold">{totalActividades}</span>
            </div>
            <div className="flex justify-between border-t border-slate-800 pt-1 text-slate-200 font-semibold">
              <span>Total Filas a Encolar:</span>
              <span className="font-mono text-emerald-400">{totalRegistrosLote}</span>
            </div>
          </div>

          <button
            onClick={onEncolarDescarga}
            disabled={totalRegistrosLote === 0}
            className="w-full py-2.5 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white font-semibold rounded-lg text-xs transition shadow-sm"
          >
            Encolar Lote SAIC en SQLite
          </button>
        </div>
      </div>

      {/* Columna Derecha: Árbol SCIAN Anidado (Sector -> Subsector -> Rama -> Subrama -> Clase) */}
      <div className="lg:col-span-8 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 pb-3">
          <div>
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
              2. Explorador Jerárquico Anidado SCIAN (SAIC - INEGI)
            </h3>
            <p className="text-[11px] text-slate-400 mt-0.5">
              Despliega los nodos para anidar desde Gran Sector (2 dígitos) hasta Clase de Actividad (6 dígitos).
            </p>
          </div>

          {/* Botones de selección rápida por nivel jerárquico */}
          <div className="flex flex-wrap items-center gap-1.5">
            {[
              { niv: 2, txt: "+ Sectores (2d)" },
              { niv: 3, txt: "+ Subsectores (3d)" },
              { niv: 4, txt: "+ Ramas (4d)" },
              { niv: 5, txt: "+ Subramas (5d)" },
              { niv: 6, txt: "+ Clases (6d)" },
            ].map((b) => (
              <button
                key={b.niv}
                onClick={() => seleccionarPorNivel(b.niv)}
                className="text-[10px] font-mono px-2 py-1 rounded bg-[#0B0F17] hover:bg-slate-800 text-slate-300 border border-slate-700"
              >
                {b.txt}
              </button>
            ))}
            <button
              onClick={() => setActividadesSeleccionadas({})}
              className="text-[10px] font-mono px-2 py-1 rounded bg-rose-950/40 hover:bg-rose-900/50 text-rose-300 border border-rose-800/50"
            >
              Limpiar
            </button>
          </div>
        </div>

        {/* Buscador rápido sobre el árbol */}
        <input
          type="text"
          value={filtroTexto}
          onChange={(e) => setFiltroTexto(e.target.value)}
          placeholder="Filtrar clave SCIAN (ej. 3118, 311830) o descripción de actividad económica..."
          className="w-full bg-[#0B0F17] border border-slate-700 rounded px-3 py-2 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
        />

        {/* Árbol SCIAN Renderizado */}
        <div className="max-h-80 overflow-y-auto pr-1 pt-1">
          {metadatos.arbol_scian.map((nodo) => renderizarNodoScian(nodo, 0))}
        </div>
      </div>
    </div>
  );
}