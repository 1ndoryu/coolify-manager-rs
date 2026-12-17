import { useCallback, useState } from "react";
import { ejecutarComandoGui, type ModoCliente } from "../servicios/clienteCoolify";
import type { RespuestaBackups } from "../tipos";

interface DependenciasBackups {
    setModoCliente: (modo: ModoCliente) => void;
    setError: (mensaje: string | null) => void;
}

export function useSitiosBackups({ setModoCliente, setError }: DependenciasBackups) {
    const [sitioBackupsActivo, setSitioBackupsActivo] = useState<string | null>(null);
    const [backups, setBackups] = useState<RespuestaBackups | null>(null);
    const [cargandoBackups, setCargandoBackups] = useState(false);

    const abrirBackups = useCallback(async (siteName: string) => {
        setSitioBackupsActivo(siteName);
        setCargandoBackups(true);
        try {
            const resultado = await ejecutarComandoGui<RespuestaBackups>("list_backups", { siteName });
            setModoCliente(resultado.modo);
            setBackups(resultado.datos);
        } catch (err) {
            setBackups({ site_name: siteName, backups: [] });
            setError(err instanceof Error ? err.message : String(err));
        } finally {
            setCargandoBackups(false);
        }
    }, [setError, setModoCliente]);

    return { sitioBackupsActivo, backups, cargandoBackups, abrirBackups };
}
