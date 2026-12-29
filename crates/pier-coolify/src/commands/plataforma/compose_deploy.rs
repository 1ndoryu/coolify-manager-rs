/* Comando compose-deploy (PR-010): deploy seguro en Docker Compose puro.
 *
 * - `--dry-run`: plan verificable (acciones + plan_hash) sin tocar el host.
 * - `--print-script`: imprime el script remoto determinista (auditoria/sandbox).
 * - sin flags: ejecuta el deploy blue-green por SSH y reporta el release.
 */

use pier_core::config::Settings;
use pier_core::error::CoolifyError;
use crate::services::pier_compose::{self, ComposeDeploySpec};

use std::path::Path;

/// Parametros del comando compose-deploy.
pub struct ParamsComposeDeploy<'a> {
    pub config_path: &'a Path,
    pub target_name: &'a str,
    pub site: &'a str,
    pub domain: &'a str,
    pub image: &'a str,
    pub container_port: u16,
    pub health_path: &'a str,
    pub env: &'a [String],
    pub env_file: Option<&'a Path>,
    pub tenant: Option<&'a str>,
    pub dry_run: bool,
    pub print_script: bool,
    pub json: bool,
}

pub async fn execute(p: &ParamsComposeDeploy<'_>) -> std::result::Result<(), CoolifyError> {
    let spec = ComposeDeploySpec::build(
        p.site,
        p.domain,
        p.image,
        p.container_port,
        p.health_path,
        p.env,
        p.env_file,
    )?
    .con_tenant(p.tenant)?;
    if p.print_script {
        let release = pier_compose::release_id(&spec);
        println!("{}", pier_compose::build_deploy_script(&spec, &release));
        return Ok(());
    }
    if p.dry_run {
        return mostrar_plan(&spec, p.target_name, p.json);
    }

    let settings = Settings::load(p.config_path)?;
    let target = settings.get_target(p.target_name)?.clone();
    let report = pier_compose::deploy_compose_site(&target, &spec).await?;

    if p.json {
        println!(
            "{}",
            serde_json::to_string(&report)
                .map_err(|error| CoolifyError::Validation(error.to_string()))?
        );
        return Ok(());
    }

    println!(
        "Target: {} ({}) | Site: {} | Release: {} | Status: {}",
        report.target, report.target_ip, report.site, report.release_id, report.status
    );
    println!("URL: https://{} -> 127.0.0.1:{}", report.fqdn, report.port);
    for note in &report.notes {
        println!("- {note}");
    }
    Ok(())
}

fn mostrar_plan(
    spec: &ComposeDeploySpec,
    target_name: &str,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    let plan = pier_compose::plan_deploy(spec, target_name)?;
    if json {
        println!("{}", plan.to_json_compact()?);
        return Ok(());
    }
    println!(
        "Plan dry-run compose: {} ({} cambios, hash {})",
        spec.site, plan.changes, plan.plan_hash
    );
    for action in &plan.actions {
        println!("  - {}: {}", action.id, action.description);
    }
    Ok(())
}
