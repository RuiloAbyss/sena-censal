import { TareaCola } from "../types";

interface Props {
  abierto: boolean;
  setAbierto: (b: boolean) => void;
  tareas: TareaCola[];
  onLimpiarCompletadas: () => void;
}

export default function QueueHud({
  abierto,
  setAbierto,
  tareas,
  onLimpiarCompletadas,
}: Props) {
  const activas = tareas.filter((t) => t.fase !== "COMPLETADO" && t.fase !== "ERROR").length;

  return (
    <div className="absolute bottom-0 left-0 right-0 bg-[#0B0F17]/95 backdrop-blur border-t border-slate-800 z-30 select-none">
      <div
        onClick={() => setAbierto(!abierto)}
        className="px-6 py-2.5 flex items-center justify-between cursor-pointer hover:bg-slate-900"
      >
        <div className="flex items-center gap-3">
          <span
            className={`w-2 h-2 rounded-full ${
              activas > 0 ? "bg-amber-400 animate-ping" : "bg-emerald-400"
            }`}
          />
          <span className="text-xs font-bold uppercase tracking-wider font-mono text-slate-200">
            HUD — Cola de Peticiones HTTP INEGI & Escritura SQLite
          </span>
          <span className="text-xs font-mono text-slate-400">
            ({tareas.length} tareas • {activas} activas)
          </span>
        </div>

        <div className="flex items-center gap-3">
          {tareas.length > 0 && (
            <button
              onClick={(e) => {
                e.stopPropagation();
                onLimpiarCompletadas();
              }}
              className="text-xs font-mono text-slate-400 hover:text-white px-2 py-0.5 rounded bg-slate-900 border border-slate-800"
            >
              Limpiar concluidas
            </button>
          )}
          <span className="text-xs font-mono text-blue-400">
            {abierto ? "▼ Ocultar" : "▲ Mostrar"}
          </span>
        </div>
      </div>

      {abierto && (
        <div className="px-6 py-3 max-h-52 overflow-y-auto border-t border-slate-800 space-y-2">
          {tareas.length === 0 ? (
            <p className="text-xs font-mono text-slate-500 text-center py-3">
              Sin procesos en cola.
            </p>
          ) : (
            tareas.map((t) => (
              <div
                key={t.id}
                className="bg-[#111726] border border-slate-800 rounded p-3 grid grid-cols-1 md:grid-cols-12 gap-3 items-center text-xs"
              >
                <div className="md:col-span-5 min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-mono font-bold text-[10px] px-1.5 py-0.5 rounded bg-blue-500/20 text-blue-300">
                      {t.fuente} #{t.id}
                    </span>
                    <span className="font-semibold text-white truncate">{t.titulo}</span>
                  </div>
                  <p className="text-[11px] font-mono text-slate-400 truncate mt-0.5">
                    {t.mensaje}
                  </p>
                </div>

                <div className="md:col-span-3 space-y-1">
                  <div className="flex justify-between text-[10px] font-mono text-slate-400">
                    <span>Descarga HTTP INEGI</span>
                    <span>{t.progreso_descarga}%</span>
                  </div>
                  <div className="w-full h-1.5 bg-slate-900 rounded-full overflow-hidden">
                    <div
                      className="h-full bg-blue-500 transition-all"
                      style={{ width: `${t.progreso_descarga}%` }}
                    />
                  </div>
                </div>

                <div className="md:col-span-3 space-y-1">
                  <div className="flex justify-between text-[10px] font-mono text-slate-400">
                    <span>Inserción SQLite</span>
                    <span>
                      {t.registros_procesados}/{t.total_registros} ({t.progreso_insercion}%)
                    </span>
                  </div>
                  <div className="w-full h-1.5 bg-slate-900 rounded-full overflow-hidden">
                    <div
                      className="h-full bg-emerald-500 transition-all"
                      style={{ width: `${t.progreso_insercion}%` }}
                    />
                  </div>
                </div>

                <div className="md:col-span-1 flex justify-end">
                  <span
                    className={`text-[10px] font-mono font-bold px-2 py-0.5 rounded ${
                      t.fase === "COMPLETADO"
                        ? "bg-emerald-500/20 text-emerald-300"
                        : t.fase === "ERROR"
                        ? "bg-rose-500/20 text-rose-300"
                        : "bg-amber-500/20 text-amber-300"
                    }`}
                  >
                    {t.fase}
                  </span>
                </div>
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
}