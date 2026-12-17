import { useCallback, useState } from "react";
import { ejecutarComandoGui, type ModoCliente } from "../servicios/clienteCoolify";
import type { RespuestaLogs } from "../tipos";
import type { MensajeOperacion } from "./useSitiosEstado";

function mensajeDeError(err: unknown): string {
    return err instanceof Error ? err.message : String(err);
}

export function useSitiosLogs(
    setModoCliente: (modo: ModoCliente) => void,
    registrarOperacion: (mensaje: MensajeOperacion) => void,
) {
    const [logs, setLogs] = useState<RespuestaLogs | null>(null);
    const [cargandoLogs, setCargandoLogs] = useState(false);

    const verLogs = useCallback(async (siteName: string, containerTarget: string) => {
        setCargandoLogs(true);
        setLogs(null);
        try {
            const resultado = await ejecutarComandoGui<RespuestaLogs>("view_logs", {
                siteName,
                lines: 120,
                containerTarget,
            });
            setModoCliente(resultado.modo);
            setLogs(resultado.datos);
        } catch (err) {
            registrarOperacion({
                tipo: "error",
                mensaje: `No se pudieron cargar registros de ${siteName}`,
                detalle: mensajeDeError(err),
            });
        } finally {
            setCargandoLogs(false);
        }
    }, [registrarOperacion, setModoCliente]);

    return { logs, setLogs, cargandoLogs, verLogs };
}
