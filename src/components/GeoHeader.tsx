import { DestinoGeo, EntidadGeo, CatalogoGeoItem } from "../types";
export type AlcanceGeo = "NACIONAL_UNICO" | "TODOS_ESTADOS" | "ESTATAL" | "MUNICIPAL";

export default function GeoHeader({ alcance, setAlcance, entidades, cveEntActual, setCveEntActual, municipios, todosLosMunicipios, setTodosLosMunicipios, municipiosSeleccionados, setMunicipiosSeleccionados, tokenInegi, setTokenInegi, destinosResueltos }: any) {
  return (
    <header className="bg-[#0B0F17] border-b border-slate-800 p-4 space-y-3">
      <div className="flex flex-wrap gap-4 items-center">
        <select value={alcance} onChange={(e) => setAlcance(e.target.value)} className="bg-slate-900 border border-slate-700 text-white rounded p-1 text-xs">
          <option value="NACIONAL_UNICO">Nacional (00)</option><option value="TODOS_ESTADOS">Todos los Estados</option>
          <option value="ESTATAL">Estatal</option><option value="MUNICIPAL">Municipal</option>
        </select>
        {(alcance === "ESTATAL" || alcance === "MUNICIPAL") && (
          <select value={cveEntActual} onChange={(e) => setCveEntActual(e.target.value)} className="bg-slate-900 border border-slate-700 text-white rounded p-1 text-xs">
            {entidades.map((e: EntidadGeo) => (<option key={e.cve_ent} value={e.cve_ent}>{e.nombre}</option>))}
          </select>
        )}
        {alcance === "MUNICIPAL" && (
          <label className="text-xs text-white flex items-center gap-2"><input type="checkbox" checked={todosLosMunicipios} onChange={(e) => setTodosLosMunicipios(e.target.checked)}/> Todos los municipios</label>
        )}
        <input type="text" value={tokenInegi} onChange={(e) => setTokenInegi(e.target.value)} placeholder="Token INEGI" className="bg-slate-900 border border-slate-700 text-white rounded p-1 text-xs" />
        <span className="text-xs text-blue-400">{destinosResueltos.length} destinos</span>
      </div>
      {alcance === "MUNICIPAL" && !todosLosMunicipios && (
        <div className="flex flex-wrap gap-2">
          {municipios.map((m: CatalogoGeoItem) => (
            <label key={m.cve_mun} className="text-[10px] text-white bg-slate-800 p-1 rounded flex items-center gap-1">
              <input type="checkbox" checked={municipiosSeleccionados.includes(m.cve_mun)} onChange={() => {
                if (municipiosSeleccionados.includes(m.cve_mun)) setMunicipiosSeleccionados(municipiosSeleccionados.filter((x: string) => x !== m.cve_mun));
                else setMunicipiosSeleccionados([...municipiosSeleccionados, m.cve_mun]);
              }} /> {m.nombre}
            </label>
          ))}
        </div>
      )}
    </header>
  );
}