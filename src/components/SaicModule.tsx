import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DestinoGeo, SerieDescubiertaSAIC } from "../types";

interface Props {
  tokenInegi: string;
  destinos: DestinoGeo[];
}

export default function SaicModule({ tokenInegi, destinos }: Props) {
  const [indicadorId, setIndicadorId] = useState("628194");
  const [codigoScian, setCodigoScian] = useState("31-33");
  const [banco, setBanco] = useState("BIE-BISE");
  const [consultando, setConsultando] = useState(false);
  const [errorApi, setErrorApi] = useState("");

  const [seriesSaic, setSeriesSaic] = useState<SerieDescubiertaSAIC[]>([]);
  const [periodosMarcados, setPeriodosMarcados] = useState<number[]>([]);

  async function handleConsultarSerieEconomica() {
    setErrorApi("");
    setConsultando(true);
    try {
      const res = await invoke<SerieDescubiertaSAIC>(
        "consultar_metadatos_indicador_saic",
        {
          indicadorId,
          codigoScian,
          banco,
          token: tokenInegi,
        }
      );

      setSeriesSaic((prev) => [
        ...prev.filter((x) => x.meta.indicador_id !== res.meta.indicador_id),
        res,
      ]);

      setPeriodosMarcados((prev) =>
        Array.from(new Set([...prev, ...res.periodos_disponibles])).sort()
      );
    } catch (err) {
      setErrorApi(String(err));
    } finally {
      setConsultando(false);
    }
  }

  async function handleEncolarDescargaSAIC() {
    if (seriesSaic.length === 0 || periodosMarcados.length === 0 || destinos.length === 0) return;
    setErrorApi("");
    try {
      await invoke("encolar_descarga_saic", {
        solicitud: {
          destinos,
          series: seriesSaic.map((s) => s.meta),
          periodos_filtro: periodosMarcados,
          token: tokenInegi,
        },
      });
    } catch (err) {
      setErrorApi(String(err));
    }
  }

  const todosLosPeriodos = Array.from(
    new Set(seriesSaic.flatMap((s) => s.periodos_disponibles))
  ).sort();

  return (
    <div className="space-y-5">
      <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-3">
        <h3 className="text-xs font-bold uppercase tracking-wider text-emerald-400">
          1. Consultar Indicador Económico / Actividad SCIAN en INEGI (BIE-BISE / BISE)
        </h3>
        <p className="text-xs text-slate-400">
          Consulta en tiempo real el catálogo de indicadores económicos del INEGI vinculándolo a su clave SCIAN.
        </p>

        <div className="flex flex-wrap items-center gap-3 pt-1">
          <input
            type="text"
            value={indicadorId}
            onChange={(e) => setIndicadorId(e.target.value)}
            placeholder="ID Indicador INEGI"
            className="w-48 bg-[#0B0F17] border border-slate-700 rounded px-3 py-2 text-xs font-mono text-white"
          />

          <input
            type="text"
            value={codigoScian}
            onChange={(e) => setCodigoScian(e.target.value)}
            placeholder="Clave SCIAN (ej. 31-33, 3118)"
            className="w-48 bg-[#0B0F17] border border-slate-700 rounded px-3 py-2 text-xs font-mono text-white"
          />

          <select
            value={banco}
            onChange={(e) => setBanco(e.target.value)}
            className="bg-[#0B0F17] border border-slate-700 rounded px-3 py-2 text-xs text-white"
          >
            <option value="BIE-BISE">Banco BIE-BISE (Económico)</option>
            <option value="BISE">Banco BISE</option>
          </select>

          <button
            onClick={handleConsultarSerieEconomica}
            disabled={consultando}
            className="px-4 py-2 bg-emerald-600 hover:bg-emerald-500 disabled:opacity-50 text-white font-semibold rounded text-xs transition"
          >
            {consultando ? "Consultando INEGI..." : "Verificar Serie en INEGI"}
          </button>
        </div>

        {errorApi && (
          <div className="p-3 rounded bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
            {errorApi}
          </div>
        )}
      </div>

      {seriesSaic.length > 0 && (
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-5">
          <div className="lg:col-span-5 bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-3">
            <h4 className="text-xs font-bold uppercase tracking-wider text-slate-200 border-b border-slate-800 pb-2">
              2. Periodos Disponibles en INEGI
            </h4>
            <div className="grid grid-cols-3 gap-2 max-h-60 overflow-y-auto">
              {todosLosPeriodos.map((anio) => {
                const checked = periodosMarcados.includes(anio);
                return (
                  <label
                    key={anio}
                    className={`flex items-center gap-2 p-2 rounded border text-xs cursor-pointer ${
                      checked
                        ? "bg-emerald-600/20 border-emerald-500 text-white"
                        : "bg-[#0B0F17] border-slate-800 text-slate-400"
                    }`}
                  >
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() =>
                        setPeriodosMarcados((prev) =>
                          checked ? prev.filter((a) => a !== anio) : [...prev, anio]
                        )
                      }
                    />
                    <span className="font-mono font-bold">{anio}</span>
                  </label>
                );
              })}
            </div>
          </div>

          <div className="lg:col-span-7 bg-[#111726] border border-slate-800 rounded-lg p-5 flex flex-col justify-between space-y-4">
            <div className="space-y-2.5">
              <h4 className="text-xs font-bold uppercase tracking-wider text-slate-200 border-b border-slate-800 pb-2">
                3. Series Económicas SCIAN Verificadas ({seriesSaic.length})
              </h4>
              {seriesSaic.map((s) => (
                <div
                  key={s.meta.indicador_id}
                  className="bg-[#0B0F17] border border-slate-800 rounded p-3 flex items-center justify-between text-xs"
                >
                  <div>
                    <span className="font-mono font-bold text-emerald-400 mr-2">
                      [SCIAN {s.meta.codigo_scian} • Ind. {s.meta.indicador_id}]
                    </span>
                    <span className="text-slate-100">{s.meta.descripcion_scian}</span>
                  </div>
                  <button
                    onClick={() =>
                      setSeriesSaic((prev) =>
                        prev.filter((x) => x.meta.indicador_id !== s.meta.indicador_id)
                      )
                    }
                    className="text-rose-400 hover:underline ml-2"
                  >
                    Quitar
                  </button>
                </div>
              ))}
            </div>

            <button
              onClick={handleEncolarDescargaSAIC}
              className="w-full py-2.5 bg-emerald-600 hover:bg-emerald-500 text-white font-semibold rounded text-xs transition"
            >
              Descargar Series Reales y Guardar en SQLite
            </button>
          </div>
        </div>
      )}
    </div>
  );
}