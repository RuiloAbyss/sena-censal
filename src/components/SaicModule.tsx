import { useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DestinoGeo, IndicadorScianMeta, NodoScian } from "../types";
import { CheckCircleIcon, ChevronRightIcon, DownloadIcon } from "./Icons";

interface Props {
  destinos: DestinoGeo[];
  setLlavesSaic: Set<string>; // Formato "cvegeo|codigo_scian|periodo"
  onAbrirHud: () => void;
}

const ARBOL_SCIAN_JERARQUICO: NodoScian[] = [
  {
    codigo: "11",
    descripcion: "Agricultura, cría y explotación de animales, aprovechamiento forestal, pesca y caza",
    nivel: 2,
    indicador_id: "628194",
    banco: "BIE-BISE",
    hijos: [
      {
        codigo: "111",
        descripcion: "Agricultura",
        nivel: 3,
        indicador_id: "628194",
        banco: "BIE-BISE",
        hijos: [
          {
            codigo: "1111",
            descripcion: "Cultivo de semillas oleaginosas, leguminosas y cereales",
            nivel: 4,
            indicador_id: "628194",
            banco: "BIE-BISE",
            hijos: [
              {
                codigo: "11115",
                descripcion: "Cultivo de maíz y trigo",
                nivel: 5,
                indicador_id: "628194",
                banco: "BIE-BISE",
                hijos: [
                  {
                    codigo: "111151",
                    descripcion: "Cultivo de maíz grano",
                    nivel: 6,
                    indicador_id: "628194",
                    banco: "BIE-BISE",
                    hijos: [],
                  },
                ],
              },
            ],
          },
        ],
      },
      {
        codigo: "114",
        descripcion: "Pesca, caza y captura",
        nivel: 3,
        indicador_id: "628194",
        banco: "BIE-BISE",
        hijos: [
          {
            codigo: "1141",
            descripcion: "Pesca y acuicultura",
            nivel: 4,
            indicador_id: "628194",
            banco: "BIE-BISE",
            hijos: [
              {
                codigo: "11411",
                descripcion: "Pesca de camarón y especies marinas",
                nivel: 5,
                indicador_id: "628194",
                banco: "BIE-BISE",
                hijos: [],
              },
            ],
          },
        ],
      },
    ],
  },
  {
    codigo: "31-33",
    descripcion: "Industrias manufactureras",
    nivel: 2,
    indicador_id: "735879",
    banco: "BIE-BISE",
    hijos: [
      {
        codigo: "311",
        descripcion: "Industria alimentaria",
        nivel: 3,
        indicador_id: "735879",
        banco: "BIE-BISE",
        hijos: [
          {
            codigo: "3118",
            descripcion: "Elaboración de productos de panadería y tortillas",
            nivel: 4,
            indicador_id: "735879",
            banco: "BIE-BISE",
            hijos: [
              {
                codigo: "31181",
                descripcion: "Elaboración de pan y otros productos de panadería",
                nivel: 5,
                indicador_id: "735879",
                banco: "BIE-BISE",
                hijos: [
                  {
                    codigo: "311811",
                    descripcion: "Panificación industrial",
                    nivel: 6,
                    indicador_id: "735879",
                    banco: "BIE-BISE",
                    hijos: [],
                  },
                  {
                    codigo: "311812",
                    descripcion: "Panificación tradicional",
                    nivel: 6,
                    indicador_id: "735879",
                    banco: "BIE-BISE",
                    hijos: [],
                  },
                ],
              },
              {
                codigo: "31183",
                descripcion: "Elaboración de tortillas de maíz y molienda de nixtamal",
                nivel: 5,
                indicador_id: "735879",
                banco: "BIE-BISE",
                hijos: [
                  {
                    codigo: "311830",
                    descripcion: "Elaboración de tortillas de maíz y molienda de nixtamal",
                    nivel: 6,
                    indicador_id: "735879",
                    banco: "BIE-BISE",
                    hijos: [],
                  },
                ],
              },
            ],
          },
        ],
      },
      {
        codigo: "334",
        descripcion: "Fabricación de equipo de computación, comunicación y medición",
        nivel: 3,
        indicador_id: "735879",
        banco: "BIE-BISE",
        hijos: [
          {
            codigo: "3341",
            descripcion: "Fabricación de computadoras y equipo periférico",
            nivel: 4,
            indicador_id: "735879",
            banco: "BIE-BISE",
            hijos: [
              {
                codigo: "33411",
                descripcion: "Fabricación de computadoras y equipo periférico",
                nivel: 5,
                indicador_id: "735879",
                banco: "BIE-BISE",
                hijos: [
                  {
                    codigo: "334110",
                    descripcion: "Fabricación de computadoras y equipo periférico",
                    nivel: 6,
                    indicador_id: "735879",
                    banco: "BIE-BISE",
                    hijos: [],
                  },
                ],
              },
            ],
          },
        ],
      },
    ],
  },
  {
    codigo: "46",
    descripcion: "Comercio al por menor",
    nivel: 2,
    indicador_id: "736183",
    banco: "BIE-BISE",
    hijos: [
      {
        codigo: "461",
        descripcion: "Comercio al por menor de abarrotes, alimentos, bebidas, hielo y tabaco",
        nivel: 3,
        indicador_id: "736183",
        banco: "BIE-BISE",
        hijos: [
          {
            codigo: "4611",
            descripcion: "Comercio al por menor de abarrotes y alimentos",
            nivel: 4,
            indicador_id: "736183",
            banco: "BIE-BISE",
            hijos: [
              {
                codigo: "46111",
                descripcion: "Comercio al por menor en tiendas de abarrotes, ultramarinos y misceláneas",
                nivel: 5,
                indicador_id: "736183",
                banco: "BIE-BISE",
                hijos: [
                  {
                    codigo: "461110",
                    descripcion: "Comercio al por menor en tiendas de abarrotes, ultramarinos y misceláneas",
                    nivel: 6,
                    indicador_id: "736183",
                    banco: "BIE-BISE",
                    hijos: [],
                  },
                ],
              },
            ],
          },
        ],
      },
    ],
  },
  {
    codigo: "54",
    descripcion: "Servicios profesionales, científicos y técnicos",
    nivel: 2,
    indicador_id: "737121",
    banco: "BIE-BISE",
    hijos: [
      {
        codigo: "541",
        descripcion: "Servicios profesionales, científicos y técnicos",
        nivel: 3,
        indicador_id: "737121",
        banco: "BIE-BISE",
        hijos: [
          {
            codigo: "5415",
            descripcion: "Servicios de diseño de sistemas de cómputo y servicios relacionados",
            nivel: 4,
            indicador_id: "737121",
            banco: "BIE-BISE",
            hijos: [
              {
                codigo: "54151",
                descripcion: "Servicios de diseño de sistemas de cómputo y servicios relacionados",
                nivel: 5,
                indicador_id: "737121",
                banco: "BIE-BISE",
                hijos: [
                  {
                    codigo: "541510",
                    descripcion: "Servicios de diseño de sistemas de cómputo y servicios relacionados",
                    nivel: 6,
                    indicador_id: "737121",
                    banco: "BIE-BISE",
                    hijos: [],
                  },
                ],
              },
            ],
          },
        ],
      },
    ],
  },
];

