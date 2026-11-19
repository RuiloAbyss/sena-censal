import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { EntidadGeo, MunicipioGeo } from "../types";
import { CheckCircleIcon } from "./Icons";

export default function ConfigModule() {
  const [token, setToken] = useState("");
  const [mostrarCaracteres, setMostrarCaracteres] = useState(false);
  const [seccionTokenVisible, setSeccionTokenVisible] = useState(true);
  const [mensajeGuardado, setMensajeGuardado] = useState("");
  const [resultadoPrueba, setResultadoPrueba] = useState("");
  const [errorPrueba, setErrorPrueba] = useState("");
  const [probando, setProbando] = useState(false);

  // Estados para limpieza selectiva o total de SQLite
  const [entidades, setEntidades] = useState<EntidadGeo[]>([]);
  const [cveEntLimpiar, setCveEntLimpiar] = useState("");
  const [municipios, setMunicipios] = useState<MunicipioGeo[]>([]);
  const [cvegeoMunLimpiar, setCvegeoMunLimpiar] = useState("");
  const [incluirCatalogosEnPurga, setIncluirCatalogosEnPurga] = useState(false);
  const [mensajeLimpieza, setMensajeLimpieza] = useState("");

  useEffect(() => {
    invoke<string>("obtener_token_config")
      .then((t) => {
        setToken(t);
        if (t && t.length > 0) {
          setMostrarCaracteres(false);
        }
      })
      .catch(console.error);

    invoke<EntidadGeo[]>("obtener_entidades_locales")
      .then((lista) => {
        setEntidades(lista);
        if (lista.length > 0) {
          setCveEntLimpiar(lista[0].cve_ent);
        }
      })
      .catch(console.error);
  }, []);

  useEffect(() => {
    if (!cveEntLimpiar) return;
    invoke<MunicipioGeo[]>("obtener_municipios_locales", { cveEnt: cveEntLimpiar })
      .then((lista) => {
        setMunicipios(lista);
        if (lista.length > 0) {
          setCvegeoMunLimpiar(lista[0].cvegeo);
        }
      })
      .catch(console.error);
  }, [cveEntLimpiar]);

  async function handleGuardarToken() {
    setMensajeGuardado("");
    setErrorPrueba("");
    try {
      await invoke("guardar_token_config", { token });
      setMensajeGuardado("Token guardado correctamente en SQLite (sys_config).");
    } catch (e) {
      setErrorPrueba(String(e));
    }
  }

  async function handleProbarConexion() {
    setProbando(true);
    setResultadoPrueba("");
    setErrorPrueba("");
    try {
      await invoke("guardar_token_config", { token });
      const msg = await invoke<string>("probar_token_inegi_cmd", { token });
      setResultadoPrueba(msg);
    } catch (e) {
      setErrorPrueba(String(e));
    } finally {
      setProbando(false);
    }
  }

  async function handleLimpiarPorEstado() {
    if (!cveEntLimpiar) return;
    setMensajeLimpieza("");
    try {
      const n = await invoke<number>("limpiar_bd_por_estado", {
        cveEnt: cveEntLimpiar,
      });
      const entNombre =
        entidades.find((e) => e.cve_ent === cveEntLimpiar)?.nomgeo || cveEntLimpiar;
      setMensajeLimpieza(
        `Se eliminaron ${n} registros (CPV y SAIC) del estado ${cveEntLimpiar} - ${entNombre}.`
      );
    } catch (e) {
      setErrorPrueba(String(e));
    }
  }

  async function handleLimpiarPorMunicipio() {
    if (!cvegeoMunLimpiar) return;
    setMensajeLimpieza("");
    try {
      const n = await invoke<number>("limpiar_bd_por_municipio", {
        cvegeo: cvegeoMunLimpiar,
      });
      const munNombre =
        municipios.find((m) => m.cvegeo === cvegeoMunLimpiar)?.nomgeo ||
        cvegeoMunLimpiar;
      setMensajeLimpieza(
        `Se eliminaron ${n} registros (CPV y SAIC) del municipio ${cvegeoMunLimpiar} - ${munNombre}.`
      );
    } catch (e) {
      setErrorPrueba(String(e));
    }
  }

  async function handleLimpiarBaseDatosTotal() {
    setMensajeLimpieza("");
    setErrorPrueba("");
    try {
      const n = await invoke<number>("limpiar_bd_total", {
        incluirCatalogos: incluirCatalogosEnPurga,
      });
      if (incluirCatalogosEnPurga) {
        setEntidades([]);
        setMunicipios([]);
        setCveEntLimpiar("");
        setCvegeoMunLimpiar("");
      }
      setMensajeLimpieza(
        `Limpieza total completada: ${n} registros eliminados de SQLite (el Token se conservó intacto).`
      );
    } catch (e) {
      setErrorPrueba(String(e));
    }
  }

  return (
    <div className="max-w-4xl mx-auto space-y-6">
      <div className="flex items-center justify-between border-b border-slate-200 pb-4">
        <div>
          <h2 className="text-lg font-bold text-slate-800">
            4. Configuración y Mantenimiento de Base de Datos
          </h2>
          <p className="text-xs text-slate-500 mt-0.5">
            Gestión de credencial INEGI BISE 2.0 y limpieza granular (por Estado, Municipio o Total) de SQLite.
          </p>
        </div>

        <button
          onClick={() => setSeccionTokenVisible(!seccionTokenVisible)}
          className="px-3 py-1.5 rounded border border-slate-300 bg-white hover:bg-slate-50 text-xs font-medium text-slate-700 transition"
        >
          {seccionTokenVisible ? "Ocultar Panel de Token" : "Mostrar Panel de Token"}
        </button>
      </div>

      {/* PANEL 1: TOKEN OCULTABLE */}
      {seccionTokenVisible ? (
        <div className="bg-white border border-slate-200 rounded-xl p-6 shadow-sm space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold text-slate-800">
                Credencial de Acceso API INEGI (Token BISE 2.0 / DENUE)
              </h3>
              <p className="text-xs text-slate-500 mt-0.5">
                Guardado en la tabla <code className="text-blue-600 font-mono">sys_config</code> de SQLite.
              </p>
            </div>
            {token.trim().length > 0 && (
              <span className="inline-flex items-center gap-1.5 text-xs font-medium text-emerald-600 bg-emerald-50 px-2.5 py-1 rounded-full border border-emerald-200">
                <CheckCircleIcon className="w-4 h-4 text-emerald-500" />
                <span>Configurado</span>
              </span>
            )}
          </div>

          <div className="flex items-center gap-2">
            <input
              type={mostrarCaracteres ? "text" : "password"}
              value={token}
              onChange={(e) => setToken(e.target.value)}
              placeholder="Escribe o pega aquí tu Token del INEGI..."
              className="flex-1 bg-slate-50 border border-slate-300 rounded-lg px-3.5 py-2.5 text-xs font-mono text-slate-800 focus:outline-none focus:border-blue-600 focus:bg-white"
            />

            <button
              type="button"
              onClick={() => setMostrarCaracteres(!mostrarCaracteres)}
              className="px-3.5 py-2.5 rounded-lg border border-slate-300 bg-slate-50 hover:bg-slate-100 text-xs font-medium text-slate-700 transition shrink-0"
            >
              {mostrarCaracteres ? "Ocultar texto" : "Ver texto"}
            </button>

            <button
              type="button"
              onClick={handleGuardarToken}
              className="px-4 py-2.5 rounded-lg bg-blue-600 hover:bg-blue-700 text-white text-xs font-semibold transition shrink-0"
            >
              Guardar Token
            </button>

            <button
              type="button"
              onClick={handleProbarConexion}
              disabled={probando || !token.trim()}
              className="px-4 py-2.5 rounded-lg bg-emerald-600 hover:bg-emerald-700 disabled:opacity-40 text-white text-xs font-semibold transition shrink-0"
            >
              {probando ? "Probando..." : "Probar URL BISE 2.0"}
            </button>
          </div>

          {mensajeGuardado && (
            <div className="p-3 rounded-lg bg-blue-50 border border-blue-200 text-xs text-blue-800 font-medium">
              {mensajeGuardado}
            </div>
          )}

          {resultadoPrueba && (
            <div className="p-3 rounded-lg bg-emerald-50 border border-emerald-200 text-xs text-emerald-800 font-mono">
              {resultadoPrueba}
            </div>
          )}
        </div>
      ) : (
        <div className="bg-slate-50 border border-slate-200 rounded-xl p-4 flex items-center justify-between text-xs text-slate-600">
          <span>El panel de configuración del Token se encuentra oculto.</span>
          <button
            onClick={() => setSeccionTokenVisible(true)}
            className="text-blue-600 font-semibold hover:underline"
          >
            Mostrar
          </button>
        </div>
      )}

      {/* PANEL 2: LIMPIEZA DE BASE DE DATOS POR ESTADO, MUNICIPIO O TOTAL */}
      <div className="bg-white border border-slate-200 rounded-xl p-6 shadow-sm space-y-5">
        <div>
          <h3 className="text-sm font-bold text-slate-800">
            Limpieza y Depuración de Datos Locales (SQLite)
          </h3>
          <p className="text-xs text-slate-500 mt-0.5">
            Elimina los registros demográficos (CPV) y económicos (SAIC) de un Estado, de un Municipio específico o vacía la base de datos completa. Al limpiar una zona, su indicador de descarga se desmarca inmediatamente.
          </p>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {/* Limpiar por Estado */}
          <div className="border border-slate-200 rounded-lg p-4 bg-slate-50/60 space-y-3">
            <h4 className="text-xs font-bold uppercase text-slate-700">
              A. Limpiar por Estado (Entidad Federativa)
            </h4>
            <select
              value={cveEntLimpiar}
              onChange={(e) => setCveEntLimpiar(e.target.value)}
              className="w-full bg-white border border-slate-300 rounded px-3 py-2 text-xs text-slate-800"
            >
              {entidades.map((e) => (
                <option key={e.cve_ent} value={e.cve_ent}>
                  {e.cve_ent} - {e.nomgeo}
                </option>
              ))}
            </select>
            <button
              onClick={handleLimpiarPorEstado}
              disabled={!cveEntLimpiar}
              className="w-full py-2 bg-amber-600 hover:bg-amber-700 disabled:opacity-40 text-white rounded text-xs font-semibold transition"
            >
              Borrar Datos del Estado Seleccionado
            </button>
          </div>

          {/* Limpiar por Municipio */}
          <div className="border border-slate-200 rounded-lg p-4 bg-slate-50/60 space-y-3">
            <h4 className="text-xs font-bold uppercase text-slate-700">
              B. Limpiar por Municipio Específico
            </h4>
            <select
              value={cvegeoMunLimpiar}
              onChange={(e) => setCvegeoMunLimpiar(e.target.value)}
              className="w-full bg-white border border-slate-300 rounded px-3 py-2 text-xs text-slate-800"
            >
              {municipios.map((m) => (
                <option key={m.cvegeo} value={m.cvegeo}>
                  {m.cvegeo} - {m.nomgeo}
                </option>
              ))}
            </select>
            <button
              onClick={handleLimpiarPorMunicipio}
              disabled={!cvegeoMunLimpiar}
              className="w-full py-2 bg-amber-600 hover:bg-amber-700 disabled:opacity-40 text-white rounded text-xs font-semibold transition"
            >
              Borrar Datos del Municipio Seleccionado
            </button>
          </div>
        </div>

        {/* Limpieza Total */}
        <div className="border border-rose-200 bg-rose-50/40 rounded-lg p-4 flex flex-wrap items-center justify-between gap-4">
          <div className="space-y-1">
            <h4 className="text-xs font-bold uppercase text-rose-800">
              C. Limpieza Total de la Base de Datos
            </h4>
            <label className="flex items-center gap-2 text-xs text-slate-600 cursor-pointer">
              <input
                type="checkbox"
                checked={incluirCatalogosEnPurga}
                onChange={(e) => setIncluirCatalogosEnPurga(e.target.checked)}
              />
              <span>
                Incluir también catálogos de Estados/Municipios y claves SCIAN (requerirá volver a sincronizarlos)
              </span>
            </label>
          </div>

          <button
            onClick={handleLimpiarBaseDatosTotal}
            className="px-4 py-2 bg-rose-600 hover:bg-rose-700 text-white rounded text-xs font-semibold transition shrink-0"
          >
            Limpiar Base de Datos Totalmente
          </button>
        </div>

        {mensajeLimpieza && (
          <div className="p-3 rounded-lg bg-emerald-50 border border-emerald-200 text-xs text-emerald-800 font-medium">
            {mensajeLimpieza}
          </div>
        )}

        {errorPrueba && (
          <div className="p-3 rounded-lg bg-rose-50 border border-rose-200 text-xs text-rose-700 font-mono">
            {errorPrueba}
          </div>
        )}
      </div>
    </div>
  );
}