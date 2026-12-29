/* Motor pier-migrate (PR-012): migracion transaccional entre runtimes.
 *
 * Mueve un sitio de un stack origen (`coolify`, `contenedor` o `nativo`) a un
 * runtime de Pier (`compose` o `nativo`) sin cortar el servicio:
 * - inspecciona el origen (contenedor Docker o release nativa activa),
 * - verifica que el entorno del destino cubra las claves del origen,
 * - copia los datos de forma consistente (tar ordenado + sha256; `.backup` de
 *   sqlite si existe) al directorio `data/` del destino,
 * - arranca el release destino con el motor del runtime (blue-green, health,
 *   Caddy) en paralelo con el origen y comprueba que ambos responden,
 * - corta DNS/proxy y recien entonces detiene el origen,
 * - si el arranque, la verificacion paralela o el corte fallan, revierte el
 *   destino y deja el origen sirviendo (rollback inmediato).
 *
 * La logica es pura y testeable: `plan_migrate` deriva el plan verificable,
 * `build_migrate_script` genera el script bash determinista y `migrate_site`
 * lo ejecuta por SSH y parsea su salida.
 */

mod deploy;
mod plantillas;
mod plan;
mod tipos;
mod validacion;

#[cfg(test)]
mod tests;

pub use deploy::migrate_site;
pub use plantillas::build_migrate_script;
pub use plan::plan_migrate;
pub use tipos::{
    DestinoSpec, MigrateOutput, MigrateParams, MigrateReport, MigrateSpec, RuntimeDestino,
    RuntimeOrigen,
};
pub use validacion::{build_pier_toml, parse_migrate_output};
