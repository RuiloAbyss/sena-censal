import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Sidebar, { VistaMenu } from "./components/Sidebar";
import GeoHeader, { AlcanceGeo } from "./components/GeoHeader";
import CpvModule from "./components/CpvModule";
import SaicModule from "./components/SaicModule";
import QueueHud from "./components/QueueHud";
import { EntidadGeo, CatalogoGeoItem, DestinoGeo, MetadatosCPV, MetadatosSAIC, EstadoHUD, RangoEdadMeta } from "./types";

export default function App() {
  const [vistaActiva, setVistaActiva] = useState<VistaMenu>("DESCARGAR");
  const [fuenteActiva, setFuenteActiva] = useState<"CPV"|"SAIC">("CPV");
  const [tokenInegi, setTokenInegi] = useState("DEMO");
  const [alcance, setAlcance] = useState<AlcanceGeo>("MUNICIPAL");
  const [entidades, setEntidades] = useState<EntidadGeo[]>([]);
  const [cveEntActual, setCveEntActual] = useState("");
  const [municipios, setMunicipios] = useState<CatalogoGeoItem[]>([]);
  const [todosLosMunicipios, setTodosLosMunicipios] = useState(true);
  const [municipiosSeleccionados, setMunicipiosSeleccionados] = useState<string[]>([]);
  const [metaCpv, setMetaCpv] = useState<MetadatosCPV | null>(null);
  const [periodosCpv, setPeriodosCpv] = useState<number[]>([]);
  const [rangosCpv, setRangosCpv] = useState<string[]>([]);
  const [metaSaic, setMetaSaic] = useState<MetadatosSAIC | null>(null);
  const [periodosSaic, setPeriodosSaic] = useState<number[]>([]);
  const [actividadesSaic, setActividadesSaic] = useState<Record<string, any>>({ "311": { codigo: "311", descripcion: "Ind", nivel: 3 } });
  const [hudAbierto, setHudAbierto] = useState(true);
  const [estadoHud, setEstadoHud] = useState<EstadoHUD>({ tareas: [], resumen_bd: { total_cpv: 0, total_saic: 0, confidenciales_saic: 0, municipios_indexados: 0, catalogo_geo_total: 0 } });

  useEffect(() => {
    invoke<EntidadGeo[]>("sincronizar_entidades_geo").then(e => { setEntidades(e); if(e.length>0) setCveEntActual(e[0].cve_ent); }).catch(console.error);
    invoke<MetadatosCPV>("cargar_metadatos_cpv", { token: "DEMO" }).then(m => { setMetaCpv(m); setPeriodosCpv(m.periodos_censales); }).catch(console.error);
    invoke<MetadatosSAIC>("cargar_metadatos_saic", { token: "DEMO" }).then(m => { setMetaSaic(m); setPeriodosSaic(m.periodos_censales); }).catch(console.error);
    invoke<EstadoHUD>("obtener_estado_hud").then(setEstadoHud).catch(console.error);
    const u = listen<EstadoHUD>("hud:queue_update", e => setEstadoHud(e.payload));
    return () => { u.then(f => f()); };
  }, []);

  useEffect(() => {
    if(!cveEntActual) return;
    invoke<CatalogoGeoItem[]>("cargar_municipios_geo", { cveEnt: cveEntActual }).then(m => { setMunicipios(m); if(m.length>0) setMunicipiosSeleccionados([m[0].cve_mun]); }).catch(console.error);
  }, [cveEntActual]);

  const destinosResueltos: DestinoGeo[] = useMemo(() => {
    if (alcance === "NACIONAL_UNICO") return [{ cve_ent: "00", cve_mun: "000", nombre_geo: "Nacional" }];
    if (alcance === "TODOS_ESTADOS") return entidades.map(e => ({ cve_ent: e.cve_ent, cve_mun: "000", nombre_geo: e.nombre }));
    if (alcance === "ESTATAL") return [{ cve_ent: cveEntActual, cve_mun: "000", nombre_geo: cveEntActual }];
    const lm = todosLosMunicipios ? municipios : municipios.filter(m => municipiosSeleccionados.includes(m.cve_mun));
    return lm.map(m => ({ cve_ent: m.cve_ent, cve_mun: m.cve_mun, nombre_geo: m.nombre }));
  }, [alcance, entidades, cveEntActual, municipios, todosLosMunicipios, municipiosSeleccionados]);

  return (
    <div className="flex h-screen w-screen bg-[#070A10] overflow-hidden font-sans">
      <Sidebar vistaActiva={vistaActiva} setVistaActiva={setVistaActiva} resumenBd={estadoHud.resumen_bd} />
      <main className="flex-1 flex flex-col h-full relative">
        <GeoHeader alcance={alcance} setAlcance={setAlcance} entidades={entidades} cveEntActual={cveEntActual} setCveEntActual={setCveEntActual} municipios={municipios} todosLosMunicipios={todosLosMunicipios} setTodosLosMunicipios={setTodosLosMunicipios} municipiosSeleccionados={municipiosSeleccionados} setMunicipiosSeleccionados={setMunicipiosSeleccionados} tokenInegi={tokenInegi} setTokenInegi={setTokenInegi} destinosResueltos={destinosResueltos} />
        <div className="flex-1 p-6 pb-40 overflow-y-auto">
          {vistaActiva === "DESCARGAR" ? (
            <div className="space-y-4">
              <div className="flex gap-2">
                <button onClick={() => setFuenteActiva("CPV")} className={`px-4 py-2 rounded text-xs ${fuenteActiva === "CPV" ? "bg-blue-600 text-white" : "bg-slate-800 text-slate-400"}`}>CPV</button>
                <button onClick={() => setFuenteActiva("SAIC")} className={`px-4 py-2 rounded text-xs ${fuenteActiva === "SAIC" ? "bg-emerald-600 text-white" : "bg-slate-800 text-slate-400"}`}>SAIC</button>
              </div>
              {fuenteActiva === "CPV" ? (
                <CpvModule metadatos={metaCpv} periodosSeleccionados={periodosCpv} setPeriodosSeleccionados={setPeriodosCpv} rangosSeleccionados={rangosCpv} setRangosSeleccionados={setRangosCpv} destinos={destinosResueltos} onEncolarDescarga={(rangosMeta: RangoEdadMeta[]) => invoke("encolar_descarga_cpv", { solicitud: { destinos: destinosResueltos, periodos: periodosCpv, rangos_edad: rangosMeta, token: tokenInegi } })} />
              ) : (
                <SaicModule metadatos={metaSaic} periodosSeleccionados={periodosSaic} setPeriodosSeleccionados={setPeriodosSaic} actividadesSeleccionadas={actividadesSaic} setActividadesSeleccionadas={setActividadesSaic} destinos={destinosResueltos} onEncolarDescarga={() => invoke("encolar_descarga_saic", { solicitud: { destinos: destinosResueltos, periodos: periodosSaic, actividades: Object.values(actividadesSaic), token: tokenInegi } })} />
              )}
            </div>
          ) : (<div className="text-white text-center mt-10">Módulo en construcción</div>)}
        </div>
        <QueueHud abierto={hudAbierto} setAbierto={setHudAbierto} tareas={estadoHud.tareas} onLimpiarCompletadas={() => invoke("limpiar_colas_completadas")} />
      </main>
    </div>
  );
}