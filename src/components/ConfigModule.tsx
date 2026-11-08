import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CheckCircleIcon } from "./Icons";

export default function ConfigModule() {
  const [token, setToken] = useState("");
  const [mostrarCaracteres, setMostrarCaracteres] = useState(false);
  const [seccionTokenVisible, setSeccionTokenVisible] = useState(true);
  const [mensajeGuardado, setMensajeGuardado] = useState("");
  const [resultadoPrueba, setResultadoPrueba] = useState("");
  const [errorPrueba, setErrorPrueba] = useState("");
  const [probando, setProbando] = useState(false);

  useEffect(() => {
    invoke<string>("obtener_token_config")
      .then((t) => {
        setToken(t);
        // Si ya hay un token configurado en SQLite, inicia con los caracteres ocultos
        if (t && t.length > 0) {
          setMostrarCaracteres(false);
        }
      })
      .catch(console.error);
  }, []);

  async function handleGuardarToken() {
    setMensajeGuardado("");
    setErrorPrueba("");
    try {
      await invoke("guardar_token_config", { token });
      setMensajeGuardado("Token guardado correctamente en la base de datos SQLite (sys_config).");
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

  return (
    <div className="max-w-3xl mx-auto space-y-6">
      <div className="flex items-center justify-between border-b border-slate-200 pb-4">
        <div>
          <h2 className="text-lg font-bold text-slate-800">
            4. Configuración del Sistema
          </h2>
          <p className="text-xs text-slate-500 mt-0.5">
            Parámetros de conexión a la API del Banco de Indicadores (BISE 2.0) y almacenamiento local SQLite.
          </p>
        </div>

        <button
          onClick={() => setSeccionTokenVisible(!seccionTokenVisible)}
          className="px-3 py-1.5 rounded border border-slate-300 bg-white hover:bg-slate-50 text-xs font-medium text-slate-700 transition"
        >
          {seccionTokenVisible ? "Ocultar Panel de Token" : "Mostrar Panel de Token"}
        </button>
      </div>

      {seccionTokenVisible ? (
        <div className="bg-white border border-slate-200 rounded-xl p-6 shadow-sm space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold text-slate-800">
                Credencial de Acceso API INEGI (Token BISE 2.0 / DENUE)
              </h3>
              <p className="text-xs text-slate-500 mt-0.5">
                El token se almacena localmente en la tabla <code className="text-blue-600 font-mono">sys_config</code> de SQLite y se inyecta automáticamente en todas las consultas.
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
            <div className="relative flex-1">
              <input
                type={mostrarCaracteres ? "text" : "password"}
                value={token}
                onChange={(e) => setToken(e.target.value)}
                placeholder="Escribe o pega aquí tu Token del INEGI..."
                className="w-full bg-slate-50 border border-slate-300 rounded-lg px-3.5 py-2.5 text-xs font-mono text-slate-800 focus:outline-none focus:border-blue-600 focus:bg-white"
              />
            </div>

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

          {errorPrueba && (
            <div className="p-3 rounded-lg bg-rose-50 border border-rose-200 text-xs text-rose-700 font-mono">
              {errorPrueba}
            </div>
          )}
        </div>
      ) : (
        <div className="bg-slate-50 border border-slate-200 rounded-xl p-4 flex items-center justify-between text-xs text-slate-600">
          <span>El panel de configuración del Token se encuentra oculto por privacidad.</span>
          <button
            onClick={() => setSeccionTokenVisible(true)}
            className="text-blue-600 font-semibold hover:underline"
          >
            Mostrar
          </button>
        </div>
      )}
    </div>
  );
}