const ETIQUETA_NIVEL: Record<number, { txt: string; badge: string }> = {
  2: { txt: "Sector (2d)", badge: "bg-emerald-500/15 text-emerald-300 border-emerald-500/30" },
  3: { txt: "Subsector (3d)", badge: "bg-teal-500/15 text-teal-300 border-teal-500/30" },
  4: { txt: "Rama (4d)", badge: "bg-cyan-500/15 text-cyan-300 border-cyan-500/30" },
  5: { txt: "Subrama (5d)", badge: "bg-sky-500/15 text-sky-300 border-sky-500/30" },
  6: { txt: "Clase (6d)", badge: "bg-indigo-500/15 text-indigo-300 border-indigo-500/30" },
};

const PERIODOS_SAIC_OFICIALES = [2004, 2009, 2014, 2019, 2024];

function aplanarArbol(nodos: NodoScian[]): IndicadorScianMeta[] {
  let res: IndicadorScianMeta[] = [];
  for (const n of nodos) {
    res.push({
      indicador_id: n.indicador_id,
      codigo_scian: n.codigo,
      descripcion_scian: n.descripcion,
      nivel: n.nivel,
      banco: n.banco,
    });
    if (n.hijos.length > 0) {
      res = res.concat(aplanarArbol(n.hijos));
    }
  }
  return res;
}

