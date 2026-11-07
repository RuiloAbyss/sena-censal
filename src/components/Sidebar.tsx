import { ResumenBD } from "../types";
export type VistaMenu = "DESCARGAR" | "CONSULTA" | "RESULTADOS" | "CONFIGURACION";
export default function Sidebar({ vistaActiva, setVistaActiva, resumenBd }: { vistaActiva: VistaMenu, setVistaActiva: (v: VistaMenu) => void, resumenBd: ResumenBD }) {
  return (
    <aside className="w-68 bg-[#0B0F17] border-r border-slate-800 flex flex-col justify-between select-none">
      <div>
        <div className="p-4 border-b border-slate-800"><h1 className="font-bold text-white">SENA-Censal</h1><p className="text-[10px] text-slate-400">Motor INEGI</p></div>
        <div className="p-3 space-y-1">
          {["DESCARGAR", "CONSULTA", "RESULTADOS", "CONFIGURACION"].map((id) => (
            <button key={id} onClick={() => setVistaActiva(id as VistaMenu)} className={`w-full text-left px-3 py-2 rounded text-xs ${vistaActiva === id ? "bg-blue-600/20 text-blue-400" : "text-slate-400 hover:bg-slate-900"}`}>{id}</button>
          ))}
        </div>
      </div>
      <div className="p-4 m-3 bg-[#111726] border border-slate-800 rounded-lg text-xs space-y-2 text-slate-400">
        <p className="font-bold text-white">BD SQLite</p>
        <p>CPV: {resumenBd.total_cpv}</p>
        <p>SAIC: {resumenBd.total_saic}</p>
        <p>Municipios: {resumenBd.municipios_indexados}</p>
      </div>
    </aside>
  );
}