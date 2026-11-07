import { TareaCola } from "../types";
export default function QueueHud({ abierto, setAbierto, tareas, onLimpiarCompletadas }: any) {
  if (!abierto) return <div onClick={() => setAbierto(true)} className="fixed bottom-0 left-0 w-full bg-slate-900 text-white p-2 text-center text-xs cursor-pointer">▲ Mostrar Colas</div>;
  return (
    <div className="fixed bottom-0 left-0 w-full bg-slate-900 border-t border-slate-700 text-white text-xs z-50">
      <div className="flex justify-between p-2 bg-slate-950">
        <span className="font-bold">Colas de Descarga e Inserción ({tareas.length})</span>
        <div><button onClick={onLimpiarCompletadas} className="mr-4 text-blue-400">Limpiar</button><button onClick={() => setAbierto(false)}>▼ Ocultar</button></div>
      </div>
      <div className="max-h-40 overflow-y-auto p-2 space-y-2">
        {tareas.map((t: TareaCola) => (
          <div key={t.id} className="bg-slate-800 p-2 rounded flex justify-between">
            <span className="w-1/3 truncate">{t.titulo} - {t.fase}</span>
            <span className="w-1/3">Descarga API: {t.progreso_descarga}%</span>
            <span className="w-1/3">SQLite: {t.progreso_insercion}% ({t.registros_procesados}/{t.total_registros})</span>
          </div>
        ))}
      </div>
    </div>
  );
}