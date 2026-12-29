/* Motor pier-native (PR-011): deploy seguro fuera de contenedor (bare-metal systemd).
 *
 * Evoluciona el runtime lightweight para binarios propios sin Docker:
 * - usuario aislado `pier-<site>` (system, nologin) y directorio `data/` propio,
 * - releases inmutables `/srv/native/<site>/releases/<id>` con binario 0755,
 *   `.env` 0600 (incluye `PORT` asignado) y `release.env` 0600,
 * - unidad systemd plantilla `pier-<site>@.service` endurecida (sin privilegios,
 *   FS de solo lectura salvo `data/`, sin capabilities, namespaces restringidos),
 * - proxy TLS automatico (bloque Caddy por dominio, validado y recargado),
 * - healthcheck HTTP con reintentos contra el puerto azul/verde,
 * - zero-downtime (instancia nueva en puerto libre, swap atomico de Caddy y
 *   `current`, recien entonces se detiene la instancia anterior),
 * - rollback atomico E11 (si arranque, healthcheck o Caddy fallan, la instancia
 *   nueva se detiene y la anterior sigue sirviendo sin interrupcion).
 *
 * La logica es pura y testeable: `plan_deploy` deriva el plan verificable,
 * `build_deploy_script` genera el script bash determinista y `deploy_native_site`
 * sube el artefacto, ejecuta el script por SSH y parsea su salida.
 */

mod deploy;
mod plantillas;
mod plan;
mod tipos;
mod validacion;

#[cfg(test)]
mod tests;

pub use deploy::deploy_native_site;
pub use plantillas::build_deploy_script;
pub use plan::plan_deploy;
pub use tipos::{NativeDeployReport, NativeDeploySpec};
pub use validacion::release_id;
