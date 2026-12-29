use super::{Cli, Command};

use pier_core::contract::{Aprobacion, ExitCode};
use pier_core::error::CoolifyError;

use std::path::Path;

mod deploy;
mod guardia;
mod incident_dispatch;
mod misc;
mod ops;
mod site;

use deploy::dispatch_deploy_commands;
use incident_dispatch::dispatch_incident_commands;
use misc::dispatch_misc_commands;
use ops::dispatch_ops_commands;
use site::dispatch_site_commands;

/// Punto de entrada del CLI — aplica el guardrail de mutacion (PR-008), enruta
/// al handler correspondiente y devuelve el codigo de salida semantico (PR-007).
pub async fn run(cli: Cli, argv: Vec<String>) -> std::result::Result<ExitCode, CoolifyError> {
    let aprobacion = Aprobacion::nueva(cli.yes, cli.plan_hash.clone());
    guardia::verificar(cli.command.as_ref(), &argv, &aprobacion)?;
    let config_path = pier_core::config::Settings::resolve_config_path(cli.config.as_deref());
    dispatch_command(cli.command, &config_path, cli.json).await
}

async fn dispatch_command(
    command: Option<Command>,
    config_path: &Path,
    json: bool,
) -> std::result::Result<ExitCode, CoolifyError> {
    match command {
        Some(
            command @ (Command::New(crate::cli::NewArgs { .. })
            | Command::Deploy(crate::cli::DeployArgs { .. })
            | Command::DeployService(crate::cli::DeployServiceArgs { .. })
            | Command::BuildLaptop(crate::cli::BuildLaptopArgs { .. })
            | Command::SetCompose(crate::cli::SetComposeArgs { .. })
            | Command::OfficialDeploy(crate::cli::OfficialDeployArgs { .. })
            | Command::SetBuildMode(crate::cli::SetBuildModeArgs { .. })
            | Command::DeleteSite(crate::cli::DeleteSiteArgs { .. })
            | Command::Restart(crate::cli::RestartArgs { .. })
            | Command::Stop(crate::cli::StopArgs { .. })
            | Command::Backup(crate::cli::BackupArgs { .. })
            | Command::Restore(crate::cli::RestoreArgs { .. })
            | Command::RestorePgData(crate::cli::RestorePgDataArgs { .. })
            | Command::Health(crate::cli::HealthArgs { .. })),
        ) => dispatch_deploy_commands(command, config_path)
            .await
            .map(|()| ExitCode::Ok),
        Some(
            command @ (Command::Import(crate::cli::ImportArgs { .. })
            | Command::Export(crate::cli::ExportArgs { .. })
            | Command::WpSecurity(crate::cli::WpSecurityArgs { .. })
            | Command::Exec(crate::cli::ExecArgs { .. })
            | Command::Logs(crate::cli::LogsArgs { .. })
            | Command::Debug(crate::cli::DebugArgs { .. })
            | Command::Cache(crate::cli::CacheArgs { .. })
            | Command::GitStatus(crate::cli::GitStatusArgs { .. })
            | Command::SetDomain(crate::cli::SetDomainArgs { .. })
            | Command::Diagnose(crate::cli::DiagnoseArgs { .. })),
        ) => dispatch_site_commands(command, config_path, json)
            .await
            .map(|()| ExitCode::Ok),
        Some(
            command @ (Command::Redeploy(crate::cli::RedeployArgs { .. })
            | Command::FixDbAuth(crate::cli::FixDbAuthArgs { .. })
            | Command::DeployWebsocket(crate::cli::DeployWebsocketArgs { .. })
            | Command::RunScript(crate::cli::RunScriptArgs { .. })
            | Command::Smtp(crate::cli::SmtpArgs { .. })
            | Command::Migrate(crate::cli::MigrateArgs { .. })
            | Command::SwitchDns(crate::cli::SwitchDnsArgs { .. })
            | Command::SetupSiteDns(crate::cli::SetupSiteDnsArgs { .. })
            | Command::DeleteDns(crate::cli::DeleteDnsArgs { .. })
            | Command::Audit(crate::cli::AuditArgs { .. })
            | Command::AuditControlPlane(crate::cli::AuditControlPlaneArgs { .. })
            | Command::AuditSecurity(crate::cli::AuditSecurityArgs { .. })
            | Command::AuditRedisLatency(crate::cli::AuditRedisLatencyArgs { .. })
            | Command::CoolifyControlPlane(crate::cli::CoolifyControlPlaneArgs { .. })
            | Command::HardenSsh(crate::cli::HardenSshArgs { .. })
            | Command::EnforceHostSecurity(crate::cli::EnforceHostSecurityArgs { .. })
            | Command::InstallCoolify(crate::cli::InstallCoolifyArgs { .. })
            | Command::UninstallCoolify(crate::cli::UninstallCoolifyArgs { .. })
            | Command::PurgeDockerHost(crate::cli::PurgeDockerHostArgs { .. })
            | Command::HostExec(crate::cli::HostExecArgs { .. })
            | Command::Archivar(crate::cli::ArchivarArgs { .. })
            | Command::Espacio(crate::cli::EspacioArgs { .. })
            | Command::RegistryLogin(crate::cli::RegistryLoginArgs { .. })
            | Command::Tailscale(crate::cli::TailscaleArgs { .. })
            | Command::OptimizeHost(crate::cli::OptimizeHostArgs { .. })
            | Command::MaintainHost(crate::cli::MaintainHostArgs { .. })
            | Command::CheckMaintenanceWindow(crate::cli::CheckMaintenanceWindowArgs { .. })
            | Command::ScheduleMaintenance(crate::cli::ScheduleMaintenanceArgs { .. })
            | Command::InstallBackups(crate::cli::InstallBackupsArgs { .. })
            | Command::RunSql(crate::cli::RunSqlArgs { .. })
            | Command::DbCheck(crate::cli::DbCheckArgs { .. })
            | Command::DbMigrate(crate::cli::DbMigrateArgs { .. })
            | Command::DbCompare(crate::cli::DbCompareArgs { .. })
            | Command::ComposeDeploy(crate::cli::ComposeDeployArgs { .. })
            | Command::NativeDeploy(crate::cli::NativeDeployArgs { .. })
            | Command::MigrateStack(crate::cli::MigrateStackArgs { .. })
            | Command::TenantProvision(crate::cli::TenantProvisionArgs { .. })
            | Command::TenantAudit(crate::cli::TenantAuditArgs { .. })),
        ) => dispatch_ops_commands(command, config_path, json)
            .await
            .map(|()| ExitCode::Ok),
        /* [257B-1] Comandos de investigación de incidentes */
        Some(
            command @ (Command::IncidentInvestigate(crate::cli::IncidentInvestigateArgs { .. })
            | Command::IncidentLogs(crate::cli::IncidentLogsArgs { .. })
            | Command::ContainerEvents(crate::cli::ContainerEventsArgs { .. })
            | Command::ContainerInspect(crate::cli::ContainerInspectArgs { .. })
            | Command::ContainerStats(crate::cli::ContainerStatsArgs { .. })
            | Command::DbStats(crate::cli::DbStatsArgs { .. })
            | Command::EnvToggle(crate::cli::EnvToggleArgs { .. })),
        ) => dispatch_incident_commands(command, config_path, json)
            .await
            .map(|()| ExitCode::Ok),
        Some(command) => dispatch_misc_commands(command, config_path, json).await,
        None => Ok(ExitCode::Ok),
    }
}
