import { useMemo, useState } from "react";
import type { ModoCliente } from "../servicios/clienteCoolify";
import { useSitiosBackups } from "./useSitiosBackups";
import { useSitiosEstado } from "./useSitiosEstado";
import { useSitiosLogs } from "./useSitiosLogs";
import { useSitiosMetricas } from "./useSitiosMetricas";
import { useSitiosOperacion } from "./useSitiosOperacion";

export type { EstadoOperativo, EstadoSitio, MensajeOperacion } from "./useSitiosEstado";

export function usePanelSitios() {
    const [modoCliente, setModoCliente] = useState<ModoCliente>("local");
    const [busqueda, setBusqueda] = useState("");
    const estado = useSitiosEstado(setModoCliente);
    const backups = useSitiosBackups({ setModoCliente, setError: estado.setError });
    const operacion = useSitiosOperacion({
        setModoCliente,
        refrescarEstadoSitio: estado.refrescarEstadoSitio,
        abrirBackups: backups.abrirBackups,
    });
    const logs = useSitiosLogs(setModoCliente, operacion.registrarOperacion);
    const metricas = useSitiosMetricas(setModoCliente, operacion.registrarOperacion);

    const sitiosFiltrados = useMemo(() => {
        const query = busqueda.trim().toLowerCase();
        if (!query) return estado.sitios;
        return estado.sitios.filter((sitio) => [sitio.name, sitio.domain, sitio.target, sitio.template]
            .some((value) => value.toLowerCase().includes(query)));
    }, [busqueda, estado.sitios]);

    return {
        ...estado,
        ...backups,
        ...operacion,
        ...logs,
        ...metricas,
        modoCliente,
        busqueda,
        setBusqueda,
        sitiosFiltrados,
    };
}
