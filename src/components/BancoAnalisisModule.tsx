import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { EntidadGeo, RegistroBancoAnalisis } from "../types";
import { CheckCircleIcon, DownloadIcon, RefreshIcon } from "./Icons";

interface Props {
  entidades: EntidadGeo[];
  onEjecutarEstudio: (
    estudio: RegistroBancoAnalisis,
    advertencias: string[]
  ) => void;
  onGraficarEstudios: (estudioIds: number[]) => void;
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

const PERIODOS_SAIC = [2004, 2009, 2014, 2019, 2024];
const AUTOR_SIN_REGISTRO = "sin autor";

export default function BancoAnalisisModule({
  entidades,
  onEjecutarEstudio,
  onGraficarEstudios,
}: Props) {
  const [estudios, setEstudios] = useState<RegistroBancoAnalisis[]>([]);
  const [cargando, setCargando] = useState(false);
  const [busqueda, setBusqueda] = useState("");
  const [areaGeograficaFiltro, setAreaGeograficaFiltro] = useState("");
  const [autorFiltro, setAutorFiltro] = useState("");
  const [periodoFiltro, setPeriodoFiltro] = useState("");
  const [fechaDesde, setFechaDesde] = useState("");
  const [fechaHasta, setFechaHasta] = useState("");
  const [errorMsg, setErrorMsg] = useState("");
  const [infoMsg, setInfoMsg] = useState("");
  const [ultimaExportacion, setUltimaExportacion] =
    useState<RespuestaExportacionSCN | null>(null);

  const [ejecutandoId, setEjecutandoId] = useState<number | null>(null);
  const [forzarRedescarga, setForzarRedescarga] = useState(false);
  const [progresoPrep, setProgresoPrep] =
    useState<ProgresoPreparacionBanco | null>(null);

  // Estado para replicar en otro periodo
  const [replicandoId, setReplicandoId] = useState<number | null>(null);
  const [periodoReplica, setPeriodoReplica] = useState<number>(2019);
  const [nombreReplica, setNombreReplica] = useState<string>("");
  const [creandoReplica, setCreandoReplica] = useState(false);

  // Estado para vincular manualmente con otro estudio
  const [vinculandoId, setVinculandoId] = useState<number | null>(null);
  const [destinoVinculoId, setDestinoVinculoId] = useState<string>("");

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

  // Mapa de series: serie_id -> lista ordenada por periodo económico
  const seriesMapa = useMemo(() => {
    const mapa = new Map<string, RegistroBancoAnalisis[]>();
    for (const est of estudios) {
      if (!est.serie_id) continue;
      const arr = mapa.get(est.serie_id) || [];
      arr.push(est);
      mapa.set(est.serie_id, arr);
    }
    for (const arr of mapa.values()) {
      arr.sort(
        (a, b) =>
          a.configuracion.periodo_economico - b.configuracion.periodo_economico
      );
    }
    return mapa;
  }, [estudios]);

  const areasGeograficas = useMemo(
    () =>
      Array.from(
        new Set(estudios.flatMap((estudio) => estudio.entidades_requeridas))
      ).sort(),
    [estudios]
  );
  const periodosDisponibles = useMemo(
    () =>
      Array.from(
        new Set(
          estudios.map((estudio) => estudio.configuracion.periodo_economico)
        )
      ).sort((a, b) => b - a),
    [estudios]
  );
  const nombresEstado = useMemo(
    () =>
      new Map(
        entidades.map((entidad) => [entidad.cve_ent, entidad.nomgeo] as const)
      ),
    [entidades]
  );
  const autoresDisponibles = useMemo(
    () =>
      Array.from(
        new Set(
          estudios
            .map((estudio) => estudio.autor.trim())
            .filter((autor) => autor.length > 0)
        )
      ).sort((a, b) => a.localeCompare(b, "es")),
    [estudios]
  );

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
        `Estudio "${importado.nombre}" importado correctamente desde ${file.name}.`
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

  function abrirPanelReplica(est: RegistroBancoAnalisis) {
    setVinculandoId(null);
    if (replicandoId === est.id) {
      setReplicandoId(null);
      return;
    }
    const usadosEnSerie = new Set(
      est.serie_id
        ? (seriesMapa.get(est.serie_id) || []).map(
            (x) => x.configuracion.periodo_economico
          )
        : [est.configuracion.periodo_economico]
    );
    const sugerido =
      PERIODOS_SAIC.find((p) => !usadosEnSerie.has(p)) ||
      (est.configuracion.periodo_economico === 2024 ? 2004 : 2024);

    setReplicandoId(est.id);
    setPeriodoReplica(sugerido);
    setNombreReplica("");
  }

  async function handleConfirmarReplica(est: RegistroBancoAnalisis) {
    setErrorMsg("");
    setInfoMsg("");
    setCreandoReplica(true);
    try {
      const nuevo = await invoke<RegistroBancoAnalisis>(
        "replicar_banco_analisis_periodo",
        {
          solicitud: {
            id_origen: est.id,
            nuevo_periodo_economico: periodoReplica,
            nuevo_nombre: nombreReplica.trim() || null,
          },
        }
      );
      setInfoMsg(
        `Versión "${nuevo.nombre}" creada para CE ${periodoReplica} y vinculada en la serie ${nuevo.serie_id}.`
      );
      setReplicandoId(null);
      setNombreReplica("");
      await cargarEstudios();
    } catch (e) {
      setErrorMsg(String(e));
    } finally {
      setCreandoReplica(false);
    }
  }

  async function handleVincularEstudio(idOrigen: number, idDestino: number | null) {
    setErrorMsg("");
    setInfoMsg("");
    try {
      const sid = await invoke<string>("vincular_estudios_banco", {
        idEstudio: idOrigen,
        idDestino,
      });
      setInfoMsg(
        sid
          ? `Estudio vinculado correctamente en la serie ${sid}.`
          : "Estudio desvinculado de su serie temporal."
      );
      setVinculandoId(null);
      setDestinoVinculoId("");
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
    if (
      q &&
      !(
        e.nombre.toLowerCase().includes(q) ||
        e.autor.toLowerCase().includes(q) ||
        e.descripcion.toLowerCase().includes(q) ||
        e.serie_id.toLowerCase().includes(q) ||
        e.configuracion.codigos_scian.some((c) => c.toLowerCase().includes(q))
      )
    ) {
      return false;
    }

    if (
      areaGeograficaFiltro &&
      !e.entidades_requeridas.includes(areaGeograficaFiltro)
    ) {
      return false;
    }
    const autorBusqueda = autorFiltro.trim().toLowerCase();
    if (autorBusqueda === AUTOR_SIN_REGISTRO) {
      if (e.autor.trim().length > 0) return false;
    } else if (
      autorBusqueda &&
      !e.autor.toLowerCase().includes(autorBusqueda)
    ) {
      return false;
    }
    if (
      periodoFiltro &&
      e.configuracion.periodo_economico !== Number(periodoFiltro)
    ) {
      return false;
    }

    const fechaCreacion = e.creado_en.slice(0, 10);
    if (
      (fechaDesde || fechaHasta) &&
      !/^\d{4}-\d{2}-\d{2}$/.test(fechaCreacion)
    ) {
      return false;
    }
    if (fechaDesde && fechaCreacion < fechaDesde) return false;
    if (fechaHasta && fechaCreacion > fechaHasta) return false;

    return true;
  });

  return (
    <div className="space-y-5">
      <div className="bg-[#111726] border border-slate-800 rounded-lg p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-800 pb-4">
          <div>
            <h2 className="text-sm font-bold text-white">
              Banco de Análisis Científicos (.scn) y Series Multi-Periodo
            </h2>
            <p className="text-xs text-slate-400 mt-0.5">
              Guarda, replica en otros censos económicos, vincula series
              longitudinales y comparte archivos <code>.scn</code>. Al ejecutar,
              se descargan automáticamente los datos faltantes.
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

        <div className="space-y-2">
          <div className="flex flex-wrap items-end gap-2">
            <input
              type="text"
              value={busqueda}
              onChange={(e) => setBusqueda(e.target.value)}
              placeholder="Buscar por nombre, autor, serie, descripción o SCIAN..."
              aria-label="Buscar estudios por nombre, autor, descripción, serie o clave SCIAN"
              className="h-9 min-w-[220px] max-w-xs flex-[1_1_260px] rounded-lg border border-slate-700 bg-[#0B0F17] px-3 text-xs text-white"
            />

            <select
              value={areaGeograficaFiltro}
              onChange={(e) => setAreaGeograficaFiltro(e.target.value)}
              aria-label="Filtrar por estado incluido"
              className="h-9 w-40 rounded-lg border border-slate-700 bg-[#0B0F17] px-2.5 text-xs text-white"
            >
              <option value="">Todos los estados</option>
              {areasGeograficas.map((area) => (
                <option key={area} value={area}>
                  {area === "00"
                    ? "Nacional"
                    : nombresEstado.get(area) ?? "Estado no disponible"}
                </option>
              ))}
            </select>

            <input
              type="text"
              value={autorFiltro}
              onChange={(e) => setAutorFiltro(e.target.value)}
              list="autores-estudios-banco"
              placeholder="Autor..."
              aria-label="Filtrar por autor"
              className="h-9 w-48 rounded-lg border border-slate-700 bg-[#0B0F17] px-2.5 text-xs text-white"
            />
            <datalist id="autores-estudios-banco">
              {autoresDisponibles.map((autor) => (
                <option key={autor} value={autor} />
              ))}
              {estudios.some((estudio) => !estudio.autor.trim()) && (
                <option value="Sin autor" />
              )}
            </datalist>

            <select
              value={periodoFiltro}
              onChange={(e) => setPeriodoFiltro(e.target.value)}
              aria-label="Filtrar por periodo económico"
              title="Filtrar por periodo económico"
              className="h-9 w-28 rounded-lg border border-slate-700 bg-[#0B0F17] px-2.5 text-xs text-white"
            >
              <option value="">Todos</option>
              {periodosDisponibles.map((periodo) => (
                <option key={periodo} value={periodo}>
                  CE {periodo}
                </option>
              ))}
            </select>

            <label className="flex h-9 w-48 items-center gap-2 rounded-lg border border-slate-700 bg-[#0B0F17] px-2.5">
              <span className="shrink-0 text-[11px] text-slate-400">Desde</span>
              <input
                type="date"
                value={fechaDesde}
                max={fechaHasta || undefined}
                onChange={(e) => setFechaDesde(e.target.value)}
                aria-label="Fecha de creación desde"
                className="min-w-0 flex-1 bg-transparent text-[11px] text-white"
              />
            </label>

            <label className="flex h-9 w-48 items-center gap-2 rounded-lg border border-slate-700 bg-[#0B0F17] px-2.5">
              <span className="shrink-0 text-[11px] text-slate-400">Hasta</span>
              <input
                type="date"
                value={fechaHasta}
                min={fechaDesde || undefined}
                onChange={(e) => setFechaHasta(e.target.value)}
                aria-label="Fecha de creación hasta"
                className="min-w-0 flex-1 bg-transparent text-[11px] text-white"
              />
            </label>

            {(busqueda ||
              areaGeograficaFiltro ||
              autorFiltro ||
              periodoFiltro ||
              fechaDesde ||
              fechaHasta) && (
              <button
                type="button"
                onClick={() => {
                  setBusqueda("");
                  setAreaGeograficaFiltro("");
                  setAutorFiltro("");
                  setPeriodoFiltro("");
                  setFechaDesde("");
                  setFechaHasta("");
                }}
                className="h-9 rounded-lg border border-slate-700 px-2.5 text-[11px] text-cyan-300 hover:border-cyan-500/50 hover:text-cyan-200"
              >
                Limpiar
              </button>
            )}
          </div>
          <div className="flex justify-end">
            <span className="text-xs font-mono text-slate-400">
              {estudiosFiltrados.length} de {estudios.length} estudio(s)
            </span>
          </div>
        </div>
      </div>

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
            Configura un análisis en <strong>Análisis Regional</strong> y
            pulsa <strong>Guardar en Banco (.scn)</strong>, o importa un archivo{" "}
            <code>.scn</code>.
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
            const hermanos = est.serie_id
              ? seriesMapa.get(est.serie_id) || [est]
              : [est];
            const tieneSerie = hermanos.length > 1;
            const otrosEstudios = estudios.filter((o) => o.id !== est.id);

            return (
              <div
                key={est.id}
                className="bg-[#111726] border border-slate-800 hover:border-slate-700 rounded-lg p-4 flex flex-col justify-between gap-3.5 transition"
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

                    <div className="flex flex-col items-end gap-1 shrink-0">
                      <span className="px-2 py-0.5 rounded bg-emerald-500/15 border border-emerald-500/30 text-[10px] font-mono font-bold text-emerald-300">
                        CE {cfg.periodo_economico} (PTE {anioDem})
                      </span>
                      {est.serie_id && (
                        <span className="px-2 py-0.5 rounded bg-indigo-500/20 border border-indigo-400/40 text-[10px] font-mono text-indigo-200">
                          {est.serie_id} • {hermanos.length} periodo(s)
                        </span>
                      )}
                    </div>
                  </div>

                  {est.descripcion && (
                    <p className="text-xs text-slate-300 leading-relaxed">
                      {est.descripcion}
                    </p>
                  )}

                  {tieneSerie && (
                    <div className="flex flex-wrap items-center gap-1.5 text-[10px] font-mono bg-indigo-950/30 border border-indigo-500/30 rounded px-2.5 py-1.5 text-indigo-200">
                      <span className="text-indigo-300 font-bold">
                        Periodos vinculados:
                      </span>
                      {hermanos.map((h) => (
                        <span
                          key={h.id}
                          className={`px-1.5 py-0.5 rounded ${
                            h.id === est.id
                              ? "bg-indigo-500 text-white font-bold"
                              : "bg-slate-900 text-slate-300"
                          }`}
                        >
                          CE {h.configuracion.periodo_economico}
                        </span>
                      ))}
                    </div>
                  )}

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

                  {/* Panel desplegable: Replicar en otro periodo */}
                  {replicandoId === est.id && (
                    <div className="p-3 rounded-lg bg-[#0B0F17] border border-indigo-500/40 space-y-2.5">
                      <div className="flex items-center justify-between text-[11px]">
                        <span className="font-bold text-indigo-300 uppercase">
                          Replicar en otro periodo económico (vinculado)
                        </span>
                        <button
                          onClick={() => setReplicandoId(null)}
                          className="text-slate-400 hover:text-white"
                        >
                          Cancelar
                        </button>
                      </div>

                      <div className="flex flex-wrap gap-1.5">
                        {PERIODOS_SAIC.map((per) => {
                          const activo = periodoReplica === per;
                          return (
                            <button
                              key={per}
                              onClick={() => setPeriodoReplica(per)}
                              className={`px-2.5 py-1 rounded border text-xs font-mono transition ${
                                activo
                                  ? "bg-indigo-600 border-indigo-400 text-white font-bold"
                                  : "bg-[#111726] border-slate-800 text-slate-400 hover:border-slate-700"
                              }`}
                            >
                              CE {per}
                            </button>
                          );
                        })}
                      </div>

                      <div className="flex gap-2">
                        <input
                          type="text"
                          value={nombreReplica}
                          onChange={(e) => setNombreReplica(e.target.value)}
                          placeholder={`Nombre opcional (auto: ... — CE ${periodoReplica})`}
                          className="flex-1 bg-[#111726] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-white"
                        />
                        <button
                          onClick={() => handleConfirmarReplica(est)}
                          disabled={creandoReplica}
                          className="px-3 py-1.5 rounded bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 text-white text-xs font-bold shrink-0"
                        >
                          {creandoReplica ? "Creando..." : "Crear versión"}
                        </button>
                      </div>
                    </div>
                  )}

                  {/* Panel desplegable: Vincular con otro estudio existente */}
                  {vinculandoId === est.id && (
                    <div className="p-3 rounded-lg bg-[#0B0F17] border border-cyan-500/40 space-y-2">
                      <div className="flex items-center justify-between text-[11px]">
                        <span className="font-bold text-cyan-300 uppercase">
                          Relacionar con otra versión del Banco
                        </span>
                        <button
                          onClick={() => setVinculandoId(null)}
                          className="text-slate-400 hover:text-white"
                        >
                          Cancelar
                        </button>
                      </div>
                      <div className="flex flex-wrap gap-2">
                        <select
                          value={destinoVinculoId}
                          onChange={(e) => setDestinoVinculoId(e.target.value)}
                          className="flex-1 min-w-[180px] bg-[#111726] border border-slate-700 rounded px-2.5 py-1.5 text-xs text-white"
                        >
                          <option value="">
                            -- Elegir estudio para vincular --
                          </option>
                          {otrosEstudios.map((o) => (
                            <option key={o.id} value={String(o.id)}>
                              {o.nombre} (CE {o.configuracion.periodo_economico}
                              )
                            </option>
                          ))}
                        </select>
                        <button
                          onClick={() =>
                            handleVincularEstudio(
                              est.id,
                              Number(destinoVinculoId)
                            )
                          }
                          disabled={!destinoVinculoId}
                          className="px-3 py-1.5 rounded bg-cyan-600 hover:bg-cyan-500 disabled:opacity-40 text-white text-xs font-bold"
                        >
                          Vincular
                        </button>
                        {est.serie_id && (
                          <button
                            onClick={() => handleVincularEstudio(est.id, null)}
                            className="px-2.5 py-1.5 rounded bg-rose-950/40 border border-rose-500/40 text-rose-200 text-xs"
                          >
                            Desvincular
                          </button>
                        )}
                      </div>
                    </div>
                  )}
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-slate-800/80">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <button
                      onClick={() => abrirPanelReplica(est)}
                      disabled={ejecutandoId !== null}
                      className="px-2.5 py-1.5 rounded bg-indigo-600/20 border border-indigo-500/40 hover:bg-indigo-600/35 disabled:opacity-40 text-[11px] font-mono text-indigo-200"
                    >
                      Replicar periodo
                    </button>

                    {otrosEstudios.length > 0 && (
                      <button
                        onClick={() => {
                          setReplicandoId(null);
                          setVinculandoId(
                            vinculandoId === est.id ? null : est.id
                          );
                        }}
                        disabled={ejecutandoId !== null}
                        className="px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 disabled:opacity-40 text-[11px] font-mono text-slate-300"
                      >
                        Relacionar
                      </button>
                    )}

                    <button
                      onClick={() => handleExportarScn(est.id)}
                      disabled={ejecutandoId !== null}
                      className="px-2.5 py-1.5 rounded bg-slate-900 border border-slate-700 hover:bg-slate-800 disabled:opacity-40 text-[11px] font-mono text-cyan-300 flex items-center gap-1"
                    >
                      <DownloadIcon className="w-3 h-3" />
                      <span>.scn</span>
                    </button>

                    <button
                      onClick={() => handleEliminar(est)}
                      disabled={ejecutandoId !== null}
                      className="px-2 py-1.5 rounded bg-rose-950/30 border border-rose-500/30 hover:bg-rose-950/60 disabled:opacity-40 text-[11px] text-rose-300"
                    >
                      Eliminar
                    </button>
                  </div>

                  <div className="flex items-center gap-1.5">
                    <button
                      onClick={() =>
                        onGraficarEstudios(hermanos.map((h) => h.id))
                      }
                      disabled={ejecutandoId !== null}
                      className="px-3 py-1.5 rounded-lg bg-cyan-600/25 border border-cyan-500/50 hover:bg-cyan-600/40 disabled:opacity-40 text-cyan-200 text-xs font-bold"
                    >
                      {tieneSerie
                        ? `Graficar (${hermanos.length})`
                        : "Graficar"}
                    </button>

                    <button
                      onClick={() => handleEjecutar(est)}
                      disabled={ejecutandoId !== null}
                      className="px-3.5 py-1.5 rounded-lg bg-emerald-600 hover:bg-emerald-500 disabled:opacity-40 text-white text-xs font-bold flex items-center gap-1.5 shadow"
                    >
                      <CheckCircleIcon className="w-3.5 h-3.5" />
                      <span>
                        {enEjecucion ? "Preparando..." : "Ejecutar"}
                      </span>
                    </button>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}