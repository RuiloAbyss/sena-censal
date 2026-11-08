import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Sidebar, { VistaMenu } from "./components/Sidebar";
import GeoHeader, { AlcanceGeo } from "./components/GeoHeader";
import CpvModule from "./components/CpvModule";
import SaicModule from "./components/SaicModule";
import QueryBuilderModule from "./components/QueryBuilderModule";
import QueueHud from "./components/QueueHud";
import { DestinoGeo, EntidadGeo, EstadoHUD, MunicipioGeo } from "./types";
import { DownloadIcon } from "./components/Icons";

export default function App() {
  const [vistaActiva, setVistaActiva] = useState<VistaMenu>("DESCARGAR");
  const [fuenteActiva, setFuenteActiva] = useState<"CPV" | "SAIC">("CPV");

  const [entidades, setEntidades] = useState<EntidadGeo[]>([]);
  const [cveEntActual, setCveEntActual] = useState("");
  const [municipios, setMunicipios] = useState<MunicipioGeo[]>([]);
  const [alcance, setAlcance] = useState<AlcanceGeo>("MUNICIPAL");
  const [todosLosMunicipios, setTodosLosMunicipios] = useState(false);
  const [municipiosSeleccionados, setMunicipiosSeleccionados] = useState<string[]>([]);

  const [hudAbierto, setHudAbierto] = useState(true);
  const [estadoHud, setEstadoHud] = useState<EstadoHUD>({
    tareas: [],
    resumen_bd: {
      entidades_guardadas: 0,
      municipios_guardados: 0,
      registros_cpv: 0,
      registros_saic: 0,
      confidenciales_saic: 0,
    },
    descargas: {
      llaves_cpv: [],
      llaves_saic: [],
    },
  });

  // Conjuntos O(1) para verificar exactamente "cvegeo|id|periodo"
  const setLlavesCpv = useMemo(
    () => new Set(estadoHud.descargas.llaves_cpv),
    [estadoHud.descargas.llaves_cpv]
  );
  const setLlavesSaic = useMemo(
    () => new Set(estadoHud.descargas.llaves_saic),
    [estadoHud.descargas.llaves_saic]
  );

  async function cargarEntidadesDesdeSQLite() {
    try {
      const lista = await invoke<EntidadGeo[]>("obtener_entidades_locales");
      setEntidades(lista);
      if (lista.length > 0 && !cveEntActual) {
        setCveEntActual(lista[0].cve_ent);
      }
    } catch (e) {
      console.error(e);
    }
  }

  useEffect(() => {
    cargarEntidadesDesdeSQLite();
    invoke<EstadoHUD>("obtener_estado_hud").then(setEstadoHud).catch(console.error);

    const unlistenHud = listen<EstadoHUD>("hud:queue_update", (e) => {
      setEstadoHud(e.payload);
    });

    const unlistenGeo = listen("geo:catalog_ready", () => {
      cargarEntidadesDesdeSQLite();
    });

    return () => {
      unlistenHud.then((f) => f());
      unlistenGeo.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (!cveEntActual) return;
    invoke<MunicipioGeo[]>("obtener_municipios_locales", { cveEnt: cveEntActual })
      .then((lista) => {
        setMunicipios(lista);
        if (lista.length > 0) {
          setMunicipiosSeleccionados([lista[0].cvegeo]);
        }
      })
      .catch(console.error);
  }, [cveEntActual]);

  async function handleDescargarCatalogoGeoInegi() {
    setHudAbierto(true);
    await invoke("sincronizar_catalogo_geo_inegi");
  }

  const destinosResueltos: DestinoGeo[] = useMemo(() => {
    if (alcance === "NACIONAL_UNICO") {
      return [
        { cvegeo: "00", cve_ent: "00", cve_mun: "000", nomgeo: "Estados Unidos Mexicanos (00)" },
      ];
    }
    if (alcance === "TODOS_ESTADOS") {
      return entidades.map((e) => ({
        cvegeo: e.cve_ent,
        cve_ent: e.cve_ent,
        cve_mun: "000",
        nomgeo: e.nomgeo,
      }));
    }
    const entObj = entidades.find((e) => e.cve_ent === cveEntActual);
    if (alcance === "ESTATAL") {
      return entObj
        ? [
            {
              cvegeo: entObj.cve_ent,
              cve_ent: entObj.cve_ent,
              cve_mun: "000",
              nomgeo: entObj.nomgeo,
            },
          ]
        : [];
    }
    const muns = todosLosMunicipios
      ? municipios
      : municipios.filter((m) => municipiosSeleccionados.includes(m.cvegeo));

    return muns.map((m) => ({
      cvegeo: m.cvegeo,
      cve_ent: m.cve_ent,
      cve_mun: m.cve_mun,
      nomgeo: m.nomgeo,
    }));
  }, [alcance, entidades, cveEntActual, municipios, todosLosMunicipios, municipiosSeleccionados]);

  const catalogoGeoVacio = entidades.length === 0;

  return (
    <div className="flex h-screen w-screen bg-[#070A10] text-slate-100 overflow-hidden font-sans">
      <Sidebar
        vistaActiva={vistaActiva}
        setVistaActiva={setVistaActiva}
        resumenBd={estadoHud.resumen_bd}
        onResincronizarGeo={handleDescargarCatalogoGeoInegi}
      />

      <main className="flex-1 flex flex-col h-full overflow-hidden relative">
        {!catalogoGeoVacio && (
          <GeoHeader
            alcance={alcance}
            setAlcance={setAlcance}
            entidades={entidades}
            cveEntActual={cveEntActual}
            setCveEntActual={setCveEntActual}
            municipios={municipios}
            todosLosMunicipios={todosLosMunicipios}
            setTodosLosMunicipios={setTodosLosMunicipios}
            municipiosSeleccionados={municipiosSeleccionados}
            setMunicipiosSeleccionados={setMunicipiosSeleccionados}
            destinosResueltos={destinosResueltos}
            setLlavesActivas={fuenteActiva === "CPV" ? setLlavesCpv : setLlavesSaic}
          />
        )}

        <div className="flex-1 overflow-y-auto p-6 pb-56">
          {catalogoGeoVacio ? (
            <div className="max-w-2xl mx-auto mt-16 bg-[#111726] border border-slate-800 rounded-xl p-8 text-center space-y-5 shadow-2xl">
              <span className="px-3 py-1 rounded-full text-xs font-mono font-bold bg-amber-500/15 text-amber-300 border border-amber-500/30">
                Base de Datos Geográfica Vacía (Primera Ejecución)
              </span>
              <h2 className="text-xl font-bold text-white">
                Inicialización del Marco Geoestadístico Nacional (INEGI)
              </h2>
              <p className="text-xs text-slate-300 leading-relaxed">
                Descarga las 32 Entidades Federativas y todos los Municipios de México hacia tu base de datos local SQLite.
              </p>

              <button
                onClick={handleDescargarCatalogoGeoInegi}
                className="inline-flex items-center gap-2 px-6 py-3 bg-blue-600 hover:bg-blue-500 text-white font-semibold rounded-lg text-sm shadow-lg transition"
              >
                <DownloadIcon className="w-4 h-4" />
                <span>Descargar Catálogo Oficial de Estados y Municipios (INEGI)</span>
              </button>
            </div>
          ) : vistaActiva === "DESCARGAR" ? (
            <div className="max-w-6xl mx-auto space-y-5">
              <div className="flex items-center justify-between border-b border-slate-800 pb-3">
                <div>
                  <h2 className="text-base font-bold text-white">
                    1. Descargar Datos (Extracción Directa INEGI → SQLite)
                  </h2>
                  <p className="text-xs text-slate-400">
                    La verificación circular verde se calcula específicamente para los municipios o estados activos en tu filtro superior.
                  </p>
                </div>

                <div className="flex bg-[#111726] p-1 rounded-lg border border-slate-800">
                  <button
                    onClick={() => setFuenteActiva("CPV")}
                    className={`px-4 py-1.5 rounded text-xs font-semibold transition ${
                      fuenteActiva === "CPV"
                        ? "bg-blue-600 text-white"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    1. Censo de Población (CPV)
                  </button>
                  <button
                    onClick={() => setFuenteActiva("SAIC")}
                    className={`px-4 py-1.5 rounded text-xs font-semibold transition ${
                      fuenteActiva === "SAIC"
                        ? "bg-emerald-600 text-white"
                        : "text-slate-400 hover:text-slate-200"
                    }`}
                  >
                    2. Actividad Económica (SAIC)
                  </button>
                </div>
              </div>

              {fuenteActiva === "CPV" ? (
                <CpvModule
                  destinos={destinosResueltos}
                  setLlavesCpv={setLlavesCpv}
                  onAbrirHud={() => setHudAbierto(true)}
                />
              ) : (
                <SaicModule
                  destinos={destinosResueltos}
                  setLlavesSaic={setLlavesSaic}
                  onAbrirHud={() => setHudAbierto(true)}
                />
              )}
            </div>
          ) : vistaActiva === "CONSULTA" ? (
            <QueryBuilderModule
              destinosActivos={destinosResueltos}
              entidades={entidades}
            />
          ) : (
            <div className="max-w-xl mx-auto mt-16 bg-[#111726] border border-slate-800 rounded-xl p-8 text-center">
              <h3 className="text-sm font-bold text-white">Módulo {vistaActiva} (Pendiente)</h3>
            </div>
          )}
        </div>

        <QueueHud
          abierto={hudAbierto}
          setAbierto={setHudAbierto}
          tareas={estadoHud.tareas}
          onLimpiarCompletadas={() => invoke("limpiar_colas_completadas")}
        />
      </main>
    </div>
  );
}