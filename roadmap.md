# Roadmap — Pier (ex `coolify-manager-rs`)

**Objetivo.** Transformar `coolify-manager-rs` en **Pier** (`v1.0.0`, `MIT OR Apache-2.0`) sobre **dos pilares de igual prioridad**:
1. **Motor open-source de deploy, hosting VPS y protección para agentes:** binario Rust único, rápido y determinista para desplegar **sin Coolify** (Docker Compose puro + TLS y bare-metal `systemd`) y **con Coolify** (adaptador opcional), migrar **Coolify ↔ Pier** y **Contenedor ↔ Nativo**, operar hosting VPS multi-cliente (aislamiento, hardening, auditoría, backups, DNS, failover, alertas) y servir a agentes vía CLI `--json`/`--dry-run` + MCP `pier_*`.
2. **Continuidad cero-riesgo en producción:** evolucionar en el mismo repo a crates `pier-*` conservando compatibilidad temporal `coolify-manager` y capa aislada `pier-legacy` para tus sitios vivos hasta migrarlos, eliminando la GUI y los solapes con `sentinela`.

**Decisiones fijadas (2026-12-28):**
- **Repo y transición:** evolución en el mismo repo a workspace `pier-*` (binario `pier` + alias temporal `coolify-manager`).
- **Recorte:** núcleo 100 % genérico + `pier-legacy` temporal aislada; eliminar GUI (`gui/`, `gui-api`, `auth.rs`, `src/api/`, `axum`, `tower-http`, `jsonwebtoken`, `package.json`), Minecraft, `restore-client` y solapes de `sentinela` (`scripts/cargo/`, `run-cargo.mjs`, `build-windows.mjs`, `.sentinel/`, `.quality-reports/`, `dev-web.mjs`, `schedule-backup`).
- **Runtimes y hosting v1.0:** Compose puro + TLS, bare-metal `systemd`, adaptador Coolify, migrador bidireccional, hardening VPS, auditoría, DNS Cloudflare + Contabo, backups externos (`archivar`/Drive/S3/failover), alertas SMTP, ventanas de mantenimiento y aislamiento multi-tenant.
- **Licencia y V0:** `MIT OR Apache-2.0`; V0 limpia GUI/basura/solapes/hardcodes y crea sandbox aislado sin tocar la VPS 66.

**Orden.** 1) Preparación `V0` (`PR-001`..`PR-004`) congelando línea base en [`Agente/documentacion/bucle-pier-2026-12-28.md`](Agente/documentacion/bucle-pier-2026-12-28.md). 2) **Bucle de mejora continua (`V<N>`, skill `bucle-mejora`)** rotando 6 ejes hasta umbrales `v1.0.0`.

**Reglas de medida (cero riesgo sobre producción):**
- **Invariante de producción:** ninguna vuelta, canario ni benchmark escribe, reinicia o muta la VPS 66. Toda integración corre en sandbox Linux efímero aislado.
- **Fuente única:** binario release `pier` (y compat temporal `coolify-manager`) en perfil público cero-config y en sandbox.
- **`canario-v1` (coste 0):** local determinista (`<= 45 s`, toda vuelta de código: tests tocados + perfil cero-config `--version`/`--help`/esquema `pier.toml`/`--dry-run --json`/MCP `tools/list` + `sentinela check`); sandbox efímero (`<= 120 s`, al tocar motores/host/rollback: deploy + health + 2ª corrida idempotente + fallo inyectado + rollback + limpieza).
- **`bench-v1` + `bench-competidores` (inmutable, hito cada 5–8 vueltas):** `L1..L7` (latencias), `S1..S6` (0 fugas secretos, idempotencia, rollback, aislamiento multi-tenant, peso binario/RAM, tokens JSON/MCP) y `C1..C5` frente a `Kamal`, `Dokku`, `Coolify`, `Dokploy` y `Ansible + Caddy/systemd`.
- **Presupuesto y filtro anti-hinchazón:** `<= 0,2 CU`/vuelta; solo dependencias `MIT`/`Apache-2.0`/`BSD`/`ISC`; cero UI web/Tauri; cero solapes con `sentinela`; cero mutaciones sin `--dry-run`/plan ni fuga de secretos; cero hardcodes privados en `pier-*`; cero regresiones `> 10 %` en latencia, binario o RAM sin ganancia medida.

