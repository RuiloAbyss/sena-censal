import { ResumenBD } from "../types";

export type VistaMenu = "DESCARGAR" | "CONSULTA" | "RESULTADOS" | "CONFIGURACION";

interface Props {
  vistaActiva: VistaMenu;
  setVistaActiva: (v: VistaMenu) => void;
  resumenBd: ResumenBD;
  onResincronizarGeo: () => void;
}

export default function Sidebar({
  vistaActiva,
  setVistaActiva,
  resumenBd,
  onResincronizarGeo,
}: Props) {
  const menu: { id: VistaMenu; titulo: string; sub: string; activo: boolean }[] = [
  { id: "DESCARGAR", titulo: "1. Descargar Datos", sub: "API INEGI • CPV & SAIC", activo: true },
  { id: "CONSULTA", titulo: "2. Construir Consulta", sub: "CAGR, LQ, Shift-Share", activo: true },
  { id: "RESULTADOS", titulo: "3. Resultados", sub: "Tabulados y Gráficas", activo: false },
  { id: "CONFIGURACION", titulo: "4. Configuración", sub: "Token BISE y Base Local", activo: true },
];

  return (
    <aside className="w-68 bg-[#0B0F17] border-r border-slate-800 flex flex-col justify-between shrink-0 select-none">
      <div>
        <div className="p-5 border-b border-slate-800">
          <div className="flex items-center justify-between">
            <span className="font-bold text-sm tracking-wider uppercase text-white">
              SENA-Censal
            </span>
            <span className="text-[10px] font-mono px-2 py-0.5 rounded bg-blue-500/15 text-blue-400 border border-blue-500/30">
              API Real
            </span>
          </div>
          <p className="text-[11px] text-slate-400 mt-1">
            Conexión Directa GAIA & BISE INEGI
          </p>
        </div>

        <nav className="p-3 space-y-1">
          {menu.map((m) => (
            <button
              key={m.id}
              onClick={() => setVistaActiva(m.id)}
              className={`w-full text-left px-3.5 py-2.5 rounded-lg border transition flex items-center justify-between ${
                vistaActiva === m.id
                  ? "bg-blue-600/15 border-blue-500/40 text-white"
                  : "border-transparent text-slate-400 hover:bg-slate-900 hover:text-slate-200"
              }`}
            >
              <div>
                <p className="text-xs font-semibold">{m.titulo}</p>
                <p className="text-[10px] text-slate-500">{m.sub}</p>
              </div>
              <span className="text-[9px] font-mono px-1.5 py-0.5 rounded bg-slate-900 border border-slate-800 text-slate-400">
                {m.activo ? "Activo" : "Pendiente"}
              </span>
            </button>
          ))}
        </nav>
      </div>

      {/* Estado Real de las Tablas SQLite */}
      <div className="p-3.5 m-3 rounded-lg bg-[#111726] border border-slate-800 space-y-2.5 text-xs">
        <div className="flex items-center justify-between border-b border-slate-800 pb-2">
          <span className="text-[10px] font-bold uppercase tracking-wider text-slate-300">
            Tablas SQLite Locales
          </span>
          <button
            onClick={onResincronizarGeo}
            className="text-[10px] text-blue-400 hover:underline font-mono"
            title="Volver a descargar estados y municipios desde GAIA-INEGI"
          >
            ↻ Sync Geo
          </button>
        </div>

        <div className="space-y-1 text-[11px]">
          <div className="flex justify-between">
            <span className="text-slate-400">cat_entidades:</span>
            <span className="font-mono font-bold text-slate-200">
              {resumenBd.entidades_guardadas}
            </span>
          </div>
          <div className="flex justify-between">
            <span className="text-slate-400">cat_municipios:</span>
            <span className="font-mono font-bold text-slate-200">
              {resumenBd.municipios_guardados.toLocaleString()}
            </span>
          </div>
          <div className="flex justify-between">
            <span className="text-slate-400">cpv_demografia:</span>
            <span className="font-mono font-bold text-blue-400">
              {resumenBd.registros_cpv.toLocaleString()}
            </span>
          </div>
          <div className="flex justify-between">
            <span className="text-slate-400">saic_economia:</span>
            <span className="font-mono font-bold text-emerald-400">
              {resumenBd.registros_saic.toLocaleString()}
            </span>
          </div>
        </div>
      </div>
    </aside>
  );
}