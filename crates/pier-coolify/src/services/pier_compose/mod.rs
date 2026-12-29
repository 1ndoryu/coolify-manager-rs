/* Motor pier-compose (PR-010): deploy seguro en Docker Compose puro sin Coolify.
 *
 * Evoluciona el runtime lightweight con:
 * - proxy TLS automatico (bloque Caddy por dominio, validado y recargado),
 * - imagen OCI fijada (tag distinto de `latest` o digest `@sha256:...`),
 * - entorno seguro (`.env` 0600, sin saltos de linea, valores fuera del plan),
 * - healthcheck HTTP con reintentos contra el puerto azul/verde,
 * - zero-downtime (release nuevo en puerto libre, swap atomico de Caddy y
 *   `current`, recien entonces se detiene el release anterior),
 * - rollback atomico E11 (si healthcheck o Caddy fallan, el release nuevo se
 *   detiene y el anterior sigue sirviendo sin interrupcion).
 *
 * La logica es pura y testeable: `plan_deploy` deriva el plan verificable,
 * `build_deploy_script` genera el script bash determinista y `deploy_compose_site`
 * lo ejecuta por SSH y parsea su salida.
 */

mod deploy;
pub(crate) mod plantillas;
mod plan;
mod tipos;
pub(crate) mod validacion;

#[cfg(test)]
mod tests;

pub use deploy::deploy_compose_site;
pub use plantillas::{build_deploy_script, parse_deploy_output};
pub use plan::plan_deploy;
pub use tipos::{ComposeDeployOutput, ComposeDeployReport, ComposeDeploySpec};
pub use validacion::release_id;