**Bucle de trabajo (dos velocidades, `bucle-mejora` + `bucles-paralelos`).** Registro en [`Agente/documentacion/bucle-pier-2026-12-28.md`](Agente/documentacion/bucle-pier-2026-12-28.md). Cierre de código con commit en `main` y `sentinela close "coolify-manager-rs" --tarea V<N>`. WIP en `roadmap.md`/`Agente/**` no bloquea; WIP de código `< 2 h` se resuelve con `git worktree` en `C:\tmp\wt-*` o rotando de eje:
- **Vuelta corta (`V<N>`):** bloqueante de seguridad/corrupción → máx. 2 vueltas seguidas en el mismo eje → tareas accionables de `## Pendientes` por delante de §4 → balance cada 4 vueltas (núcleo operativo + producto abierto/agentes). Ficha previa de 4 líneas → 1–2 cambios + `canario-v1` → medir antes/después (revertir si degrada) → actualizar bitácora y roadmap.
- **Hito de contraste (cada 5–8 vueltas):** `bench-vK` + `C1..C5`, revisión estructural (`sentinela check --all`, dependencias/licencias/secretos, archivos `> 450` líneas), poda a `bench-v(K+1)` y actualización de umbrales `v1.0`.
- **Frente de investigación (1 vuelta cada 8 y en hitos):** solo docs en [`Agente/documentacion/investigacion/README.md`](Agente/documentacion/investigacion/README.md) (≤ 18k chars/MD, 0–3 tareas a `## Pendientes`).

**Contexto técnico.** Hoy: 1 crate Rust (`coolify-manager`, ~260 `.rs`, `russh 0.64`, `bollard 0.18`, `reqwest`, `argon2`/`secrecy`/`zeroize`, `lettre`) + GUI Tauri/Axum. Destino: workspace `pier-{core,ssh,host,compose,native,coolify,migrate,mcp,cli}` + `pier-legacy` temporal.

## Siguiente bloque

- `PR-001` — Eliminar la interfaz GUI completa y sus crates web como primer paso de preparación `V0`.

## Pendientes

- [ ] `PR-001` — **Eliminar la interfaz GUI y sus dependencias.** Borrar `gui/`, `src/gui_api.rs`, `src/auth.rs`, `src/api/`, `package.json`, `scripts/dev-web.mjs`, `GuiApi` y crates `axum`/`tower-http`/`jsonwebtoken` de `Cargo.toml`. Hecho cuando `sentinela cargo check` y tests locales pasen sin restos GUI.
  · prioridad: alta · eje: arquitectura-y-desacoplo · fase: P0-V0
- [ ] `PR-002` — **Retirar solapes con `sentinela`, basura del repo y legacy fuera de alcance.** Borrar `scripts/cargo/`, `run-cargo.mjs`, `build-windows.mjs`, `.sentinel/`, `.quality-reports/`, `clippy_out.txt`, `plans_debug.json`, `stderr.txt`, `stdout.txt`, `config/settings.json.bak-*`, `config/backups/` (752 MB fuera de sync), `templates/` duplicado, `minecraft`, `restore-client` y `schedule-backup`. Hecho con repo limpio y tests en verde.
  · prioridad: alta · eje: arquitectura-y-desacoplo · fase: P0-V0 · depende-de: PR-001
- [ ] `PR-003` — **Saneamiento open-source inicial y licencia `MIT OR Apache-2.0`.** Añadir `LICENSE-MIT` y `LICENSE-APACHE`, auditar licencias de crates, limpiar IPs/dominios personales/rutas Windows/`1ndoryu` de código y plantillas públicas, y verificar `.gitignore`. Hecho con 0 hallazgos de secretos/hardcodes y licencias compatibles.
  · prioridad: alta · eje: competencia-y-open-source · fase: P0-V0 · depende-de: PR-002
- [ ] `PR-004` — **Construir `canario-v1` aislado y congelar línea base `V0`.** Montar perfil cero-config + sandbox Linux efímero (sin tocar la VPS 66), medir `L1..L7` y `S1..S6` iniciales y registrar `V0` completa en la bitácora. Hecho con canario en `<= 45 s` (local) / `<= 120 s` (sandbox) y `V0` poblada.
  · prioridad: alta · eje: rendimiento-y-estabilidad · fase: P0-V0 · depende-de: PR-003
