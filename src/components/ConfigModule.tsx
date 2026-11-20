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
    invoke<MunicipioGeo[]>("obtener_municipios_locales", {
      cveEnt: cveEntLimpiar,
    })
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
      setMensajeGuardado("Token guardado correctamente en SQLite (app_config).");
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
        entidades.find((e) => e.cve_ent === cveEntLimpiar)?.nomgeo ||
        cveEntLimpiar;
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
    <div className="max-w-4xl mx-auto space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
        <div>
          <h2 className="text-base font-bold text-white">
            4. Configuración y Mantenimiento de Base de Datos
          </h2>
          <p className="text-xs text-slate-400 mt-0.5">
            Gestión de credencial INEGI BISE 2.0 y limpieza granular (por
            Estado, Municipio o Total) de SQLite.
          </p>
        </div>

        <button
          onClick={() => setSeccionTokenVisible(!seccionTokenVisible)}
          className="px-3 py-1.5 rounded-lg border border-slate-700 bg-slate-900 hover:bg-slate-800 text-xs font-medium text-slate-200 transition"
        >
          {seccionTokenVisible
            ? "Ocultar Panel de Token"
            : "Mostrar Panel de Token"}
        </button>
      </div>

      {/* PANEL 1: TOKEN OCULTABLE */}
      {seccionTokenVisible ? (
        <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-sm font-bold text-white">
                Credencial de Acceso API INEGI (Token BISE 2.0)
              </h3>
              <p className="text-xs text-slate-400 mt-0.5">
                Guardado localmente en la tabla{" "}
                <code className="text-emerald-400 font-mono">app_config</code>{" "}
                de SQLite.
              </p>
            </div>
            {token.trim().length > 0 && (
              <span className="inline-flex items-center gap-1.5 text-xs font-mono text-emerald-300 bg-emerald-500/10 px-2.5 py-1 rounded-full border border-emerald-500/30">
                <CheckCircleIcon className="w-4 h-4 text-emerald-400" />
                <span>Configurado</span>
              </span>
            )}
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <input
              type={mostrarCaracteres ? "text" : "password"}
              value={token}
              onChange={(e) => setToken(e.target.value)}
              placeholder="Escribe o pega aquí tu Token del INEGI..."
              className="flex-1 min-w-[240px] bg-[#0B0F17] border border-slate-700 rounded-lg px-3.5 py-2.5 text-xs font-mono text-slate-100 placeholder-slate-500 focus:outline-none focus:border-emerald-500"
            />

            <button
              type="button"
              onClick={() => setMostrarCaracteres(!mostrarCaracteres)}
              className="px-3.5 py-2.5 rounded-lg border border-slate-700 bg-slate-900 hover:bg-slate-800 text-xs font-medium text-slate-200 transition shrink-0"
            >
              {mostrarCaracteres ? "Ocultar texto" : "Ver texto"}
            </button>

            <button
              type="button"
              onClick={handleGuardarToken}
              className="px-4 py-2.5 rounded-lg bg-cyan-600 hover:bg-cyan-500 text-white text-xs font-semibold transition shrink-0"
            >
              Guardar Token
            </button>

            <button
              type="button"
              onClick={handleProbarConexion}
              disabled={probando || !token.trim()}
              className="px-4 py-2.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-semibold transition shrink-0"
            >
              {probando ? "Probando..." : "Probar URL BISE 2.0"}
            </button>
          </div>

          {mensajeGuardado && (
            <div className="p-3 rounded-lg bg-cyan-950/40 border border-cyan-500/40 text-xs text-cyan-200 font-medium">
              {mensajeGuardado}
            </div>
          )}

          {resultadoPrueba && (
            <div className="p-3 rounded-lg bg-emerald-950/40 border border-emerald-500/40 text-xs text-emerald-200 font-mono">
              {resultadoPrueba}
            </div>
          )}
        </div>
      ) : (
        <div className="bg-[#111726] border border-slate-800 rounded-lg p-4 flex items-center justify-between text-xs text-slate-400">
          <span>El panel de configuración del Token se encuentra oculto.</span>
          <button
            onClick={() => setSeccionTokenVisible(true)}
            className="text-emerald-400 font-semibold hover:underline"
          >
            Mostrar
          </button>
        </div>
      )}

      {/* PANEL 2: LIMPIEZA DE BASE DE DATOS POR ESTADO, MUNICIPIO O TOTAL */}
      <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-5">
        <div>
          <h3 className="text-sm font-bold text-white">
            Limpieza y Depuración de Datos Locales (SQLite)
          </h3>
          <p className="text-xs text-slate-400 mt-0.5">
            Elimina los registros demográficos (CPV) y económicos (SAIC) de un
            Estado, de un Municipio específico o vacía la base de datos
            completa. Al limpiar una zona, su indicador de descarga se desmarca
            inmediatamente.
          </p>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          {/* Limpiar por Estado */}
          <div className="border border-slate-800 rounded-lg p-4 bg-[#0B0F17] space-y-3">
            <h4 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              A. Limpiar por Estado (Entidad Federativa)
            </h4>
            <select
              value={cveEntLimpiar}
              onChange={(e) => setCveEntLimpiar(e.target.value)}
              className="w-full bg-[#111726] border border-slate-700 rounded-lg px-3 py-2 text-xs text-slate-100 focus:outline-none focus:border-amber-500"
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
              className="w-full py-2 bg-amber-600/20 hover:bg-amber-600/30 border border-amber-500/40 disabled:opacity-40 text-amber-200 rounded-lg text-xs font-semibold transition"
            >
              Borrar Datos del Estado Seleccionado
            </button>
          </div>

          {/* Limpiar por Municipio */}
          <div className="border border-slate-800 rounded-lg p-4 bg-[#0B0F17] space-y-3">
            <h4 className="text-xs font-bold uppercase tracking-wider text-slate-300">
              B. Limpiar por Municipio Específico
            </h4>
            <select
              value={cvegeoMunLimpiar}
              onChange={(e) => setCvegeoMunLimpiar(e.target.value)}
              className="w-full bg-[#111726] border border-slate-700 rounded-lg px-3 py-2 text-xs text-slate-100 focus:outline-none focus:border-amber-500"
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
              className="w-full py-2 bg-amber-600/20 hover:bg-amber-600/30 border border-amber-500/40 disabled:opacity-40 text-amber-200 rounded-lg text-xs font-semibold transition"
            >
              Borrar Datos del Municipio Seleccionado
            </button>
          </div>
        </div>

        {/* Limpieza Total */}
        <div className="border border-rose-500/30 bg-rose-950/20 rounded-lg p-4 flex flex-wrap items-center justify-between gap-4">
          <div className="space-y-1.5">
            <h4 className="text-xs font-bold uppercase tracking-wider text-rose-300">
              C. Limpieza Total de la Base de Datos
            </h4>
            <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
              <input
                type="checkbox"
                checked={incluirCatalogosEnPurga}
                onChange={(e) => setIncluirCatalogosEnPurga(e.target.checked)}
              />
              <span>
                Incluir también catálogos de Estados/Municipios y claves SCIAN
                (requerirá volver a sincronizarlos)
              </span>
            </label>
          </div>

          <button
            onClick={handleLimpiarBaseDatosTotal}
            className="px-4 py-2 bg-rose-600 hover:bg-rose-500 text-white rounded-lg text-xs font-semibold transition shrink-0"
          >
            Limpiar Base de Datos Totalmente
          </button>
        </div>

        {mensajeLimpieza && (
          <div className="p-3 rounded-lg bg-emerald-950/40 border border-emerald-500/40 text-xs text-emerald-200 font-medium">
            {mensajeLimpieza}
          </div>
        )}

        {errorPrueba && (
          <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
            {errorPrueba}
          </div>
        )}
      </div>
    </div>
  );
}