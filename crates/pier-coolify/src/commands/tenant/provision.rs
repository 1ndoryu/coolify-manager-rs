/* Comando tenant-provision (PR-013): aprovisiona el aislamiento de un tenant en el host.
 *
 * - `--print-script`: imprime el script remoto determinista (auditoria/sandbox).
 * - `--dry-run`: plan verificable (usuario, directorios, slice, red) sin tocar el host.
 * - sin flags: crea o actualiza el aislamiento del tenant por SSH (idempotente).
 */

use super::comun::cargar_specs;
use crate::services::pier_tenant::{self, TenantSpec};
use pier_core::config::Settings;
use pier_core::error::CoolifyError;

use std::path::Path;

/// Parametros del comando tenant-provision.
pub struct ParamsTenantProvision<'a> {
    pub config_path: &'a Path,
    pub target_name: &'a str,
    pub manifest_path: &'a Path,
    pub tenant: Option<&'a str>,
    pub dry_run: bool,
    pub print_script: bool,
    pub json: bool,
}

pub async fn execute(p: &ParamsTenantProvision<'_>) -> std::result::Result<(), CoolifyError> {
    let mut specs = cargar_specs(p.manifest_path, p.tenant)?;
    if specs.len() != 1 {
        return Err(CoolifyError::Validation(format!(
            "El manifiesto declara {} tenants: indica --tenant <id> para aprovisionar uno",
            specs.len()
        )));
    }
    let Some(spec) = specs.pop() else {
        return Err(CoolifyError::Validation(
            "No hay tenant que aprovisionar".to_string(),
        ));
    };
    if p.print_script {
        println!("{}", pier_tenant::build_provision_script(&spec));
        return Ok(());
    }
    if p.dry_run {
        return mostrar_plan(&spec, p.target_name, p.json);
    }

    let settings = Settings::load(p.config_path)?;
    let target = settings.get_target(p.target_name)?.clone();
    let report = pier_tenant::provision_tenant(&target, &spec).await?;

    if p.json {
        println!(
            "{}",
            serde_json::to_string(&report)
                .map_err(|error| CoolifyError::Validation(error.to_string()))?
        );
        return Ok(());
    }

    println!(
        "Target: {} ({}) | Tenant: {} ({}) | Status: {}",
        report.target, report.target_ip, report.tenant, report.name, report.status
    );
    println!(
        "Aislamiento: usuario {} | slice {} | red {} | raiz {}",
        report.user, report.slice, report.network, report.root
    );
    println!(
        "Cuotas: {} | sitios: {}",
        report.quotas,
        report.sites.join(", ")
    );
    for note in &report.notes {
        println!("- {note}");
    }
    Ok(())
}

fn mostrar_plan(
    spec: &TenantSpec,
    target_name: &str,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    let plan = pier_tenant::plan_provision(spec, target_name)?;
    if json {
        println!("{}", plan.to_json_compact()?);
        return Ok(());
    }
    println!(
        "Plan dry-run tenant-provision: {} ({} cambios, hash {})",
        spec.id, plan.changes, plan.plan_hash
    );
    for action in &plan.actions {
        println!("  - {}: {}", action.id, action.description);
    }
    Ok(())
}
