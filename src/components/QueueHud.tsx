import { EstadoHUD } from "../types";

interface Props {
  estadoHud: EstadoHUD;
  onClose: () => void;
  onLimpiarCompletadas: () => void;
}

export default function QueueHUD({
  estadoHud,
  onClose,
  onLimpiarCompletadas,
}: Props) {
  return (
    <div className="fixed bottom-4 right-4 w-[430px] max-w-[95vw] bg-[#111726] border border-slate-700 rounded-xl shadow-2xl z-50 overflow-hidden">
      <div className="px-4 py-3 bg-[#0B0F17] border-b border-slate-800 flex items-center justify-between">
        <div className="flex items-center gap-2">
          <span className="w-2 h-2 rounded-full bg-emerald-400 animate-pulse" />
          <h4 className="text-xs font-bold uppercase tracking-wider text-white">
            Monitor de Colas y Transacciones ({estadoHud.tareas.length})
          </h4>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={onLimpiarCompletadas}
            className="text-[11px] text-slate-400 hover:text-white px-2 py-0.5 rounded bg-slate-800"
          >
            Limpiar historial
          </button>
          <button
            onClick={onClose}
            className="text-xs text-slate-400 hover:text-white px-1.5"
          >
            ✕
          </button>
        </div>
      </div>

      <div className="max-h-80 overflow-y-auto p-3 space-y-2.5">
        {estadoHud.tareas.length === 0 ? (
          <div className="text-center py-6 text-xs text-slate-500 font-mono">
            No hay tareas activas en la cola.
          </div>
        ) : (
          estadoHud.tareas.map((t) => {
            const esError = t.fase === "ERROR";
            const esOk = t.fase === "COMPLETADO";
            return (
              <div
                key={t.id}
                className={`p-3 rounded-lg border text-xs space-y-1.5 ${
                  esError
                    ? "bg-rose-950/30 border-rose-500/40"
                    : esOk
                    ? "bg-emerald-950/20 border-emerald-500/30"
                    : "bg-[#0B0F17] border-slate-800"
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="font-bold text-white truncate">
                    [{t.fuente} #{t.id}] {t.titulo}
                  </span>
                  <span
                    className={`text-[10px] font-mono px-1.5 py-0.5 rounded ${
                      esError
                        ? "bg-rose-500/20 text-rose-300"
                        : esOk
                        ? "bg-emerald-500/20 text-emerald-300"
                        : "bg-cyan-500/20 text-cyan-300"
                    }`}
                  >
                    {t.fase}
                  </span>
                </div>

                <div className="text-[11px] text-slate-300 font-mono break-words">
                  {t.mensaje}
                </div>

                {!esError && !esOk && (
                  <div className="w-full bg-slate-800 h-1.5 rounded-full overflow-hidden">
                    <div
                      className="bg-emerald-500 h-full transition-all"
                      style={{
                        width: `${Math.max(
                          t.progreso_descarga,
                          t.progreso_insercion
                        )}%`,
                      }}
                    />
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}