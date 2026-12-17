import { useCallback, useEffect, useState } from "react";
import { ejecutarComandoGui, type ModoCliente } from "../servicios/clienteCoolify";
import type { MetricaDespliegue, RespuestaMetricasDespliegue } from "../tipos";
import type { MensajeOperacion } from "./useSitiosEstado";

function mensajeDeError(err: unknown): string {
    return err instanceof Error ? err.message : String(err);
}

export function useSitiosMetricas(
    setModoCliente: (modo: ModoCliente) => void,
    registrarOperacion: (mensaje: MensajeOperacion) => void,
) {
    const [metricas, setMetricas] = useState<Record<string, MetricaDespliegue>>({});
    const [cargandoMetricas, setCargandoMetricas] = useState(false);

    const refrescarMetricas = useCallback(async (force = false) => {
        setCargandoMetricas(true);
        try {
            const resultado = await ejecutarComandoGui<RespuestaMetricasDespliegue>("deployment_metrics", { force });
            setModoCliente(resultado.modo);
            setMetricas(Object.fromEntries(resultado.datos.metrics.map((metrica) => [metrica.site_name, metrica])));
        } catch (err) {
            registrarOperacion({
                tipo: "error",
                mensaje: "No se pudieron actualizar CPU/RAM de los despliegues",
                detalle: mensajeDeError(err),
            });
        } finally {
            setCargandoMetricas(false);
        }
    }, [registrarOperacion, setModoCliente]);

    useEffect(() => {
        void refrescarMetricas();
        const intervalo = window.setInterval(() => {
            void refrescarMetricas();
        }, 15_000);
        return () => window.clearInterval(intervalo);
    }, [refrescarMetricas]);

    return { metricas, cargandoMetricas, refrescarMetricas };
}
