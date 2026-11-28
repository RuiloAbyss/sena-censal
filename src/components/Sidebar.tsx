import { ResumenBD, VistaMenu } from "../types";

interface Props {
  vistaActiva: VistaMenu;
  onChangeVista: (vista: VistaMenu) => void;
  resumenBd: ResumenBD;
}

export default function Sidebar({
  vistaActiva,
  onChangeVista,
  resumenBd,
}: Props) {
  const menu: { id: VistaMenu; titulo: string; sub: string }[] = [
    {
      id: "DESCARGAR",
      titulo: "1. Descargar Datos",
      sub: "INEGI • CPV & SAIC",
    },
    {
      id: "CONSULTA",
      titulo: "2. Construir Consulta",
      sub: "Tablas Locales CPV & SAIC",
    },
    {
      id: "ANALISIS",
      titulo: "3. Análisis Regional",
      sub: "CAGR • Clústeres Ks/Ki/Kc",
    },
    {
      id: "BANCO",
      titulo: "4. Banco de Análisis",
      sub: "Estudios & Series (.scn)",
    },
    {
      id: "GRAFICOS",
      titulo: "5. Generador de Gráficos",
      sub: "Imágenes HD & Multi-Periodo",
    },
    {
      id: "CONFIGURACION",
      titulo: "6. Configuración",
      sub: "Mantenimiento y Limpieza BD",
    },
  ];

  return (
    <aside className="w-64 bg-[#0B0F17] border-r border-slate-800 flex flex-col justify-between p-4 shrink-0">
      <div className="space-y-6">
        <div className="px-2 pt-1">
          <h1 className="text-base font-extrabold tracking-tight text-white">
            SENA<span className="text-emerald-400">-Censal</span>
          </h1>
          <p className="text-[11px] text-slate-400 mt-0.5">
            Análisis Regional & Datos INEGI
          </p>
        </div>

        <nav className="space-y-1.5">
          {menu.map((item) => {
            const activo = vistaActiva === item.id;
            return (
              <button
                key={item.id}
                onClick={() => onChangeVista(item.id)}
                className={`w-full text-left px-3.5 py-2.5 rounded-lg border transition ${
                  activo
                    ? "bg-emerald-600/15 border-emerald-500/50 text-white"
                    : "border-transparent text-slate-400 hover:bg-slate-900 hover:text-slate-200"
                }`}
              >
                <div className="text-xs font-bold">{item.titulo}</div>
                <div className="text-[10px] text-slate-500 mt-0.5">
                  {item.sub}
                </div>
              </button>
            );
          })}
        </nav>
      </div>

      <div className="bg-[#111726] border border-slate-800 rounded-lg p-3 space-y-1.5 text-[11px] font-mono">
        <div className="text-slate-400 font-bold uppercase text-[10px]">
          Estado SQLite Local
        </div>
        <div className="flex justify-between text-slate-300">
          <span>Entidades / Mun:</span>
          <span className="text-emerald-400">
            {resumenBd.entidades_guardadas} / {resumenBd.municipios_guardados}
          </span>
        </div>
        <div className="flex justify-between text-slate-300">
          <span>Catálogo SCIAN:</span>
          <span className="text-cyan-400">
            {resumenBd.claves_scian_guardadas}
          </span>
        </div>
        <div className="flex justify-between text-slate-300">
          <span>Art. 38 Reservados:</span>
          <span className="text-amber-400">
            {resumenBd.confidenciales_saic}
          </span>
        </div>
      </div>
    </aside>
  );
}