- [ ] `PR-005` — **Reestructurar a workspace `pier-*` con binario `pier` y compat `coolify-manager`.** Dividir el monolito (`args_01..05.rs`, `services/`) en `pier-{core,ssh,host,coolify,mcp,cli}` + `pier-legacy` opt-in, unificar duplicados de `Cargo.lock` y activar `[lints.clippy]` (`unwrap_used`/`expect_used`). Hecho con `pier` y alias temporal pasando `canario-v1`.
  · prioridad: alta · eje: arquitectura-y-desacoplo · fase: P1 · depende-de: PR-004
- [ ] `PR-006` — **Definir manifiesto `pier.toml` e inventario portable de servidores.** Esquema versionado (`runtime = compose | native | coolify`, healthcheck, secretos por referencia, volúmenes, TLS, rollback) + importador desde `settings.json`. Hecho con validador estricto y tests cero-config verdes.
  · prioridad: alta · eje: arquitectura-y-desacoplo · fase: P1 · depende-de: PR-005
- [ ] `PR-007` — **Contrato CLI para agentes: `--json`, códigos semánticos y `--dry-run`/plan.** Salida JSON compacta y determinista, códigos de salida normalizados y `plan`/`--dry-run` con diff verificable antes de mutar en todos los comandos núcleo. Hecho con tests de contrato JSON al 100 %.
  · prioridad: alta · eje: agentes-y-contratos · fase: P2 · depende-de: PR-006
- [ ] `PR-008` — **Guardrails de agentes, confirmación destructiva y redacción de secretos.** Separar lectura vs mutación planificada (`--yes`/plan-hash), exigir confirmación tipada en destructivas (absorbe `purge-docker-host`), exigir coincidencia exacta por ID en `exec` y redactar secretos (`S1 = 0`). Hecho con suite negativa en 0 fallos.
  · prioridad: alta · eje: agentes-y-contratos · fase: P2 · depende-de: PR-007
- [ ] `PR-009` — **Renovar servidor MCP a catálogo agnóstico `pier_*`.** Migrar tools `coolify_*` a `pier_*` con esquemas estrictos, lectura vs mutación planificada, recursos de estado/auditoría y respuestas compactas (`S6`). Hecho con smoke MCP automatizado en sandbox.
  · prioridad: alta · eje: agentes-y-contratos · fase: P2 · depende-de: PR-008
- [ ] `PR-010` — **Motor `pier-compose`: deploy seguro en Docker Compose puro sin Coolify.** Evolucionar `lightweight_runtime_manager` con proxy TLS automático (Caddy/Traefik), imagen OCI/build reproducible, env seguro, healthcheck, zero-downtime y rollback atómico E11. Hecho con E2E completo en sandbox.
  · prioridad: alta · eje: motores-y-migracion · fase: P3 · depende-de: PR-007
- [ ] `PR-011` — **Motor `pier-native`: deploy seguro fuera de contenedor (bare-metal `systemd`).** Provisión de usuario aislado, releases inmutables con symlink `current` atómico, unidad `systemd` endurecida, proxy TLS, healthcheck y rollback instantáneo. Hecho con E2E verde en sandbox.
  · prioridad: alta · eje: motores-y-migracion · fase: P3 · depende-de: PR-007
- [ ] `PR-012` — **Motor `pier-migrate`: migración transaccional `Coolify ↔ Pier` y `Contenedor ↔ Nativo`.** Inspección de stack origen, generación de `pier.toml` + plan diff, copia consistente de BD/archivos, arranque paralelo verificado, corte DNS y rollback inmediato. Hecho con E2E de migración íntegra en sandbox.
  · prioridad: alta · eje: motores-y-migracion · fase: P3 · depende-de: PR-010, PR-011
- [ ] `PR-013` — **Modelo multi-cliente / multi-tenant para hosting VPS.** Aislamiento por cliente (usuarios Linux dedicados, redes Docker aisladas, cuotas CPU/RAM/disco, backups segregados y auditoría por tenant). Hecho con prueba `S4 = 0` accesos cruzados entre 2 tenants en sandbox.
  · prioridad: alta · eje: seguridad-y-hosting · fase: P4 · depende-de: PR-010, PR-011
