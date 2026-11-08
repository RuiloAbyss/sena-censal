import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  DestinoGeo,
  EntidadGeo,
  ResultadoConsultaAnalitica,
} from "../types";

interface Props {
  destinosActivos: DestinoGeo[];
  entidades: EntidadGeo[];
}

export default function QueryBuilderModule({ destinosActivos, entidades }: Props) {
  const destinoPrincipal = destinosActivos[0] || {
    cvegeo: "18017",
    cve_ent: "18",
    cve_mun: "017",
    nomgeo: "Tepic",
  };

  const [modelo, setModelo] = useState<
    "LQ_ESPECIALIZACION" | "SHIFT_SHARE_INTERCENSAL" | "CLUSTERS_FREGOSO"
  >("CLUSTERS_FREGOSO");
  const [cvegeoReferencia, setCvegeoReferencia] = useState<string>("00");
  const [anioInicial, setAnioInicial] = useState<number>(2014);
  const [anioFinal, setAnioFinal] = useState<number>(2024);
  const [nivelScianFiltro, setNivelScianFiltro] = useState<number>(0);

  const [ejecutando, setEjecutando] = useState(false);
  const [error, setError] = useState("");
  const [resultado, setResultado] = useState<ResultadoConsultaAnalitica | null>(null);

  async function handleEjecutarConsulta() {
    setEjecutando(true);
    setError("");
    try {
      const res = await invoke<ResultadoConsultaAnalitica>(
        "ejecutar_consulta_analitica",
        {
          parametros: {
            modelo,
            cvegeo_estudio: destinoPrincipal.cvegeo,
            nomgeo_estudio: destinoPrincipal.nomgeo,
            cvegeo_referencia: cvegeoReferencia,
            anio_inicial: anioInicial,
            anio_final: anioFinal,
            nivel_scian_filtro: nivelScianFiltro,
          },
        }
      );
      setResultado(res);
    } catch (e) {
      setError(String(e));
    } finally {
      setEjecutando(false);
    }
  }

  return (
    <div className="max-w-6xl mx-auto space-y-5">
      {/* Cabecera del Constructor de Consultas */}
      <div className="border-b border-slate-800 pb-3">
        <h2 className="text-base font-bold text-white">
          2. Construir Consulta Analítica (Modelos Económicos e Intercensales)
        </h2>
        <p className="text-xs text-slate-400">
          Cruza en memoria los datos locales de SQLite (CPV + SAIC) aplicando extrapolación geométrica (CAGR), Cociente de Localización (LQ) y Shift-Share.
        </p>
      </div>

      {/* Formulario de Parámetros del Modelo */}
      <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 grid grid-cols-1 md:grid-cols-5 gap-4 items-end">
        <div>
          <label className="block text-[10px] font-mono uppercase text-slate-400 mb-1">
            Territorio de Estudio (Activo)
          </label>
          <div className="bg-[#0B0F17] border border-slate-700 rounded px-3 py-2 text-xs font-semibold text-blue-400 truncate">
            {destinoPrincipal.cvegeo} - {destinoPrincipal.nomgeo}
          </div>
        </div>

        <div>
          <label className="block text-[10px] font-mono uppercase text-slate-400 mb-1">
            Economía de Referencia (Denominador)
          </label>
          <select
            value={cvegeoReferencia}
            onChange={(e) => setCvegeoReferencia(e.target.value)}
            className="w-full bg-[#0B0F17] border border-slate-700 rounded px-3 py-2 text-xs text-white"
          >
            <option value="00">00 - Nacional (Total País)</option>
            {entidades.map((e) => (
              <option key={e.cve_ent} value={e.cve_ent}>
                {e.cve_ent} - {e.nomgeo} (Estatal)
              </option>
            ))}
          </select>
        </div>

        <div>
          <label className="block text-[10px] font-mono uppercase text-slate-400 mb-1">
            Periodo Intercensal (Inicial → Final)
          </label>
          <div className="flex items-center gap-2">
            <select
              value={anioInicial}
              onChange={(e) => setAnioInicial(Number(e.target.value))}
              className="w-full bg-[#0B0F17] border border-slate-700 rounded px-2 py-2 text-xs text-white font-mono"
            >
              {[2004, 2009, 2014, 2019].map((a) => (
                <option key={a} value={a}>
                  {a}
                </option>
              ))}
            </select>
            <span className="text-slate-500">→</span>
            <select
              value={anioFinal}
              onChange={(e) => setAnioFinal(Number(e.target.value))}
              className="w-full bg-[#0B0F17] border border-slate-700 rounded px-2 py-2 text-xs text-white font-mono"
            >
              {[2009, 2014, 2019, 2024].map((a) => (
                <option key={a} value={a}>
                  {a}
                </option>
              ))}
            </select>
          </div>
        </div>

        <div>
          <label className="block text-[10px] font-mono uppercase text-slate-400 mb-1">
            Desagregación SCIAN
          </label>
          <select
            value={nivelScianFiltro}
            onChange={(e) => setNivelScianFiltro(Number(e.target.value))}
            className="w-full bg-[#0B0F17] border border-slate-700 rounded px-3 py-2 text-xs text-white"
          >
            <option value={0}>Todos los niveles cargados</option>
            <option value={2}>Gran Sector (2 dígitos)</option>
            <option value={3}>Subsector (3 dígitos)</option>
            <option value={4}>Rama (4 dígitos)</option>
            <option value={5}>Subrama (5 dígitos)</option>
            <option value={6}>Clase (6 dígitos)</option>
          </select>
        </div>

        <button
          onClick={handleEjecutarConsulta}
          disabled={ejecutando}
          className="w-full py-2 bg-blue-600 hover:bg-blue-500 text-white font-semibold rounded text-xs shadow transition"
        >
          {ejecutando ? "Calculando..." : "Ejecutar Modelo en SQLite"}
        </button>
      </div>

      {error && (
        <div className="p-3 rounded bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
          {error}
        </div>
      )}

      {/* Resultados del Cálculo */}
      {resultado && (
        <div className="space-y-4">
          {/* Tarjetas Resumen Demográfico y Estructural */}
          <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
            <div className="bg-[#111726] border border-slate-800 rounded-lg p-3.5">
              <span className="text-[10px] font-mono uppercase text-slate-400">
                CAGR Demográfica (CPV)
              </span>
              <p className="text-lg font-bold font-mono text-blue-400 mt-1">
                {resultado.cagr_poblacional.toFixed(2)}%
              </p>
              <span className="text-[10px] text-slate-500">
                Pob: {resultado.poblacion_inicial_region.toLocaleString()} →{" "}
                {resultado.poblacion_final_region.toLocaleString()}
              </span>
            </div>

            <div className="bg-[#111726] border border-slate-800 rounded-lg p-3.5">
              <span className="text-[10px] font-mono uppercase text-slate-400">
                Índice Especialización Krugman
              </span>
              <p className="text-lg font-bold font-mono text-emerald-400 mt-1">
                {resultado.indice_especializacion_global.toFixed(4)}
              </p>
              <span className="text-[10px] text-slate-500">
                Rango [0 Diversificado - 1 Concentrado]
              </span>
            </div>

            <div className="bg-[#111726] border border-slate-800 rounded-lg p-3.5">
              <span className="text-[10px] font-mono uppercase text-slate-400">
                Actividades Evaluadas
              </span>
              <p className="text-lg font-bold font-mono text-white mt-1">
                {resultado.total_actividades_evaluadas}
              </p>
              <span className="text-[10px] text-slate-500">
                En {resultado.parametros.nomgeo_estudio}
              </span>
            </div>

            <div className="bg-[#111726] border border-slate-800 rounded-lg p-3.5">
              <span className="text-[10px] font-mono uppercase text-slate-400">
                Reserva Art. 38 LSNIEG
              </span>
              <p className="text-lg font-bold font-mono text-amber-400 mt-1">
                {resultado.total_confidenciales}
              </p>
              <span className="text-[10px] text-slate-500">
                Celdas con secreto estadístico
              </span>
            </div>
          </div>

          {/* Tabla de Resultados Analíticos */}
          <div className="bg-[#111726] border border-slate-800 rounded-lg overflow-hidden">
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="bg-[#0B0F17] text-slate-400 font-mono text-[10px] uppercase border-b border-slate-800">
                  <tr>
                    <th className="px-3 py-2.5">SCIAN</th>
                    <th className="px-3 py-2.5">Actividad Económica</th>
                    <th className="px-3 py-2.5 text-right">Valor {anioInicial}</th>
                    <th className="px-3 py-2.5 text-right">Valor {anioFinal}</th>
                    <th className="px-3 py-2.5 text-right">CAGR %</th>
                    <th className="px-3 py-2.5 text-right">LQ ({anioFinal})</th>
                    <th className="px-3 py-2.5 text-right">Ef. Competitivo</th>
                    <th className="px-3 py-2.5">Tipología / Clasificación</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/70">
                  {resultado.filas.length === 0 ? (
                    <tr>
                      <td colSpan={8} className="px-4 py-8 text-center text-slate-500 font-mono">
                        No hay datos SAIC descargados en SQLite para {destinoPrincipal.nomgeo} en los años seleccionados. Ve a "1. Descargar Datos" y descárgalos primero.
                      </td>
                    </tr>
                  ) : (
                    resultado.filas.map((f) => (
                      <tr key={f.codigo_scian} className="hover:bg-slate-900/50">
                        <td className="px-3 py-2 font-mono font-bold text-emerald-400">
                          {f.codigo_scian}
                        </td>
                        <td className="px-3 py-2 max-w-xs truncate" title={f.descripcion_scian}>
                          {f.descripcion_scian}
                        </td>
                        <td className="px-3 py-2 text-right font-mono">
                          {f.valor_inicial_region.toLocaleString(undefined, {
                            maximumFractionDigits: 1,
                          })}
                        </td>
                        <td className="px-3 py-2 text-right font-mono">
                          {f.valor_final_region.toLocaleString(undefined, {
                            maximumFractionDigits: 1,
                          })}
                        </td>
                        <td className="px-3 py-2 text-right font-mono">
                          {f.cagr_regional.toFixed(2)}%
                        </td>
                        <td
                          className={`px-3 py-2 text-right font-mono font-bold ${
                            f.lq_final >= 1.0 ? "text-emerald-400" : "text-slate-400"
                          }`}
                        >
                          {f.lq_final.toFixed(2)}
                        </td>
                        <td
                          className={`px-3 py-2 text-right font-mono ${
                            f.efecto_competitivo >= 0 ? "text-blue-400" : "text-rose-400"
                          }`}
                        >
                          {f.efecto_competitivo >= 0 ? "+" : ""}
                          {f.efecto_competitivo.toFixed(1)}
                        </td>
                        <td className="px-3 py-2">
                          <span
                            className={`text-[10px] font-mono px-2 py-0.5 rounded border ${
                              f.lq_final >= 1.2 && f.efecto_competitivo >= 0
                                ? "bg-emerald-500/15 text-emerald-300 border-emerald-500/30"
                                : f.es_confidencial
                                ? "bg-amber-500/15 text-amber-300 border-amber-500/30"
                                : "bg-slate-800 text-slate-300 border-slate-700"
                            }`}
                          >
                            {f.clasificacion}
                          </span>
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}