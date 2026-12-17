import { useCallback, useEffect, useState } from "react";
import { apiLocalUrl, setAuthToken } from "../servicios/clienteCoolify";

const TIEMPO_LIMITE_MS = 10_000;

export interface EstadoAuth {
    autenticado: boolean;
    email: string | null;
    token: string | null;
    localMode: boolean;
    cargando: boolean;
    error: string | null;
}

export interface HookAuth extends EstadoAuth {
    login: (email: string, password: string) => Promise<boolean>;
    logout: () => Promise<void>;
}

let tokenEnMemoria: string | null = null;

function usarToken(token: string | null): void {
    tokenEnMemoria = token;
    setAuthToken(token);
}

function estadoBase(extra: Partial<EstadoAuth> = {}): EstadoAuth {
    return {
        autenticado: false,
        email: null,
        token: null,
        localMode: false,
        cargando: false,
        error: null,
        ...extra,
    };
}

function cabeceras(token: string | null): Record<string, string> {
    const headers: Record<string, string> = { "content-type": "application/json" };
    if (token) headers["authorization"] = `Bearer ${token}`;
    return headers;
}

interface RespuestaSesion {
    email: string;
    local_mode: boolean;
}

async function consultarSesion(token: string | null): Promise<RespuestaSesion | null> {
    const resp = await fetch(`${apiLocalUrl()}/api/auth/me`, {
        headers: cabeceras(token),
        signal: AbortSignal.timeout(TIEMPO_LIMITE_MS),
    });
    if (!resp.ok) return null;
    return await (resp.json() as Promise<RespuestaSesion>);
}

async function pedirLogin(email: string, password: string): Promise<{ token: string; email: string } | { error: string }> {
    const resp = await fetch(`${apiLocalUrl()}/api/auth/login`, {
        method: "POST",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ email, password }),
        signal: AbortSignal.timeout(TIEMPO_LIMITE_MS),
    });
    if (resp.ok) return await (resp.json() as Promise<{ token: string; email: string }>);
    const err = await (resp.json() as Promise<{ error?: string }>);
    return { error: err.error ?? "Error desconocido" };
}

export function useAuth(): HookAuth {
    const [estado, setEstado] = useState<EstadoAuth>(estadoBase({ cargando: true }));

    const verificarSesion = useCallback(async () => {
        const token = tokenEnMemoria;
        const data = await consultarSesion(token);
        if (!data) {
            usarToken(null);
            setEstado(estadoBase());
            return;
        }
        setEstado(estadoBase({ autenticado: true, email: data.email, token, localMode: data.local_mode }));
    }, []);

    useEffect(() => {
        void verificarSesion();
    }, [verificarSesion]);

    const login = useCallback(async (email: string, password: string): Promise<boolean> => {
        setEstado((actual) => ({ ...actual, cargando: true, error: null }));
        const resultado = await pedirLogin(email, password);
        if ("error" in resultado) {
            setEstado((actual) => ({ ...actual, cargando: false, error: resultado.error }));
            return false;
        }
        usarToken(resultado.token);
        setEstado(estadoBase({ autenticado: true, email: resultado.email, token: resultado.token }));
        return true;
    }, []);

    const logout = useCallback(async () => {
        const token = tokenEnMemoria;
        await fetch(`${apiLocalUrl()}/api/auth/logout`, {
            method: "POST",
            headers: cabeceras(token),
            signal: AbortSignal.timeout(TIEMPO_LIMITE_MS),
        }).catch((error: unknown) => console.warn("[auth] Error al cerrar sesión:", error));
        usarToken(null);
        setEstado(estadoBase());
    }, []);

    return { ...estado, login, logout };
}
