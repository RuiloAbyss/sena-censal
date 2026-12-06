import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  DestinoGeo,
  EntidadGeo,
  EstadoHUD,
  MunicipioGeo,
  RegistroBancoAnalisis,
  SolicitudEjecucionEstudio,
  SolicitudGraficoEstudio,
  VistaMenu,
} from "./types";
import GraficosModule from "./components/GraficosModule";
import AnalisisModule from "./components/AnalisisModule";
import BancoAnalisisModule from "./components/BancoAnalisisModule";
import Sidebar from "./components/Sidebar";
import QueueHUD from "./components/QueueHud";
import CpvModule from "./components/CpvModule";
import SaicModule from "./components/SaicModule";
import QueryBuilderModule from "./components/QueryBuilderModule";
import ConfigModule from "./components/ConfigModule";
import { DatabaseIcon, RefreshIcon } from "./components/Icons";

export default function App() {
  const [vistaActiva, setVistaActiva] = useState<VistaMenu>("DESCARGAR");
  const [fuenteActiva, setFuenteActiva] = useState<"CPV" | "SAIC">("CPV");
  const [hudAbierto, setHudAbierto] = useState(false);
  const [panelGuardarAnalisisAbierto, setPanelGuardarAnalisisAbierto] =
    useState(false);
  const [analisisRealizado, setAnalisisRealizado] = useState(false);

  const [entidades, setEntidades] = useState<EntidadGeo[]>([]);
  const [cveEntActiva, setCveEntActiva] = useState<string>("00");
  const [municipiosEstado, setMunicipiosEstado] = useState<MunicipioGeo[]>([]);

  // Filtros municipales (usados en Consulta)
  const [todosLosMunicipios, setTodosLosMunicipios] = useState<boolean>(true);
  const [incluirTotalEstatal, setIncluirTotalEstatal] = useState<boolean>(true);
  const [municipiosManuales, setMunicipiosManuales] = useState<string[]>([]);
  const [busquedaMun, setBusquedaMun] = useState<string>("");

  const [versionDatos, setVersionDatos] = useState<number>(0);
  const [estudioPendiente, setEstudioPendiente] =
    useState<SolicitudEjecucionEstudio | null>(null);

  const [solicitudGrafico, setSolicitudGrafico] =
    useState<SolicitudGraficoEstudio | null>(null);

  useEffect(() => {
    if (vistaActiva !== "ANALISIS") {
      setPanelGuardarAnalisisAbierto(false);
      setAnalisisRealizado(false);
    }
  }, [vistaActiva]);

  function handleGraficarDesdeBanco(estudioIds: number[]) {
    setSolicitudGrafico({
      estudioIds,
      nonce: Date.now(),
    });
    setVistaActiva("GRAFICOS");
  }

  const [estadoHud, setEstadoHud] = useState<EstadoHUD>({
    tareas: [],
    resumen_bd: {
      entidades_guardadas: 0,
      municipios_guardados: 0,
      claves_scian_guardadas: 0,
      registros_cpv: 0,
      registros_saic: 0,
      confidenciales_saic: 0,
    },
    descargas: {
      llaves_cpv: [],
      llaves_saic: [],
      periodos_scian_sincronizados: [],
    },
  });

  useEffect(() => {
    cargarEntidadesLocales();
    refrescarEstadoHud();

    const unlistenHud = listen<EstadoHUD>("hud:queue_update", (ev) => {
      setEstadoHud(ev.payload);
    });
    const unlistenGeo = listen("geo:catalog_ready", () => {
      cargarEntidadesLocales();
      refrescarEstadoHud();
    });
    const unlistenData = listen("data:updated", () => {
      refrescarEstadoHud();
      setVersionDatos((v) => v + 1);
    });

    return () => {
      unlistenHud.then((f) => f());
      unlistenGeo.then((f) => f());
      unlistenData.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (cveEntActiva === "00") {
      setMunicipiosEstado([]);
      setMunicipiosManuales([]);
      return;
    }
    invoke<MunicipioGeo[]>("obtener_municipios_locales", {
      cveEnt: cveEntActiva,
    })
      .then((lista) => {
        setMunicipiosEstado(lista);
        setTodosLosMunicipios(true);
        setMunicipiosManuales(lista.map((m) => m.cvegeo));
        setBusquedaMun("");
      })
      .catch(console.error);
  }, [cveEntActiva]);

  async function cargarEntidadesLocales() {
    try {
      const lista = await invoke<EntidadGeo[]>("obtener_entidades_locales");
      setEntidades(lista);
      if (lista.length === 0) {
        setCveEntActiva("00");
        setMunicipiosEstado([]);
        setMunicipiosManuales([]);
      } else if (cveEntActiva === "00") {
        setCveEntActiva(lista[0].cve_ent);
      }
    } catch (e) {
      console.error(e);
    }
  }

  async function refrescarEstadoHud() {
    try {
      const h = await invoke<EstadoHUD>("obtener_estado_hud");
      setEstadoHud(h);
    } catch (e) {
      console.error(e);
    }
  }

  async function handleSincronizarGeo() {
    setHudAbierto(true);
    await invoke("sincronizar_catalogo_geo_inegi");
  }

  function handleEjecutarDesdeBanco(
    estudio: RegistroBancoAnalisis,
    advertencias: string[]
  ) {
    setEstudioPendiente({
      estudio,
      nonce: Date.now(),
      advertencias,
    });
    setVistaActiva("ANALISIS");
  }

  const nomEntActiva = useMemo(() => {
    if (cveEntActiva === "00") return "Total Nacional (México)";
    return (
      entidades.find((e) => e.cve_ent === cveEntActiva)?.nomgeo ||
      `Entidad ${cveEntActiva}`
    );
  }, [cveEntActiva, entidades]);

  // Destinos filtrados para la vista de Consulta
  const destinosResueltos: DestinoGeo[] = useMemo(() => {
    if (cveEntActiva === "00") {
      return [
        {
          cvegeo: "00",
          cve_ent: "00",
          cve_mun: "000",
          nomgeo: "Total Nacional (Estados Unidos Mexicanos)",
        },
      ];
    }

    const entObj = entidades.find((e) => e.cve_ent === cveEntActiva);
    const salida: DestinoGeo[] = [];

    if (incluirTotalEstatal && entObj) {
      salida.push({
        cvegeo: entObj.cve_ent,
        cve_ent: entObj.cve_ent,
        cve_mun: "000",
        nomgeo: `${entObj.nomgeo} (Total Estatal)`,
      });
    }

    if (todosLosMunicipios) {
      for (const m of municipiosEstado) {
        salida.push({
          cvegeo: m.cvegeo,
          cve_ent: m.cve_ent,
          cve_mun: m.cve_mun,
          nomgeo: m.nomgeo,
        });
      }
    } else {
      const setManual = new Set(municipiosManuales);
      for (const m of municipiosEstado) {
        if (setManual.has(m.cvegeo)) {
          salida.push({
            cvegeo: m.cvegeo,
            cve_ent: m.cve_ent,
            cve_mun: m.cve_mun,
            nomgeo: m.nomgeo,
          });
        }
      }
    }

    return salida;
  }, [
    cveEntActiva,
    entidades,
    incluirTotalEstatal,
    todosLosMunicipios,
    municipiosEstado,
    municipiosManuales,
  ]);

  const setLlavesCpv = useMemo(
    () => new Set(estadoHud.descargas.llaves_cpv),
    [estadoHud.descargas.llaves_cpv]
  );
  const setLlavesSaic = useMemo(
    () => new Set(estadoHud.descargas.llaves_saic),
    [estadoHud.descargas.llaves_saic]
  );

  const municipiosFiltradosBusqueda = useMemo(() => {
    const q = busquedaMun.trim().toLowerCase();
    if (!q) return municipiosEstado;
    return municipiosEstado.filter(
      (m) =>
        m.cvegeo.toLowerCase().includes(q) || m.nomgeo.toLowerCase().includes(q)
    );
  }, [municipiosEstado, busquedaMun]);

  function toggleMunicipioManual(cvegeo: string) {
    setMunicipiosManuales((prev) =>
      prev.includes(cvegeo)
        ? prev.filter((x) => x !== cvegeo)
        : [...prev, cvegeo]
    );
  }

  return (
    <div className="flex h-screen overflow-hidden bg-[#070A10] text-slate-100">
      <Sidebar
        vistaActiva={vistaActiva}
        onChangeVista={setVistaActiva}
        resumenBd={estadoHud.resumen_bd}
      />

      <div className="flex min-h-0 min-w-0 flex-1 flex-col">
        {/* Topbar superior */}
        <header className="h-14 border-b border-slate-800 bg-[#0B0F17] px-6 flex items-center justify-between shrink-0">
          <div className="flex items-center gap-3">
            <span className="text-xs font-mono uppercase tracking-wider px-2.5 py-1 rounded bg-emerald-500/10 text-emerald-400 border border-emerald-500/30">
              SQLite WAL Activo
            </span>
            <span className="text-xs text-slate-400">
              CPV:{" "}
              <strong className="text-white font-mono">
                {estadoHud.resumen_bd.registros_cpv.toLocaleString()}
              </strong>{" "}
              • SAIC:{" "}
              <strong className="text-white font-mono">
                {estadoHud.resumen_bd.registros_saic.toLocaleString()}
              </strong>
            </span>

            <button
              onClick={handleSincronizarGeo}
              className="px-3 py-1.5 rounded-lg border border-slate-700 bg-slate-900 hover:bg-slate-800 text-xs font-medium text-slate-200 flex items-center gap-1.5 transition"
            >
              <RefreshIcon className="w-3.5 h-3.5 text-emerald-400" />
              <span>Sincronizar Catálogo Geo INEGI</span>
            </button>

            <button
              onClick={() => setHudAbierto(!hudAbierto)}
              className="px-3 py-1.5 rounded-lg bg-emerald-600/20 border border-emerald-500/40 hover:bg-emerald-600/30 text-xs font-mono text-emerald-300 flex items-center gap-1.5 transition"
            >
              <DatabaseIcon className="w-3.5 h-3.5" />
              <span>Monitor Colas ({estadoHud.tareas.length})</span>
            </button>
          </div>

          {vistaActiva === "ANALISIS" && analisisRealizado && (
            <button
              onClick={() =>
                setPanelGuardarAnalisisAbierto((abierto) => !abierto)
              }
              aria-expanded={panelGuardarAnalisisAbierto}
              aria-controls="panel-guardar-analisis"
              className="px-3 py-1.5 rounded-lg bg-cyan-600/20 border border-cyan-500/40 hover:bg-cyan-600/30 text-xs font-medium text-cyan-200 transition"
            >
              Guardar en Banco (.scn)
            </button>
          )}
        </header>

        <main className="min-h-0 flex-1 space-y-5 overflow-y-auto p-6">
          {(vistaActiva === "DESCARGAR" || vistaActiva === "CONSULTA") && (
            <>
              <div className="bg-[#111726] border border-slate-800 rounded-lg p-4 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-4">
                  <div className="flex flex-wrap items-center gap-3 flex-1 min-w-[280px]">
                    <label className="text-xs font-bold uppercase tracking-wider text-slate-300 shrink-0">
                      {vistaActiva === "DESCARGAR"
                        ? "Entidad a Descargar:"
                        : "Ámbito Geográfico:"}
                    </label>
                    <select
                      value={cveEntActiva}
                      onChange={(e) => setCveEntActiva(e.target.value)}
                      className="bg-[#0B0F17] border border-slate-700 rounded-lg px-3 py-2 text-xs text-white font-medium min-w-[250px]"
                    >
                      <option value="00">00 - Total Nacional (México)</option>
                      {entidades.map((e) => (
                        <option key={e.cve_ent} value={e.cve_ent}>
                          {e.cve_ent} - {e.nomgeo}
                        </option>
                      ))}
                    </select>

                    {vistaActiva === "CONSULTA" && cveEntActiva !== "00" && (
                      <div className="flex flex-wrap items-center gap-4 ml-2">
                        <label className="flex items-center gap-2 text-xs text-emerald-300 font-medium cursor-pointer bg-emerald-950/30 border border-emerald-500/30 px-3 py-1.5 rounded-lg">
                          <input
                            type="checkbox"
                            checked={todosLosMunicipios}
                            onChange={(e) =>
                              setTodosLosMunicipios(e.target.checked)
                            }
                            className="cursor-pointer"
                          />
                          <span>
                            Todos los municipios ({municipiosEstado.length}{" "}
                            marcados por defecto)
                          </span>
                        </label>

                        <label className="flex items-center gap-2 text-xs text-slate-300 cursor-pointer">
                          <input
                            type="checkbox"
                            checked={incluirTotalEstatal}
                            onChange={(e) =>
                              setIncluirTotalEstatal(e.target.checked)
                            }
                            className="cursor-pointer"
                          />
                          <span>Incluir agregado estatal ({cveEntActiva})</span>
                        </label>
                      </div>
                    )}
                  </div>

                  {vistaActiva === "CONSULTA" && (
                    <div className="text-xs font-mono text-slate-400">
                      Locaciones filtradas:{" "}
                      <strong className="text-emerald-400">
                        {destinosResueltos.length}
                      </strong>
                    </div>
                  )}
                </div>

                {vistaActiva === "CONSULTA" &&
                  cveEntActiva !== "00" &&
                  !todosLosMunicipios && (
                    <div className="pt-3 border-t border-slate-800 space-y-2">
                      <div className="flex items-center justify-between gap-3">
                        <input
                          type="text"
                          value={busquedaMun}
                          onChange={(e) => setBusquedaMun(e.target.value)}
                          placeholder="Buscar municipio por nombre o clave (ej. 14039 Guadalajara)..."
                          className="flex-1 bg-[#0B0F17] border border-slate-700 rounded px-3 py-1.5 text-xs text-slate-100"
                        />
                        <button
                          onClick={() =>
                            setMunicipiosManuales(
                              municipiosEstado.map((m) => m.cvegeo)
                            )
                          }
                          className="px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-200"
                        >
                          Marcar todos
                        </button>
                        <button
                          onClick={() => setMunicipiosManuales([])}
                          className="px-2.5 py-1 rounded bg-slate-800 hover:bg-slate-700 text-[11px] text-slate-300"
                        >
                          Limpiar selección
                        </button>
                      </div>

                      <div className="max-h-40 overflow-y-auto grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-1.5 p-1 bg-[#0B0F17] rounded border border-slate-800">
                        {municipiosFiltradosBusqueda.map((m) => {
                          const sel = municipiosManuales.includes(m.cvegeo);
                          return (
                            <label
                              key={m.cvegeo}
                              className={`flex items-center gap-2 px-2.5 py-1.5 rounded text-xs cursor-pointer truncate border ${
                                sel
                                  ? "bg-emerald-950/30 border-emerald-500/40 text-white"
                                  : "border-transparent text-slate-400 hover:bg-slate-900"
                              }`}
                            >
                              <input
                                type="checkbox"
                                checked={sel}
                                onChange={() => toggleMunicipioManual(m.cvegeo)}
                              />
                              <span className="font-mono text-[10px] text-emerald-400">
                                {m.cve_mun}
                              </span>
                              <span className="truncate" title={m.nomgeo}>
                                {m.nomgeo}
                              </span>
                            </label>
                          );
                        })}
                      </div>
                    </div>
                  )}
              </div>

              {/* Pestañas de Tabla / Fuente: CPV vs SAIC */}
              <div className="flex items-center gap-2 border-b border-slate-800 pb-3">
                <button
                  onClick={() => setFuenteActiva("CPV")}
                  className={`px-4 py-2 rounded-lg text-xs font-bold transition ${
                    fuenteActiva === "CPV"
                      ? "bg-emerald-600 text-white shadow"
                      : "bg-[#111726] text-slate-400 border border-slate-800 hover:text-white"
                  }`}
                >
                  Censos de Población y Vivienda (CPV)
                </button>
                <button
                  onClick={() => setFuenteActiva("SAIC")}
                  className={`px-4 py-2 rounded-lg text-xs font-bold transition ${
                    fuenteActiva === "SAIC"
                      ? "bg-emerald-600 text-white shadow"
                      : "bg-[#111726] text-slate-400 border border-slate-800 hover:text-white"
                  }`}
                >
                  Censos Económicos (SAIC / SCIAN)
                </button>
              </div>
            </>
          )}

          {vistaActiva === "DESCARGAR" ? (
            fuenteActiva === "CPV" ? (
              <CpvModule
                cveEnt={cveEntActiva}
                nomEnt={nomEntActiva}
                setLlavesCpv={setLlavesCpv}
                onAbrirHud={() => setHudAbierto(true)}
              />
            ) : (
              <SaicModule
                cveEnt={cveEntActiva}
                nomEnt={nomEntActiva}
                setLlavesSaic={setLlavesSaic}
                onAbrirHud={() => setHudAbierto(true)}
              />
            )
          ) : vistaActiva === "CONSULTA" ? (
            <QueryBuilderModule
              fuenteActiva={fuenteActiva}
              cveEntActiva={cveEntActiva}
              destinosActivos={destinosResueltos}
              versionDatos={versionDatos}
            />
          ) : vistaActiva === "ANALISIS" ? (
            <AnalisisModule
              versionDatos={versionDatos}
              estudioPendiente={estudioPendiente}
              onEstudioConsumido={() => setEstudioPendiente(null)}
              onAbrirBanco={() => setVistaActiva("BANCO")}
              panelGuardarAbierto={panelGuardarAnalisisAbierto}
              onPanelGuardarAbiertoChange={setPanelGuardarAnalisisAbierto}
              onAnalisisRealizado={() => setAnalisisRealizado(true)}
            />
          ) : vistaActiva === "BANCO" ? (
            <BancoAnalisisModule
              entidades={entidades}
              onEjecutarEstudio={handleEjecutarDesdeBanco}
              onGraficarEstudios={handleGraficarDesdeBanco}
            />
          ) : vistaActiva === "GRAFICOS" ? (
            <GraficosModule
              solicitudInicial={solicitudGrafico}
              onSolicitudConsumida={() => setSolicitudGrafico(null)}
            />
          ) : (
            <ConfigModule />
          )}
        </main>
      </div>

      {hudAbierto && (
        <QueueHUD
          estadoHud={estadoHud}
          onClose={() => setHudAbierto(false)}
          onLimpiarCompletadas={() => invoke("limpiar_colas_completadas")}
        />
      )}
    </div>
  );
}