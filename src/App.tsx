import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Sidebar, { VistaMenu } from "./components/Sidebar";
import GeoHeader, { AlcanceGeo } from "./components/GeoHeader";
import CpvModule from "./components/CpvModule";
import SaicModule from "./components/SaicModule";
import QueryBuilderModule from "./components/QueryBuilderModule";
import QueueHud from "./components/QueueHud";
import ConfigModule from "./components/ConfigModule";
import { DestinoGeo, EntidadGeo, EstadoHUD, MunicipioGeo } from "./types";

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
      derivaciones_scian_guardadas: 0,
      registros_cpv: 0,
      registros_saic: 0,
      confidenciales_saic: 0,
    },
    descargas: {
      llaves_cpv: [],
      llaves_saic: [],
      periodos_scian_escaneados: [],
    },
  });

  const setLlavesCpv = useMemo(() => new Set(estadoHud.descargas.llaves_cpv), [estadoHud.descargas.llaves_cpv]);
  const setLlavesSaic = useMemo(() => new Set(estadoHud.descargas.llaves_saic), [estadoHud.descargas.llaves_saic]);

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

    const unlistenHud = listen<EstadoHUD>("hud:queue_update", (e) => setEstadoHud(e.payload));
    const unlistenGeo = listen("geo:catalog_ready", () => cargarEntidadesDesdeSQLite());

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
        if (lista.length > 0) setMunicipiosSeleccionados([lista[0].cvegeo]);
      })
      .catch(console.error);
  }, [cveEntActual]);

  async function handleDescargarCatalogoGeoInegi() {
    setHudAbierto(true);
    await invoke("sincronizar_catalogo_geo_inegi");
  }

  const destinosResueltos: DestinoGeo[] = useMemo(() => {
    if (alcance === "NACIONAL_UNICO") {
      return [{ cvegeo: "00", cve_ent: "00", cve_mun: "000", nomgeo: "Total País" }];
    }
    if (alcance === "TODOS_ESTADOS") {
      return entidades.map((e) => ({
        cvegeo: e.cve_ent, cve_ent: e.cve_ent, cve_mun: "000", nomgeo: e.nomgeo,
      }));
    }
    const entObj = entidades.find((e) => e.cve_ent === cveEntActual);
    if (alcance === "ESTATAL") {
      return entObj ? [{ cvegeo: entObj.cve_ent, cve_ent: entObj.cve_ent, cve_mun: "000", nomgeo: entObj.nomgeo }] : [];
    }
    const muns = todosLosMunicipios ? municipios : municipios.filter((m) => municipiosSeleccionados.includes(m.cvegeo));
    return muns.map((m) => ({ cvegeo: m.cvegeo, cve_ent: m.cve_ent, cve_mun: m.cve_mun, nomgeo: m.nomgeo }));
  }, [alcance, entidades, cveEntActual, municipios, todosLosMunicipios, municipiosSeleccionados]);

  const catalogoGeoVacio = entidades.length === 0;

  return (
    <div className="flex h-screen w-screen bg-[#F8FAFC] text-slate-900 font-sans overflow-hidden">
      <Sidebar 
        vistaActiva={vistaActiva} 
        setVistaActiva={setVistaActiva} 
        resumenBd={estadoHud.resumen_bd} 
        onResincronizarGeo={handleDescargarCatalogoGeoInegi} 
      />

      <main className="flex-1 flex flex-col h-full overflow-hidden bg-white shadow-[-10px_0_15px_-10px_rgba(0,0,0,0.05)] z-10">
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

        <div className="flex-1 overflow-y-auto px-8 py-6 pb-48 text-sm">
          {catalogoGeoVacio ? (
            <div className="max-w-xl mx-auto mt-20 text-center">
              <h2 className="text-2xl font-bold text-slate-800 mb-2">Base de Datos Geográfica</h2>
              <p className="text-slate-600 mb-6">
                Descarga el marco geoestadístico del INEGI para inicializar el sistema.
              </p>
              <button
                onClick={handleDescargarCatalogoGeoInegi}
                className="px-6 py-3 bg-blue-600 hover:bg-blue-700 text-white rounded shadow transition"
              >
                Descargar Catálogo Oficial
              </button>
            </div>
          ) : vistaActiva === "DESCARGAR" ? (
            <div className="max-w-6xl mx-auto space-y-6">
              <div className="flex justify-between items-center pb-4 border-b border-slate-200">
                <h2 className="text-lg font-bold text-slate-800">1. Extracción Directa INEGI</h2>
                <div className="flex bg-slate-100 p-1 rounded border border-slate-200">
                  <button
                    onClick={() => setFuenteActiva("CPV")}
                    className={`px-4 py-1.5 rounded text-sm font-medium transition ${
                      fuenteActiva === "CPV" ? "bg-white shadow text-blue-600" : "text-slate-600"
                    }`}
                  >
                    CPV Demografía
                  </button>
                  <button
                    onClick={() => setFuenteActiva("SAIC")}
                    className={`px-4 py-1.5 rounded text-sm font-medium transition ${
                      fuenteActiva === "SAIC" ? "bg-white shadow text-emerald-600" : "text-slate-600"
                    }`}
                  >
                    SAIC Economía
                  </button>
                </div>
              </div>

              {fuenteActiva === "CPV" ? (
                <CpvModule destinos={destinosResueltos} setLlavesCpv={setLlavesCpv} onAbrirHud={() => setHudAbierto(true)} />
              ) : (
                <SaicModule destinos={destinosResueltos} setLlavesSaic={setLlavesSaic} onAbrirHud={() => setHudAbierto(true)} />
              )}
            </div>
          ) : vistaActiva === "CONSULTA" ? (
            <QueryBuilderModule destinosActivos={destinosResueltos} entidades={entidades} />
          ) : vistaActiva === "CONFIGURACION" ? (
            <ConfigModule />
          ) : (
            <div className="max-w-xl mx-auto mt-20 text-center text-slate-500">
              Módulo en Desarrollo
            </div>
          )}
        </div>
      </main>

      <QueueHud
        abierto={hudAbierto}
        setAbierto={setHudAbierto}
        tareas={estadoHud.tareas}
        onLimpiarCompletadas={() => invoke("limpiar_colas_completadas")}
      />
    </div>
  );
}