export default function SaicModule({ destinos, setLlavesSaic, onAbrirHud }: Props) {
  const todosLosNodosPlanos = useMemo(() => aplanarArbol(ARBOL_SCIAN_JERARQUICO), []);

  const [scianSel, setScianSel] = useState<string[]>(["31-33", "311", "3118", "311811"]);
  const [periodosSel, setPeriodosSel] = useState<number[]>([2014, 2019, 2024]);
  const [expandidos, setExpandidos] = useState<Record<string, boolean>>({
    "31-33": true,
    "311": true,
    "3118": true,
    "31181": true,
  });
  const [busqueda, setBusqueda] = useState("");
  const [nivelFiltro, setNivelFiltro] = useState<number>(0); // 0 = Todos los niveles

  /**
   * Evalúa si una clave SCIAN específica ya está descargada en SQLite
   * para TODOS los destinos seleccionados y TODOS los periodos marcados.
   */
  function estaScianDescargadoEnSeleccion(codigoScian: string): boolean {
    if (destinos.length === 0 || periodosSel.length === 0) return false;
    for (const d of destinos) {
      for (const anio of periodosSel) {
        if (!setLlavesSaic.has(`${d.cvegeo}|${codigoScian}|${anio}`)) {
          return false;
        }
      }
    }
    return true;
  }

  function estaPeriodoSaicDescargado(anio: number): boolean {
    if (destinos.length === 0 || scianSel.length === 0) return false;
    for (const d of destinos) {
      for (const cod of scianSel) {
        if (!setLlavesSaic.has(`${d.cvegeo}|${cod}|${anio}`)) {
          return false;
        }
      }
    }
    return true;
  }

  function toggleExpandir(codigo: string) {
    setExpandidos((prev) => ({ ...prev, [codigo]: !prev[codigo] }));
  }

  function toggleSeleccionConSubarbol(nodo: NodoScian, incluirHijos: boolean) {
    const codigosObjetivo = incluirHijos
      ? aplanarArbol([nodo]).map((x) => x.codigo_scian)
      : [nodo.codigo];
    const yaEstaba = scianSel.includes(nodo.codigo);

    setScianSel((prev) => {
      if (yaEstaba) {
        return prev.filter((c) => !codigosObjetivo.includes(c));
      } else {
        return Array.from(new Set([...prev, ...codigosObjetivo]));
      }
    });
  }

  async function handleDescargarSeleccion() {
    if (scianSel.length === 0 || periodosSel.length === 0 || destinos.length === 0) return;
    onAbrirHud();
    const series = todosLosNodosPlanos.filter((n) => scianSel.includes(n.codigo_scian));
    await invoke("encolar_descarga_saic", {
      solicitud: {
        destinos,
        series,
        periodos_filtro: periodosSel,
      },
    });
  }

  async function handleDescargarNodoIndividual(nodo: NodoScian) {
    if (periodosSel.length === 0 || destinos.length === 0) return;
    onAbrirHud();
    await invoke("encolar_descarga_saic", {
      solicitud: {
        destinos,
        series: [
          {
            indicador_id: nodo.indicador_id,
            codigo_scian: nodo.codigo,
            descripcion_scian: nodo.descripcion,
            nivel: nodo.nivel,
            banco: nodo.banco,
          },
        ],
        periodos_filtro: periodosSel,
      },
    });
  }

  function renderNodo(nodo: NodoScian, profundidad = 0) {
    const q = busqueda.trim().toLowerCase();
    const coincideTexto =
      !q ||
      nodo.codigo.toLowerCase().includes(q) ||
      nodo.descripcion.toLowerCase().includes(q);
    const coincideNivel = nivelFiltro === 0 || nodo.nivel === nivelFiltro;
    const mostrarFila = coincideTexto && coincideNivel;

    const abierto = Boolean(expandidos[nodo.codigo]) || q !== "" || nivelFiltro !== 0;
    const checked = scianSel.includes(nodo.codigo);
    const descargadoExacto = estaScianDescargadoEnSeleccion(nodo.codigo);
    const infoNivel = ETIQUETA_NIVEL[nodo.nivel] || {
      txt: `Nivel ${nodo.nivel}`,
      badge: "bg-slate-800 text-slate-300",
    };

    return (
      <div key={nodo.codigo} className="select-none">
        {mostrarFila && (
          <div
            style={{ marginLeft: `${nivelFiltro === 0 ? profundidad * 18 : 0}px` }}
            className={`flex items-center justify-between px-3 py-2 my-1 rounded-lg border text-xs transition ${
              checked
                ? "bg-emerald-950/30 border-emerald-500/50 text-white"
                : "bg-[#0B0F17] border-slate-800 text-slate-300 hover:border-slate-700"
            }`}
          >
            <div className="flex items-center gap-2 min-w-0 flex-1">
              {nodo.hijos.length > 0 && nivelFiltro === 0 ? (
                <button
                  onClick={() => toggleExpandir(nodo.codigo)}
                  className="p-1 rounded hover:bg-slate-800 text-slate-400 hover:text-white"
                  title="Desglosar subactividades SCIAN"
                >
                  <ChevronRightIcon expanded={abierto} />
                </button>
              ) : (
                <span className="w-5 inline-block" />
              )}

              <input
                type="checkbox"
                checked={checked}
                onChange={() => toggleSeleccionConSubarbol(nodo, false)}
                className="cursor-pointer"
              />

              <span className="font-mono font-bold text-[11px] px-2 py-0.5 rounded bg-slate-900 text-emerald-400 border border-slate-800 shrink-0">
                {nodo.codigo}
              </span>

              <span
                className={`text-[10px] font-mono px-1.5 py-0.5 rounded border shrink-0 ${infoNivel.badge}`}
              >
                {infoNivel.txt}
              </span>

              <span className="truncate font-medium" title={nodo.descripcion}>
                {nodo.descripcion}
              </span>
            </div>

            <div className="flex items-center gap-2 shrink-0 ml-2">
              {nodo.hijos.length > 0 && (
                <button
                  onClick={() => toggleSeleccionConSubarbol(nodo, true)}
                  className="text-[10px] font-mono px-2 py-0.5 rounded bg-slate-900 hover:bg-slate-800 text-slate-400 hover:text-emerald-300 border border-slate-800"
                  title="Marcar o desmarcar esta actividad y todas sus subramas"
                >
                  + Subárbol
                </button>
              )}

              {descargadoExacto && (
                <CheckCircleIcon
                  className="w-4 h-4 text-emerald-400"
                  title={`SCIAN ${nodo.codigo} descargado para la locación activa`}
                />
              )}

              <button
                onClick={() => handleDescargarNodoIndividual(nodo)}
                className="inline-flex items-center gap-1 px-2.5 py-1 rounded bg-slate-800 hover:bg-emerald-600 text-slate-200 hover:text-white font-mono text-[11px] border border-slate-700 transition"
              >
                <DownloadIcon className="w-3 h-3" />
                <span>Descargar</span>
              </button>
            </div>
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
      {/* Columna Izquierda: Periodos SAIC */}
      <div className="lg:col-span-4 bg-[#111726] border border-slate-800 rounded-lg p-5 flex flex-col justify-between space-y-4">
        <div className="space-y-3">
          <div className="flex items-center justify-between border-b border-slate-800 pb-2.5">
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
              1. Periodos Censales (SAIC)
            </h3>
            <button
              onClick={() => setPeriodosSel(PERIODOS_SAIC_OFICIALES)}
              className="text-xs text-emerald-400 hover:underline"
            >
              Todos
            </button>
          </div>

          <div className="grid grid-cols-2 gap-2.5">
            {PERIODOS_SAIC_OFICIALES.map((anio) => {
              const checked = periodosSel.includes(anio);
              const descargadoExacto = estaPeriodoSaicDescargado(anio);
              return (
                <label
                  key={anio}
                  className={`flex items-center justify-between p-3 rounded-lg border cursor-pointer ${
                    checked
                      ? "bg-emerald-600/20 border-emerald-500 text-white"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400"
                  }`}
                >
                  <div className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() =>
                        setPeriodosSel((prev) =>
                          checked ? prev.filter((a) => a !== anio) : [...prev, anio]
                        )
                      }
                    />
                    <span className="font-mono font-bold text-sm">{anio}</span>
                  </div>
                  {descargadoExacto && (
                    <CheckCircleIcon className="w-4 h-4 text-emerald-400" />
                  )}
                </label>
              );
            })}
          </div>
        </div>

        <button
          onClick={handleDescargarSeleccion}
          disabled={scianSel.length === 0 || periodosSel.length === 0 || destinos.length === 0}
          className="w-full py-3 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white font-semibold rounded-lg text-xs shadow-lg transition flex items-center justify-center gap-2"
        >
          <DownloadIcon className="w-4 h-4" />
          <span>
            Descargar Selección SAIC ({destinos.length} loc. × {scianSel.length} SCIAN)
          </span>
        </button>
      </div>

      {/* Columna Derecha: Árbol SCIAN Desglosable */}
      <div className="lg:col-span-8 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 pb-2.5">
          <div>
            <h3 className="text-xs font-bold uppercase tracking-wider text-slate-200">
              2. Desglose Jerárquico de Actividades Económicas (SCIAN 2 a 6 dígitos)
            </h3>
            <p className="text-[11px] text-slate-400">
              Despliega cada sector para desglosar Subsectores, Ramas, Subramas y Clases de actividad.
            </p>
          </div>

          <div className="flex flex-wrap gap-1">
            {[
              { n: 0, label: "Árbol Completo" },
              { n: 2, label: "Sectores (2d)" },
              { n: 3, label: "Subsectores (3d)" },
              { n: 4, label: "Ramas (4d)" },
              { n: 5, label: "Subramas (5d)" },
              { n: 6, label: "Clases (6d)" },
            ].map((b) => (
              <button
                key={b.n}
                onClick={() => setNivelFiltro(b.n)}
                className={`px-2 py-1 rounded text-[10px] font-mono border transition ${
                  nivelFiltro === b.n
                    ? "bg-emerald-600 text-white border-emerald-500"
                    : "bg-[#0B0F17] text-slate-400 border-slate-800 hover:text-slate-200"
                }`}
              >
                {b.label}
              </button>
            ))}
          </div>
        </div>

        <input
          type="text"
          value={busqueda}
          onChange={(e) => setBusqueda(e.target.value)}
          placeholder="Buscar por clave SCIAN (ej. 311, 311811) o nombre de actividad..."
          className="w-full bg-[#0B0F17] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-emerald-500"
        />

        <div className="max-h-72 overflow-y-auto pr-1">
          {ARBOL_SCIAN_JERARQUICO.map((nodo) => renderNodo(nodo, 0))}
        </div>
      </div>
    </div>
  );
}