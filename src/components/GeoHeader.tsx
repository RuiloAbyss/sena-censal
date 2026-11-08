import { useMemo, useState } from "react";
import { DestinoGeo, EntidadGeo, MunicipioGeo } from "../types";
import { CheckCircleIcon } from "./Icons";

export type AlcanceGeo = "NACIONAL_UNICO" | "TODOS_ESTADOS" | "ESTATAL" | "MUNICIPAL";

interface Props {
  alcance: AlcanceGeo;
  setAlcance: (a: AlcanceGeo) => void;
  entidades: EntidadGeo[];
  cveEntActual: string;
  setCveEntActual: (c: string) => void;
  municipios: MunicipioGeo[];
  todosLosMunicipios: boolean;
  setTodosLosMunicipios: (b: boolean) => void;
  municipiosSeleccionados: string[];
  setMunicipiosSeleccionados: (m: string[]) => void;
  destinosResueltos: DestinoGeo[];
  setLlavesActivas: Set<string>;
}

export default function GeoHeader({
  alcance,
  setAlcance,
  entidades,
  cveEntActual,
  setCveEntActual,
  municipios,
  todosLosMunicipios,
  setTodosLosMunicipios,
  municipiosSeleccionados,
  setMunicipiosSeleccionados,
  destinosResueltos,
  setLlavesActivas,
}: Props) {
  const [filtroMunicipio, setFiltroMunicipio] = useState("");

  // Determina qué cvegeo específicos tienen al menos un registro en la fuente activa
  const cvegeosConDatos = useMemo(() => {
    const s = new Set<string>();
    setLlavesActivas.forEach((llave) => {
      const cvegeo = llave.split("|")[0];
      if (cvegeo) s.add(cvegeo);
    });
    return s;
  }, [setLlavesActivas]);

  const municipiosFiltrados = useMemo(() => {
    const q = filtroMunicipio.trim().toLowerCase();
    if (!q) return municipios;
    return municipios.filter(
      (m) =>
        m.nomgeo.toLowerCase().includes(q) ||
        m.cve_mun.toLowerCase().includes(q) ||
        m.cvegeo.toLowerCase().includes(q)
    );
  }, [municipios, filtroMunicipio]);

  function toggleMunicipio(cvegeo: string) {
    if (municipiosSeleccionados.includes(cvegeo)) {
      setMunicipiosSeleccionados(municipiosSeleccionados.filter((x) => x !== cvegeo));
    } else {
      setMunicipiosSeleccionados([...municipiosSeleccionados, cvegeo]);
    }
  }

  return (
    <header className="bg-[#0B0F17] border-b border-slate-800 px-6 py-3.5 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex flex-wrap items-center gap-2.5">
          <span className="text-[10px] font-mono font-bold uppercase px-2.5 py-1 rounded bg-blue-500/10 text-blue-400 border border-blue-500/20">
            Filtro Permanente Geoestadístico
          </span>

          <select
            value={alcance}
            onChange={(e) => setAlcance(e.target.value as AlcanceGeo)}
            className="bg-[#111726] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-blue-500"
          >
            <option value="NACIONAL_UNICO">Todo el País (Clave Nacional 00)</option>
            <option value="TODOS_ESTADOS">
              Nacional Desagregado (Todos los {entidades.length} Estados)
            </option>
            <option value="ESTATAL">Por Estado (Entidad Federativa)</option>
            <option value="MUNICIPAL">Por Municipio (Entidad / Municipio)</option>
          </select>

          {(alcance === "ESTATAL" || alcance === "MUNICIPAL") && (
            <select
              value={cveEntActual}
              onChange={(e) => setCveEntActual(e.target.value)}
              className="bg-[#111726] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100 focus:outline-none focus:border-blue-500"
            >
              {entidades.map((e) => (
                <option key={e.cve_ent} value={e.cve_ent}>
                  {e.cve_ent} - {e.nomgeo}
                </option>
              ))}
            </select>
          )}

          {alcance === "MUNICIPAL" && (
            <label className="flex items-center gap-2 bg-[#111726] border border-slate-700 px-3 py-1.5 rounded text-xs cursor-pointer hover:border-blue-500/50">
              <input
                type="checkbox"
                checked={todosLosMunicipios}
                onChange={(e) => setTodosLosMunicipios(e.target.checked)}
              />
              <span className="text-slate-200 font-semibold">
                Todos los municipios ({municipios.length})
              </span>
            </label>
          )}
        </div>

        <div className="flex items-center gap-3 text-xs">
          <span className="inline-flex items-center gap-1.5 text-emerald-400 font-mono text-[11px] bg-emerald-500/10 px-2.5 py-1 rounded border border-emerald-500/20">
            <CheckCircleIcon className="w-3.5 h-3.5 text-emerald-400" />
            <span>Cobertura verificada para selección actual</span>
          </span>
          <span className="font-mono text-slate-400">
            <strong className="text-white">{destinosResueltos.length}</strong> unidad(es) activa(s)
          </span>
        </div>
      </div>

      {alcance === "MUNICIPAL" && !todosLosMunicipios && (
        <div className="bg-[#111726] border border-slate-800 rounded-lg p-3 space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <input
              type="text"
              value={filtroMunicipio}
              onChange={(e) => setFiltroMunicipio(e.target.value)}
              placeholder="Filtrar municipio por clave (ej. 017) o nombre (ej. Tepic)..."
              className="w-72 bg-[#0B0F17] border border-slate-700 rounded px-2.5 py-1 text-xs text-slate-100 focus:outline-none focus:border-blue-500"
            />
            <div className="flex gap-3">
              <button
                onClick={() =>
                  setMunicipiosSeleccionados(municipiosFiltrados.map((m) => m.cvegeo))
                }
                className="text-blue-400 hover:underline"
              >
                Marcar filtrados ({municipiosFiltrados.length})
              </button>
              <button
                onClick={() => setMunicipiosSeleccionados([])}
                className="text-slate-400 hover:underline"
              >
                Desmarcar todos
              </button>
            </div>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-5 gap-1.5 max-h-32 overflow-y-auto pr-1">
            {municipiosFiltrados.map((m) => {
              const checked = municipiosSeleccionados.includes(m.cvegeo);
              const tieneDatos = cvegeosConDatos.has(m.cvegeo);
              return (
                <label
                  key={m.cvegeo}
                  className={`flex items-center justify-between px-2.5 py-1.5 rounded border text-[11px] cursor-pointer truncate transition ${
                    checked
                      ? "bg-blue-600/20 border-blue-500 text-white"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400 hover:border-slate-700"
                  }`}
                >
                  <div className="flex items-center gap-1.5 truncate">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => toggleMunicipio(m.cvegeo)}
                    />
                    <span className="font-mono text-[10px] text-slate-500">{m.cve_mun}</span>
                    <span className="truncate" title={m.nomgeo}>
                      {m.nomgeo}
                    </span>
                  </div>
                  {tieneDatos && (
                    <CheckCircleIcon
                      className="w-3.5 h-3.5 text-emerald-400 ml-1"
                      title={`El municipio ${m.nomgeo} cuenta con registros descargados`}
                    />
                  )}
                </label>
              );
            })}
          </div>
        </div>
      )}
    </header>
  );
}