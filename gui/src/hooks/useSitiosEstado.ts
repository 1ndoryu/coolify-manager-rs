import { useCallback, useEffect, useState } from "react";
import { ejecutarComandoGui, type ModoCliente } from "../servicios/clienteCoolify";
import type { RespuestaSalud, RespuestaSitios, SitioResumen } from "../tipos";

export type EstadoOperativo = "online" | "offline" | "checking" | "unknown";

export interface EstadoSitio {
    estado: EstadoOperativo;
    statusCode: number | null;
    actualizado: string | null;
    detalle: string;
}

export interface MensajeOperacion {
    tipo: "info" | "ok" | "error";
    mensaje: string;
    detalle?: string | null;
}

const estadoInicial: EstadoSitio = {
    estado: "unknown",
    statusCode: null,
    actualizado: null,
    detalle: "Sin verificar",
};

function estadoDesdeSalud(salud: RespuestaSalud): EstadoSitio {
    return {
        estado: salud.healthy ? "online" : "offline",
        statusCode: salud.status_code,
        actualizado: new Date().toISOString(),
        detalle: salud.details[0] ?? (salud.healthy ? "Operativo" : "Revisar"),
    };
}

function estadoDesdeError(mensaje: string): EstadoSitio {
    return {
        estado: "offline",
        statusCode: null,
        actualizado: new Date().toISOString(),
        detalle: mensaje,
    };
}

async function ejecutarEnLotes<T>(items: T[], tamanoLote: number, tarea: (item: T) => Promise<void>) {
    for (let indice = 0; indice < items.length; indice += tamanoLote) {
        await Promise.allSettled(items.slice(indice, indice + tamanoLote).map(tarea));
    }
}

/* [105A-28] Sitios renderiza tras list_sites y deja health-check en lotes en segundo plano.
 * Gotcha: esperar cada SSH health secuencial hacia que "listar sitios" pareciera lento. */
export function useSitiosEstado(setModoCliente: (modo: ModoCliente) => void) {
    const [sitios, setSitios] = useState<SitioResumen[]>([]);
    const [cargandoSitios, setCargandoSitios] = useState(true);
    const [error, setError] = useState<string | null>(null);
    const [estados, setEstados] = useState<Record<string, EstadoSitio>>({});

    const refrescarEstadoSitio = useCallback(async (siteName: string, force = false) => {
        const marcar = (estado: EstadoSitio) => {
            setEstados((actual) => ({ ...actual, [siteName]: estado }));
        };
        marcar({ ...estadoInicial, estado: "checking" });
        try {
            const resultado = await ejecutarComandoGui<RespuestaSalud>("health_check", { siteName, force });
            setModoCliente(resultado.modo);
            marcar(estadoDesdeSalud(resultado.datos));
        } catch (err) {
            const mensaje = err instanceof Error ? err.message : String(err);
            marcar(estadoDesdeError(mensaje));
        }
    }, [setModoCliente]);

    const refrescarEstados = useCallback(async (lista: SitioResumen[] = sitios, force = false) => {
        await ejecutarEnLotes(lista, 3, (sitio) => refrescarEstadoSitio(sitio.name, force));
    }, [refrescarEstadoSitio, sitios]);

    const cargarSitios = useCallback(async () => {
        setCargandoSitios(true);
        setError(null);
        try {
            const resultado = await ejecutarComandoGui<RespuestaSitios>("list_sites");
            setModoCliente(resultado.modo);
            setSitios(resultado.datos.sites);
            void ejecutarEnLotes(resultado.datos.sites, 3, (sitio) => refrescarEstadoSitio(sitio.name));
        } catch (err) {
            setError(err instanceof Error ? err.message : String(err));
        } finally {
            setCargandoSitios(false);
        }
    }, [refrescarEstadoSitio, setModoCliente]);

    useEffect(() => {
        void cargarSitios();
    }, [cargarSitios]);

    useEffect(() => {
        const intervalo = window.setInterval(() => {
            void refrescarEstados();
        }, 60_000);
        return () => window.clearInterval(intervalo);
    }, [refrescarEstados]);

    return { sitios, cargandoSitios, error, estados, setError, refrescarEstadoSitio, refrescarEstados, cargarSitios };
}
