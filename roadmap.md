# Roadmap — coolify-manager-rs

> **Descripción:** Herramienta de gestión para sitios Coolify — CLI + MCP Server + GUI web + portal vps.nakomi.studio
> **Stack:** Rust/Axum (backend) + React/Vite/TypeScript (frontend GUI)
> **Repositorio:** github.com/1ndoryu/coolify-manager-rs (rama `main`)
> **Deploy:** Coolify — requiere aprobación explícita del operador antes de ejecutar

## Siguiente bloque

Nada en cola.

## Pendientes

- [ ] `CM-BUILD-EFIMERO` — **Despliegues rápidos de imágenes Rust/Docker usando trabajadores efímeros (Sengi Basic + GHCR como vía #1; caja SSH Clase A con `buildTransfer = laptop` como vía #2, prohibiendo `ssh -A` hacia producción).** Saca `docker build --release` fuera de la VPS 66 aprovechando `registry-login`, templates solo-imagen y `deploy-service --image <ref>:<sha12>` con rollback E11 intacto. Plan maestro y fases D0–D3 en `../sentinela/Agente/planes/plan-trabajadores-efimeros-2026-12-21.md`. Hecho cuando un sitio Rust se despliegue (autorizado por la usuaria) con imagen inmutable por SHA en `< 4 min` en caliente, cero compilación Docker en la 66 y `health` en verde.

## Bloqueos


## Planes activos


- `Agente/planes/plan-purge-docker-host-confirmacion-2026-10-20.md` — confirmación tipada en `purge-docker-host`; propuesto, espera lectura de la usuaria.
- `Agente/planes/plan-optimizacion-seguridad-vps-portable-2026-05-24.md` — optimización y seguridad portable de VPS; solo le quedan los dos E2E de reinicio real, bloqueados por ventana de la usuaria (ver «Pendiente» del plan).
