# Roadmap — coolify-manager-rs

> **Descripción:** Herramienta de gestión para sitios Coolify — CLI + MCP Server + GUI web + portal vps.nakomi.studio
> **Stack:** Rust/Axum (backend) + React/Vite/TypeScript (frontend GUI)
> **Repositorio:** github.com/1ndoryu/coolify-manager-rs (rama `main`)
> **Deploy:** Coolify — requiere aprobación explícita del operador antes de ejecutar

## Siguiente bloque

Nada en cola.

## Pendientes

- [ ] `16CA-1` — **Bajar a cero los 108 hallazgos de `sentinela check --all`.** Plan: `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` (ola 2). Bloques en orden: seguridad (22), async/red/BD (7), estructura (76), CSS (1), front (2). Hecho cuando `sentinela check --all` da 0, la compilación o el type-check pasan y las pruebas de lo tocado están en verde. · prioridad: media · urgencia: normal

## Bloqueos


## Planes activos

- `Agente/planes/plan-purge-docker-host-confirmacion-2026-10-20.md` — confirmación tipada en `purge-docker-host`; propuesto, espera lectura de la usuaria.
- `Agente/planes/plan-optimizacion-seguridad-vps-portable-2026-05-24.md` — optimización y seguridad portable de VPS; solo le quedan los dos E2E de reinicio real, bloqueados por ventana de la usuaria (ver «Pendiente» del plan).

- `../Agente/planes/plan-hallazgos-productos-2026-12-16.md` — `16CA-1` — bajar a cero los hallazgos del gate; ola 2.
