/* Motor pier-tenant (PR-013): plan verificable de aprovisionamiento y auditoria.
 *
 * El aprovisionamiento tiene cuatro acciones con id estable
 * `tenant:<id>:<fase>` (usuario, directorios, slice y red). La auditoria es de
 * lectura (`mutates = false`) y recorre los tenants declarados.
 */

use super::tipos::TenantSpec;
use pier_core::contract::{Plan, PlanAction};
use pier_core::error::CoolifyError;

fn accion(
    spec: &TenantSpec,
    target_name: &str,
    fase: &str,
    kind: &str,
    description: String,
    mutates: bool,
) -> PlanAction {
    PlanAction {
        id: format!("tenant:{}:{fase}", spec.id),
        kind: kind.to_string(),
        target: spec.id.clone(),
        runtime: None,
        server: Some(target_name.to_string()),
        domain: None,
        mutates,
        description,
    }
}

/// Plan de aprovisionamiento: usuario, arbol de directorios, slice y red.
pub fn plan_provision(spec: &TenantSpec, target_name: &str) -> Result<Plan, CoolifyError> {
    let acciones = vec![
        accion(
            spec,
            target_name,
            "user",
            "tenant-user",
            format!(
                "crear usuario y grupo Linux '{}' (nologin, sin home propio)",
                spec.linux_user()
            ),
            true,
        ),
        accion(
            spec,
            target_name,
            "dirs",
            "tenant-dirs",
            format!(
                "crear '{}' con data/, backups/ y sites/ (0750/0700) y los subdirectorios de {}",
                spec.root_dir(),
                spec.sites.join(", ")
            ),
            true,
        ),
        accion(
            spec,
            target_name,
            "slice",
            "tenant-slice",
            format!(
                "instalar {} con CPUQuota={}% MemoryMax={}M TasksMax={}",
                spec.slice(),
                spec.cpu_pct,
                spec.memory_mb,
                spec.tasks_max
            ),
            true,
        ),
        accion(
            spec,
            target_name,
            "network",
            "tenant-network",
            format!(
                "crear red Docker '{}' aislada (label pier.tenant={})",
                spec.network(),
                spec.id
            ),
            true,
        ),
    ];
    Ok(Plan::from_actions(None, acciones))
}

/// Plan de auditoria (lectura): frontera, cuotas, red, unidades y disco.
pub fn plan_audit(specs: &[TenantSpec], target_name: &str) -> Result<Plan, CoolifyError> {
    let acciones = specs
        .iter()
        .map(|spec| {
            accion(
                spec,
                target_name,
                "audit",
                "tenant-audit",
                format!(
                    "auditar frontera, cuotas, red, unidades y disco de {} ({} sitios, presupuesto {} MB)",
                    spec.id,
                    spec.sites.len(),
                    spec.disk_mb
                ),
                false,
            )
        })
        .collect();
    Ok(Plan::from_actions(None, acciones))
}
