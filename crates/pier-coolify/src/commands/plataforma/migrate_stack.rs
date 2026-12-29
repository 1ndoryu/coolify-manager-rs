/* Comando migrate-stack (PR-012): migracion transaccional entre runtimes.
 *
 * - `--print-manifest`: imprime el `pier.toml` del sitio migrado (secretos por
 *   referencia `env:VAR`) sin tocar el host.
 * - `--print-script`: imprime el script remoto determinista (auditoria/sandbox).
 * - `--dry-run`: plan verificable (acciones + plan_hash) sin tocar el host.
 * - sin flags: inspecciona el origen, copia datos, arranca el destino en
 *   paralelo, corta DNS/origen y revierte si algo falla.
 */

use crate::services::pier_migrate::{self, MigrateParams, MigrateSpec};
use pier_core::config::Settings;
use pier_core::error::CoolifyError;

use std::path::Path;

/// Parametros del comando migrate-stack.
pub struct ParamsMigrateStack<'a> {
    pub config_path: &'a Path,
    pub target_name: &'a str,
    pub site: &'a str,
    pub domain: &'a str,
    pub from: &'a str,
    pub to: &'a str,
    pub source: Option<&'a str>,
    pub image: Option<&'a str>,
    pub artifact: Option<&'a Path>,
    pub binary: Option<&'a str>,
    pub container_port: u16,
    pub health_path: &'a str,
    pub env: &'a [String],
    pub env_file: Option<&'a Path>,
    pub dns_ip: Option<&'a str>,
    pub print_manifest: bool,
    pub dry_run: bool,
    pub print_script: bool,
    pub json: bool,
}

pub async fn execute(p: &ParamsMigrateStack<'_>) -> std::result::Result<(), CoolifyError> {
    let spec = MigrateSpec::build(&MigrateParams {
        site: p.site,
        fqdn: p.domain,
        origen: p.from,
        destino: p.to,
        source: p.source,
        health_path: p.health_path,
        env: p.env,
        env_file: p.env_file,
        image: p.image,
        container_port: p.container_port,
        artifact: p.artifact,
        binary: p.binary,
        dns_ip: p.dns_ip,
    })?;
    if p.print_manifest {
        let settings = Settings::load(p.config_path)?;
        let target = settings.get_target(p.target_name)?;
        println!(
            "{}",
            pier_migrate::build_pier_toml(&spec, &target.name, &target.vps.ip, &target.vps.user)
        );
        return Ok(());
    }
    if p.print_script {
        let release = spec.release_id();
        println!("{}", pier_migrate::build_migrate_script(&spec, &release));
        return Ok(());
    }
    if p.dry_run {
        return mostrar_plan(&spec, p.target_name, p.json);
    }

    let settings = Settings::load(p.config_path)?;
    let target = settings.get_target(p.target_name)?.clone();
    let report = pier_migrate::migrate_site(&target, &spec).await?;

    if p.json {
        println!(
            "{}",
            serde_json::to_string(&report)
                .map_err(|error| CoolifyError::Validation(error.to_string()))?
        );
        return Ok(());
    }

    println!(
        "Target: {} ({}) | Site: {} | Migracion: {} -> {} | Release: {} | Status: {}",
        report.target,
        report.target_ip,
        report.site,
        report.from,
        report.to,
        report.release_id,
        report.status
    );
    println!(
        "URL: https://{} -> 127.0.0.1:{} (health {})",
        report.fqdn, report.port, report.health
    );
    for note in &report.notes {
        println!("- {note}");
    }
    Ok(())
}

fn mostrar_plan(
    spec: &MigrateSpec,
    target_name: &str,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    let plan = pier_migrate::plan_migrate(spec, target_name)?;
    if json {
        println!("{}", plan.to_json_compact()?);
        return Ok(());
    }
    println!(
        "Plan dry-run migrate: {} ({} -> {}, {} cambios, hash {})",
        spec.site(),
        spec.origen.as_str(),
        spec.destino.as_str(),
        plan.changes,
        plan.plan_hash
    );
    for action in &plan.actions {
        println!("  - {}: {}", action.id, action.description);
    }
    Ok(())
}
