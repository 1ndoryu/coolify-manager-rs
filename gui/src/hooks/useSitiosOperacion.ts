import { useCallback, useState } from "react";
import { ejecutarComandoGui, type ModoCliente } from "../servicios/clienteCoolify";
import type { ResultadoOperacion } from "../tipos";
import type { MensajeOperacion } from "./useSitiosEstado";

export type ComandoOperacion = "manual_backup" | "restart_site" | "redeploy_site";

interface DependenciasOperacion {
    setModoCliente: (modo: ModoCliente) => void;
    refrescarEstadoSitio: (siteName: string, force?: boolean) => Promise<void>;
    abrirBackups: (siteName: string) => Promise<void>;
}

function mensajeDeError(err: unknown): string {
    return err instanceof Error ? err.message : String(err);
}

export function useSitiosOperacion({ setModoCliente, refrescarEstadoSitio, abrirBackups }: DependenciasOperacion) {
    const [operacion, setOperacion] = useState<MensajeOperacion | null>(null);

    const registrarOperacion = useCallback((mensaje: MensajeOperacion) => {
        setOperacion(mensaje);
    }, []);

    const ejecutarOperacionSitio = useCallback(async (
        siteName: string,
        comando: ComandoOperacion,
        mensajeInicio: string,
    ) => {
        setOperacion({ tipo: "info", mensaje: mensajeInicio });
        try {
            const resultado = await ejecutarComandoGui<ResultadoOperacion>(comando, { siteName });
            setModoCliente(resultado.modo);
            setOperacion({
                tipo: resultado.datos.success ? "ok" : "error",
                mensaje: resultado.datos.message,
                detalle: resultado.datos.details,
            });
            await refrescarEstadoSitio(siteName, true);
            if (comando === "manual_backup") await abrirBackups(siteName);
        } catch (err) {
            setOperacion({
                tipo: "error",
                mensaje: `Falló la operación sobre ${siteName}`,
                detalle: mensajeDeError(err),
            });
        }
    }, [abrirBackups, refrescarEstadoSitio, setModoCliente]);

    const crearBackupManual = useCallback((siteName: string) => {
        if (!window.confirm(`Crear una copia manual de ${siteName}?`)) return;
        void ejecutarOperacionSitio(siteName, "manual_backup", `Creando copia manual de ${siteName}...`);
    }, [ejecutarOperacionSitio]);

    const reiniciarSitio = useCallback((siteName: string) => {
        if (!window.confirm(`Reiniciar ${siteName} desde Coolify?`)) return;
        void ejecutarOperacionSitio(siteName, "restart_site", `Solicitando reinicio de ${siteName}...`);
    }, [ejecutarOperacionSitio]);

    const redeploySitio = useCallback((siteName: string) => {
        if (!window.confirm(`Ejecutar redespliegue protegido de ${siteName}?`)) return;
        void ejecutarOperacionSitio(siteName, "redeploy_site", `Ejecutando redespliegue protegido de ${siteName}...`);
    }, [ejecutarOperacionSitio]);

    return { operacion, registrarOperacion, crearBackupManual, reiniciarSitio, redeploySitio };
}
