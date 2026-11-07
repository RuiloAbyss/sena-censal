import { DestinoGeo, MetadatosCPV } from "../types";
export default function CpvModule({ metadatos, periodosSeleccionados, setPeriodosSeleccionados, rangosSeleccionados, setRangosSeleccionados, destinos, onEncolarDescarga }: any) {
  if (!metadatos) return <div className="text-white p-4">Cargando CPV...</div>;
  return (
    <div className="grid grid-cols-2 gap-4 text-white text-xs">
      <div className="bg-[#111726] p-4 rounded border border-slate-800">
        <h3 className="font-bold mb-2">Periodos CPV (Sin Conteos)</h3>
        {metadatos.periodos_censales.map((anio: number) => (
          <label key={anio} className="block"><input type="checkbox" checked={periodosSeleccionados.includes(anio)} onChange={() => {
            if (periodosSeleccionados.includes(anio)) setPeriodosSeleccionados(periodosSeleccionados.filter((a: number) => a !== anio));
            else setPeriodosSeleccionados([...periodosSeleccionados, anio]);
          }}/> {anio}</label>
        ))}
      </div>
      <div className="bg-[#111726] p-4 rounded border border-slate-800">
        <h3 className="font-bold mb-2">Rangos de Edad</h3>
        {metadatos.rangos_edad.map((r: any) => (
          <label key={r.codigo} className="block"><input type="checkbox" checked={rangosSeleccionados.includes(r.codigo)} onChange={() => {
            if (rangosSeleccionados.includes(r.codigo)) setRangosSeleccionados(rangosSeleccionados.filter((x: string) => x !== r.codigo));
            else setRangosSeleccionados([...rangosSeleccionados, r.codigo]);
          }}/> {r.etiqueta}</label>
        ))}
        <button onClick={() => onEncolarDescarga(metadatos.rangos_edad.filter((r: any) => rangosSeleccionados.includes(r.codigo)))} className="mt-4 bg-blue-600 p-2 rounded w-full">Encolar CPV</button>
      </div>
    </div>
  );
}