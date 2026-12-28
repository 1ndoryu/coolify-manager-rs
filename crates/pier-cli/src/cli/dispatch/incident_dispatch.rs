/*
 * [257B-1] Dispatch de comandos de investigación de incidentes.
 */

use super::Command;
use pier_coolify::commands::{container, db_stats, env_toggle, incident};
use pier_core::config::Settings;
use pier_core::error::CoolifyError;
use pier_ssh::ssh_client::SshClient;

use std::path::Path;

/* Conecta por SSH al VPS del sitio y resuelve el contenedor de la app. */
async fn ssh_y_contenedor(
    settings: &Settings,
    name: &str,
) -> Result<(SshClient, String), CoolifyError> {
    let site = settings
        .sitios
        .iter()
        .find(|s| s.nombre == name)
        .ok_or_else(|| CoolifyError::Validation(format!("Sitio '{name}' no encontrado")))?;
    let target_config = settings.resolve_site_target(site)?;
    let mut ssh = SshClient::from_vps(&target_config.vps);
    ssh.connect().await?;
    let container_id = container::resolve_app_container_id(settings, name, &ssh).await?;
    Ok((ssh, container_id))
}

pub async fn dispatch_incident_commands(
    command: Command,
    config_path: &Path,
) -> Result<(), CoolifyError> {
    match command {
        Command::IncidentInvestigate(crate::cli::IncidentInvestigateArgs { name, json, save }) => {
            let settings = Settings::load(config_path)?;
            let save_str = save.as_ref().map(|p| p.to_string_lossy().to_string());
            incident::incident_investigate(&settings, &name, save_str.as_deref(), json).await?;
        }
        Command::IncidentLogs(crate::cli::IncidentLogsArgs {
            name,
            since,
            until,
            patterns,
            json,
        }) => {
            let settings = Settings::load(config_path)?;
            let (ssh, container_id) = ssh_y_contenedor(&settings, &name).await?;
            let custom = patterns.map(|p| p.split(',').map(|s| s.trim().to_string()).collect());
            incident::incident_logs(
                &settings,
                &ssh,
                &container_id,
                &since,
                until.as_deref(),
                custom,
                json,
            )
            .await?;
        }
        Command::ContainerEvents(crate::cli::ContainerEventsArgs {
            name,
            since,
            until,
            json,
        }) => {
            let settings = Settings::load(config_path)?;
            let (ssh, container_id) = ssh_y_contenedor(&settings, &name).await?;
            container::container_events(
                &settings,
                &ssh,
                &container_id,
                &since,
                until.as_deref(),
                json,
            )
            .await?;
        }
        Command::ContainerInspect(crate::cli::ContainerInspectArgs { name, json }) => {
            let settings = Settings::load(config_path)?;
            let (ssh, container_id) = ssh_y_contenedor(&settings, &name).await?;
            container::inspect_container(&settings, &name, &ssh, &container_id, json).await?;
        }
        Command::ContainerStats(crate::cli::ContainerStatsArgs { name, json }) => {
            let settings = Settings::load(config_path)?;
            let (ssh, container_id) = ssh_y_contenedor(&settings, &name).await?;
            container::container_stats(&settings, &ssh, &container_id, json).await?;
        }
        Command::DbStats(crate::cli::DbStatsArgs {
            name,
            threshold,
            json,
        }) => {
            let settings = Settings::load(config_path)?;
            db_stats::execute(&settings, &name, threshold, json).await?;
        }
        Command::EnvToggle(crate::cli::EnvToggleArgs {
            name,
            key,
            value,
            restart,
            dry_run,
        }) => {
            env_toggle::execute(config_path, &name, &key, &value, restart, dry_run).await?;
        }
        _ => return Err(CoolifyError::Validation("dispatch_incident_commands called with non-incident command".into())),
    }
    Ok(())
}