- [ ] `PR-014` — **Unificar hardening VPS, auditoría de seguridad/proyectos y mantenimiento.** Consolidar `audit*`, `harden-ssh`, `enforce-host-security`, `optimize-host`, `maintain-host`, `schedule-maintenance` y `tailscale` en `pier-host` con salida JSON y test unitario pendiente de `sample_sites_for_target`. Hecho en sandbox.
  · prioridad: media · eje: seguridad-y-hosting · fase: P4 · depende-de: PR-007
- [ ] `PR-015` — **Generalizar backups multi-destino, DNS, proveedores, failover y alertas SMTP.** Desacoplar `backup`/`restore`/`archivar` (SSH/rsync, Drive, S3), `cloudflare_api`, `contabo_api`, `failover` y `lettre` para los 3 runtimes con `sha256` y prueba de restore. Hecho con E2E en sandbox.
  · prioridad: media · eje: seguridad-y-hosting · fase: P4 · depende-de: PR-010, PR-011
- [ ] `PR-016` — **Optimizar rendimiento, concurrencia SSH/Bollard y fiabilidad ante cortes.** Perfilar `L1..L7` (multiplexación `russh`, streaming, timeouts, lock remoto `PIER_LOCK`, idempotencia `S2` y tamaño binario `S5`). Hecho con todas las metas `L1..L7` y `S2`/`S3`/`S5` en verde en `bench-v1`.
  · prioridad: media · eje: rendimiento-y-estabilidad · fase: P4 · depende-de: PR-012
- [ ] `PR-017` — **Hito de contraste y comparativa pública honesta (`C1..C5`).** Ejecutar `bench-v1` + `bench-competidores` (`Kamal`, `Dokku`, `Coolify`, `Dokploy`, `Ansible+Caddy/systemd`) y publicar `docs/comparativa.md` con metodología, hardware, ganancias y límites.
  · prioridad: media · eje: competencia-y-open-source · fase: P5 · depende-de: PR-016
- [ ] `PR-018` — **Documentación pública ES/EN, skill `pier` y CI/release multiplataforma.** Compactar `README.md` (< 18k chars), crear `README.en.md`, guía rápida, referencia CLI/MCP, `skills/pier/SKILL.md` (+ EN) y workflows `ci.yml`/`release.yml`. Hecho con CI verde en runner público.
  · prioridad: media · eje: competencia-y-open-source · fase: P5 · depende-de: PR-017
- [ ] `PR-019` — **Checklist de lanzamiento `Pier v1.0.0` y plan de retiro de `pier-legacy`.** Confirmar umbrales `v1.0` en bitácora, suite completa y `sentinela check --all`; dejar listos release `v1.0.0` y guía de migración de sitios vivos para aprobación final de la usuaria.
  · prioridad: media · eje: competencia-y-open-source · fase: P5 · depende-de: PR-018

## Bloqueos

- **E2E con reinicio real de la VPS 66** (`maintain-host --wait` y post-checks 1.2 del plan `2026-05-24`): reservado a ventana y autorización explícita de la usuaria.
- **Reescritura de historial (`Agente/`/`SG-194`), tag `v1.0.0` y migración real de sitios vivos en la 66:** reservados a autorización explícita de la usuaria.

## Planes activos

- `Agente/planes/plan-transformacion-pier-2026-12-28.md` — `PR-001`..`PR-019` — Plan maestro de transformación a **Pier v1.0** (P0..P5 con checklists y matriz de alcance).
- `Agente/planes/plan-purge-docker-host-confirmacion-2026-10-20.md` — `PR-008` — Confirmación tipada en `purge-docker-host`.
- `Agente/planes/plan-optimizacion-seguridad-vps-portable-2026-05-24.md` — `PR-014` — Optimización y seguridad portable de VPS (2 E2E en ventana de usuaria + 1 test unitario).
- Bitácora en [`Agente/documentacion/bucle-pier-2026-12-28.md`](Agente/documentacion/bucle-pier-2026-12-28.md) e investigación en [`Agente/documentacion/investigacion/README.md`](Agente/documentacion/investigacion/README.md).
