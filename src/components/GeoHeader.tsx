import { DestinoGeo, EntidadGeo, MunicipioGeo } from "../types";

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
  tokenInegi: string;
  setTokenInegi: (t: string) => void;
  destinosResueltos: DestinoGeo[];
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
  tokenInegi,
  setTokenInegi,
  destinosResueltos,
}: Props) {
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
          <span className="text-[10px] font-mono font-bold uppercase px-2 py-1 rounded bg-blue-500/10 text-blue-400 border border-blue-500/20">
            Filtro Permanente Geoestadístico
          </span>

          <select
            value={alcance}
            onChange={(e) => setAlcance(e.target.value as AlcanceGeo)}
            className="bg-[#111726] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100"
          >
            <option value="NACIONAL_UNICO">Todo el País (Clave Nacional 00)</option>
            <option value="TODOS_ESTADOS">Nacional (Todos los {entidades.length} Estados)</option>
            <option value="ESTATAL">Por Estado (Entidad Federativa)</option>
            <option value="MUNICIPAL">Por Municipio (Entidad / Municipio)</option>
          </select>

          {(alcance === "ESTATAL" || alcance === "MUNICIPAL") && (
            <select
              value={cveEntActual}
              onChange={(e) => setCveEntActual(e.target.value)}
              className="bg-[#111726] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100"
            >
              {entidades.map((e) => (
                <option key={e.cve_ent} value={e.cve_ent}>
                  {e.cve_ent} - {e.nomgeo} (Pob: {e.pob_total.toLocaleString()})
                </option>
              ))}
            </select>
          )}

          {alcance === "MUNICIPAL" && (
            <label className="flex items-center gap-2 bg-[#111726] border border-slate-700 px-3 py-1.5 rounded text-xs cursor-pointer">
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

          <span className="text-xs font-mono text-slate-400">
            → <strong className="text-white">{destinosResueltos.length}</strong> áreas seleccionadas
          </span>
        </div>

        {/* Token Real obligatorio para BISE / BIE-BISE */}
        <div className="flex items-center gap-2">
          <span className="text-xs text-slate-400">Token INEGI:</span>
          <input
            type="text"
            value={tokenInegi}
            onChange={(e) => setTokenInegi(e.target.value)}
            placeholder="Ingresa tu Token UUID del INEGI..."
            className="w-64 bg-[#111726] border border-slate-700 rounded px-2.5 py-1 text-xs font-mono text-slate-100 focus:border-blue-500 focus:outline-none"
          />
        </div>
      </div>

      {/* Lista de municipios reales de la tabla cat_municipios cuando no se marca "Todos los municipios" */}
      {alcance === "MUNICIPAL" && !todosLosMunicipios && (
        <div className="bg-[#111726] border border-slate-800 rounded-lg p-3 space-y-2">
          <div className="flex justify-between text-xs text-slate-400">
            <span>
              Municipios registrados en SQLite para la entidad{" "}
              <strong className="text-white">{cveEntActual}</strong>:
            </span>
            <div className="flex gap-3">
              <button
                onClick={() => setMunicipiosSeleccionados(municipios.map((m) => m.cvegeo))}
                className="text-blue-400 hover:underline"
              >
                Seleccionar todos ({municipios.length})
              </button>
              <button
                onClick={() => setMunicipiosSeleccionados([])}
                className="text-slate-400 hover:underline"
              >
                Ninguno
              </button>
            </div>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-5 gap-1.5 max-h-32 overflow-y-auto pr-1">
            {municipios.map((m) => {
              const checked = municipiosSeleccionados.includes(m.cvegeo);
              return (
                <label
                  key={m.cvegeo}
                  className={`flex items-center gap-2 px-2 py-1 rounded border text-[11px] cursor-pointer truncate ${
                    checked
                      ? "bg-blue-600/20 border-blue-500 text-white"
                      : "bg-[#0B0F17] border-slate-800 text-slate-400"
                  }`}
                >
                  <input
                    type="checkbox"
                    checked={checked}
                    onChange={() => toggleMunicipio(m.cvegeo)}
                  />
                  <span className="font-mono text-[10px] text-slate-500">{m.cve_mun}</span>
                  <span className="truncate" title={m.nomgeo}>
                    {m.nomgeo}
                  </span>
                </label>
              );
            })}
          </div>
        </div>
      )}
    </header>
  );
}