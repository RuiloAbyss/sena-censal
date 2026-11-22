import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { RegistroBancoAnalisis } from "../types";
import { CheckCircleIcon, DownloadIcon, RefreshIcon } from "./Icons";

interface Props {
  onEjecutarEstudio: (
    estudio: RegistroBancoAnalisis,
    advertencias: string[]
  ) => void;
}

interface RespuestaExportacionSCN {
  ruta_archivo: string;
  nombre_archivo: string;
}

interface ProgresoPreparacionBanco {
  estudio_id: number;
  paso_actual: number;
  total_pasos: number;
  estado: string;
  mensaje: string;
}

interface ResultadoPreparacionBanco {
  estudio: RegistroBancoAnalisis;
  descargas_realizadas: number;
  omitidas_en_bd: number;
  advertencias: string[];
}

export default function BancoAnalisisModule({ onEjecutarEstudio }: Props) {
  const [estudios, setEstudios] = useState<RegistroBancoAnalisis[]>([]);
  const [cargando, setCargando] = useState(false);
  const [busqueda, setBusqueda] = useState("");
  const [errorMsg, setErrorMsg] = useState("");
  const [infoMsg, setInfoMsg] = useState("");
  const [ultimaExportacion, setUltimaExportacion] =
    useState<RespuestaExportacionSCN | null>(null);

  const [ejecutandoId, setEjecutandoId] = useState<number | null>(null);
  const [forzarRedescarga, setForzarRedescarga] = useState(false);
  const [progresoPrep, setProgresoPrep] =
    useState<ProgresoPreparacionBanco | null>(null);

  const inputFileRef = useRef<HTMLInputElement | null>(null);

  async function cargarEstudios() {
    setCargando(true);
    setErrorMsg("");
    try {
      const lista = await invoke<RegistroBancoAnalisis[]>(
        "listar_banco_analisis"
      );
      setEstudios(lista);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setCargando(false);
    }
  }

  useEffect(() => {
    cargarEstudios();
    const unlisten = listen<ProgresoPreparacionBanco>(
      "banco:prep_progress",
      (ev) => {
        setProgresoPrep(ev.payload);
      }
    );
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  async function handleImportarArchivo(
    ev: React.ChangeEvent<HTMLInputElement>
  ) {
    const file = ev.target.files?.[0];
    ev.target.value = "";
    if (!file) return;

    setErrorMsg("");
    setInfoMsg("");
    setUltimaExportacion(null);

    try {
      const contenido = await file.text();
      const importado = await invoke<RegistroBancoAnalisis>(
        "importar_analisis_scn",
        { contenido }
      );
      setInfoMsg(
        `Estudio "${importado.nombre}" importado correctamente desde ${file.name}. Ya puedes ejecutarlo.`
      );
      await cargarEstudios();
    } catch (e) {
      setErrorMsg(String(e));
    }
  }

  async function handleExportarScn(id: number) {
    setErrorMsg("");
    setInfoMsg("");
    try {
      const resp = await invoke<RespuestaExportacionSCN>(
        "exportar_analisis_scn",
        { id }
      );
      setUltimaExportacion(resp);
    } catch (e) {
      setErrorMsg(String(e));
    }
  }

  async function handleAbrirCarpeta(ruta: string) {
    try {
      await invoke("abrir_ruta_sistema", { ruta, soloCarpeta: true });
    } catch (e) {
      setErrorMsg(String(e));
    }
  }

  async function handleEliminar(estudio: RegistroBancoAnalisis) {
    setErrorMsg("");
    setInfoMsg("");
    try {
      await invoke("eliminar_banco_analisis", { id: estudio.id });
      setInfoMsg(`Estudio "${estudio.nombre}" eliminado del Banco.`);
      await cargarEstudios();
    } catch (e) {
      setErrorMsg(String(e));
    }
  }

  async function handleEjecutar(estudio: RegistroBancoAnalisis) {
    setErrorMsg("");
    setInfoMsg("");
    setUltimaExportacion(null);
    setEjecutandoId(estudio.id);
    setProgresoPrep({
      estudio_id: estudio.id,
      paso_actual: 0,
      total_pasos: 1,
      estado: "VERIFICANDO",
      mensaje: `Verificando datos locales para "${estudio.nombre}"...`,
    });

    try {
      const prep = await invoke<ResultadoPreparacionBanco>(
        "preparar_datos_banco_analisis",
        {
          id: estudio.id,
          forzarRedescarga,
        }
      );
      onEjecutarEstudio(prep.estudio, prep.advertencias);
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setEjecutandoId(null);
    }
  }

  const estudiosFiltrados = estudios.filter((e) => {
    const q = busqueda.trim().toLowerCase();
    if (!q) return true;
    return (
      e.nombre.toLowerCase().includes(q) ||
      e.autor.toLowerCase().includes(q) ||
      e.descripcion.toLowerCase().includes(q) ||
      e.configuracion.codigos_scian.some((c) => c.toLowerCase().includes(q))
    );
  });

  return (
    <div className="space-y-5">
      {/* Cabecera */}
      <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
          <div>
            <h2 className="text-sm font-bold text-white">
              Banco de Análisis Científicos (.scn)
            </h2>
            <p className="text-xs text-slate-400 mt-0.5">
              Guarda, comparte e importa configuraciones completas de estudios.
              Al ejecutar un estudio, SENA-Censal descarga automáticamente los
              datos CPV y SAIC faltantes y abre los resultados.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <input
              ref={inputFileRef}
              type="file"
              accept=".scn,.json"
              onChange={handleImportarArchivo}
              className="hidden"
            />

            <label className="flex items-center gap-1.5 text-[11px] font-mono text-slate-300 cursor-pointer bg-[#0B0F17] border border-slate-700 rounded-lg px-2.5 py-2">
              <input
                type="checkbox"
                checked={forzarRedescarga}
                onChange={(e) => setForzarRedescarga(e.target.checked)}
              />
              <span>Forzar re-descarga</span>
            </label>

            <button
              onClick={() => inputFileRef.current?.click()}
              disabled={ejecutandoId !== null}
              className="px-3.5 py-2 rounded-lg bg-cyan-600 hover:bg-cyan-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-1.5 shadow"
            >
              <DownloadIcon className="w-3.5 h-3.5 rotate-180" />
              <span>Importar .scn</span>
            </button>

            <button
              onClick={cargarEstudios}
              disabled={cargando}
              className="px-3 py-2 rounded-lg bg-slate-900 border border-slate-700 hover:bg-slate-800 text-xs font-medium text-slate-200 flex items-center gap-1.5"
            >
              <RefreshIcon className="w-3.5 h-3.5 text-emerald-400" />
              <span>Actualizar</span>
            </button>
          </div>
        </div>

        {errorMsg && (
          <div className="p-3 rounded-lg bg-rose-950/50 border border-rose-500/40 text-xs text-rose-200 font-mono">
            {errorMsg}
          </div>
        )}

        {infoMsg && (
          <div className="p-3 rounded-lg bg-emerald-950/40 border border-emerald-500/40 text-xs text-emerald-200">
            {infoMsg}
          </div>
        )}

        {ultimaExportacion && (
          <div className="p-3.5 rounded-lg bg-emerald-950/35 border border-emerald-500/40 flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-0.5 min-w-0">
              <div className="text-xs font-bold text-emerald-300 flex items-center gap-1.5">
                <CheckCircleIcon className="w-4 h-4 shrink-0" />
                <span>
                  Archivo compartido listo: {ultimaExportacion.nombre_archivo}
                </span>
              </div>
              <div className="text-[11px] font-mono text-slate-300 truncate">
                {ultimaExportacion.ruta_archivo}
              </div>
            </div>

            <button
              onClick={() => handleAbrirCarpeta(ultimaExportacion.ruta_archivo)}
              className="px-3 py-1.5 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 text-slate-200 text-xs font-medium shrink-0"
            >
              Ver en carpeta
            </button>
          </div>
        )}

        {/* Progreso en vivo al preparar datos antes de ejecutar */}
        {ejecutandoId !== null && progresoPrep && (
          <div className="p-4 rounded-lg bg-[#0B0F17] border border-cyan-500/40 space-y-2.5">
            <div className="flex items-center justify-between text-xs">
              <span className="font-bold text-cyan-300">
                Preparando datos y ejecutando estudio...
              </span>
              <span className="font-mono text-slate-300">
                Paso {progresoPrep.paso_actual} / {progresoPrep.total_pasos}
              </span>
            </div>
            <div className="w-full h-2 bg-slate-800 rounded-full overflow-hidden">
              <div
                className="h-full bg-emerald-500 transition-all duration-300"
                style={{
                  width: `${Math.min(
                    100,
                    Math.round(
                      (progresoPrep.paso_actual /
                        Math.max(1, progresoPrep.total_pasos)) *
                        100
                    )
                  )}%`,
                }}
              />
            </div>
            <div className="text-[11px] font-mono text-slate-300">
              {progresoPrep.mensaje}
            </div>
          </div>
        )}

        {/* Buscador */}
        <div className="flex items-center justify-between gap-3">
          <input
            type="text"
            value={busqueda}
            onChange={(e) => setBusqueda(e.target.value)}
            placeholder="Buscar por nombre, autor, descripción o clave SCIAN..."
            className="flex-1 bg-[#0B0F17] border border-slate-700 rounded-lg px-3 py-2 text-xs text-white"
          />
          <span className="text-xs font-mono text-slate-400 shrink-0">
            {estudiosFiltrados.length} estudio(s)
          </span>
        </div>
      </div>

      {/* Lista de estudios guardados */}
      {cargando ? (
        <div className="bg-[#111726] border border-slate-800 rounded-lg p-10 text-center text-xs font-mono text-slate-400">
          Cargando Banco de Análisis...
        </div>
      ) : estudiosFiltrados.length === 0 ? (
        <div className="bg-[#111726] border border-slate-800 rounded-lg p-10 text-center space-y-2">
          <div className="text-sm font-semibold text-slate-300">
            No hay estudios guardados en el Banco de Análisis
          </div>
          <p className="text-xs text-slate-400 max-w-md mx-auto">
            Configura un análisis en <strong>3. Análisis Regional</strong> y
            pulsa <strong>Guardar en Banco</strong>, o haz clic en{" "}
            <strong>Importar .scn</strong> para cargar el estudio de otro
            investigador.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          {estudiosFiltrados.map((est) => {
            const cfg = est.configuracion;
            const enEjecucion = ejecutandoId === est.id;
            const anioDem = cfg.usar_anio_fiscal
              ? cfg.periodo_economico - 1
              : cfg.periodo_economico;

            return (
              <div
                key={est.id}
                className="bg-[#111726] border border-slate-800 hover:border-slate-700 rounded-lg p-4 flex flex-col justify-between gap-4 transition"
              >
                <div className="space-y-2.5">
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <h3 className="text-sm font-bold text-white truncate">
                        {est.nombre}
                      </h3>
                      <div className="text-[11px] text-slate-400 mt-0.5 flex flex-wrap items-center gap-2">
                        {est.autor && (
                          <span className="text-cyan-300 font-medium">
                            {est.autor}
                          </span>
                        )}
                        <span className="font-mono text-slate-500">
                          {est.actualizado_en}
                        </span>
                      </div>
                    </div>

                    <span className="px-2 py-0.5 rounded bg-emerald-500/15 border border-emerald-500/30 text-[10px] font-mono font-bold text-emerald-300 shrink-0">
                      CE {cfg.periodo_economico} (PTE {anioDem})
                    </span>
                  </div>

                  {est.descripcion && (
                    <p className="text-xs text-slate-300 leading-relaxed">
                      {est.descripcion}
                    </p>
                  )}

                  {/* Resumen técnico de parámetros */}
                  <div className="grid grid-cols-2 gap-2 bg-[#0B0F17] border border-slate-800 rounded-lg p-2.5 text-[11px] font-mono">
                    <div>
                      <span className="text-slate-500">Regiones:</span>{" "}
                      <strong className="text-white">
                        {cfg.cvegeos.length}
                      </strong>{" "}
                      <span className="text-slate-500">
                        ({est.entidades_requeridas.join(", ")})
                      </span>
                    </div>
                    <div>
                      <span className="text-slate-500">Industrias:</span>{" "}
                      <strong className="text-cyan-300">
                        {cfg.codigos_scian.slice(0, 4).join(", ")}
                        {cfg.codigos_scian.length > 4
                          ? ` +${cfg.codigos_scian.length - 4}`
                          : ""}
                      </strong>
                    </div>
                    <div>
                      <span className="text-slate-500">CPV req.:</span>{" "}
                      <strong className="text-emerald-300">
                        {est.periodos_cpv_requeridos.join(" & ")}
                      </strong>
                    </div>
                    <div>
                      <span className="text-slate-500">Base / PTE:</span>{" "}
                      <strong className="text-slate-200">
                        {cfg.indicador_cpv === "EDAD_LABORAL"
                          ? "PTE 15-64"
                          : cfg.indicador_cpv}{" "}
                        ({cfg.modo_pte})
                      </strong>
                    </div>
                  </div>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-slate-800/80">
                  <div className="flex items-center gap-1.5">
                    <button
                      onClick={() => handleExportarScn(est.id)}
                      disabled={ejecutandoId !== null}
                      className="px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 disabled:opacity-40 text-xs font-mono text-cyan-300 flex items-center gap-1"
                    >
                      <DownloadIcon className="w-3.5 h-3.5" />
                      <span>Exportar .scn</span>
                    </button>

                    <button
                      onClick={() => handleEliminar(est)}
                      disabled={ejecutandoId !== null}
                      className="px-2.5 py-1.5 rounded bg-rose-950/30 border border-rose-500/30 hover:bg-rose-950/60 disabled:opacity-40 text-xs text-rose-300"
                    >
                      Eliminar
                    </button>
                  </div>

                  <button
                    onClick={() => handleEjecutar(est)}
                    disabled={ejecutandoId !== null}
                    className="px-4 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-1.5 shadow"
                  >
                    <CheckCircleIcon className="w-3.5 h-3.5" />
                    <span>
                      {enEjecucion
                        ? "Preparando datos..."
                        : "Ejecutar estudio"}
                    </span>
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}