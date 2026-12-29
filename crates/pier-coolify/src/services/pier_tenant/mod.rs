/* Motor pier-tenant (PR-013): modelo multi-cliente / multi-tenant para hosting VPS.
 *
 * Aisla cada cliente en el mismo host con una frontera verificable:
 * - usuario y grupo Linux dedicados (`pier-t-<id>`, nologin) y arbol propio
 *   `/srv/tenants/<id>` con `data/`, `backups/` y `sites/` en 0750/0700,
 * - slice systemd `pier-t-<id>.slice` con cuotas cgroups v2 (`CPUQuota=`,
 *   `MemoryMax=`, `TasksMax=`) que los sitios del tenant referencian con
 *   `Slice=` y cuyo usuario de servicio es el del tenant,
 * - red Docker aislada `pier-t-<id>` (label `pier.tenant=<id>`),
 * - presupuesto de disco auditado por tenant (`du -sm` contra `disk_mb`),
 * - auditoria por tenant (`tenant-audit`) con sondas de acceso cruzado via `su`
 *   y verificacion de permisos, propiedad, cuotas, red y unidades: cada cruce
 *   emite `CROSSING` y la suma es la metrica S4 (objetivo `0`).
 *
 * La logica es pura y testeable: `plan_provision`/`plan_audit` derivan planes
 * verificables, `build_provision_script`/`build_audit_script` generan scripts
 * bash deterministas y `provision_tenant`/`audit_tenants` los ejecutan por SSH.
 */

mod deploy;
mod plan;
mod plantillas;
mod tipos;
mod validacion;

#[cfg(test)]
mod tests;

pub use deploy::{audit_tenants, provision_tenant};
pub use plan::{plan_audit, plan_provision};
pub use plantillas::{build_audit_script, build_provision_script, build_slice};
pub use tipos::{
    TenantAuditOutput, TenantAuditReport, TenantEstado, TenantHallazgo, TenantOutput,
    TenantProvisionReport, TenantSpec, PREFIJO_TENANT,
};
pub use validacion::{parse_audit_output, parse_tenant_output, validar_tenant_id};
