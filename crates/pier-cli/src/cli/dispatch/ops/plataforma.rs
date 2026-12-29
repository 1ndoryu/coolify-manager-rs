/* Split 119A-5 de cli/dispatch/ops.rs — sub-dispatcher de plataforma.
 * Código verbatim del original; solo cambia visibilidad a pub(super). */
use super::{coolify, sitios};
use crate::cli::Command;

use pier_core::error::CoolifyError;

use std::path::Path;

pub(super) async fn dispatch_platform_ops(
    command: Command,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    match command {
        command @ (Command::Redeploy(crate::cli::RedeployArgs { .. })
        | Command::FixDbAuth(crate::cli::FixDbAuthArgs { .. })
        | Command::DeployWebsocket(crate::cli::DeployWebsocketArgs { .. })
        | Command::RunScript(crate::cli::RunScriptArgs { .. })
        | Command::Smtp(crate::cli::SmtpArgs { .. })
        | Command::Migrate(crate::cli::MigrateArgs { .. })
        | Command::SwitchDns(crate::cli::SwitchDnsArgs { .. })
        | Command::SetupSiteDns(crate::cli::SetupSiteDnsArgs { .. })
        | Command::DeleteDns(crate::cli::DeleteDnsArgs { .. })) => {
            sitios::dispatch_site_platform_ops(command, config_path).await
        }
        command @ (Command::Audit(crate::cli::AuditArgs { .. })
        | Command::AuditControlPlane(crate::cli::AuditControlPlaneArgs { .. })
        | Command::AuditSecurity(crate::cli::AuditSecurityArgs { .. })
        | Command::AuditRedisLatency(crate::cli::AuditRedisLatencyArgs { .. })
        | Command::CoolifyControlPlane(crate::cli::CoolifyControlPlaneArgs { .. })
        | Command::InstallCoolify(crate::cli::InstallCoolifyArgs { .. })
        | Command::BootstrapTargetLight(crate::cli::BootstrapTargetLightArgs { .. })
        | Command::ProvisionStatic(crate::cli::ProvisionStaticArgs { .. })
        | Command::InventoryLight(crate::cli::InventoryLightArgs { .. })
        | Command::LightBackup(crate::cli::LightBackupArgs { .. })
        | Command::LightRestore(crate::cli::LightRestoreArgs { .. })
        | Command::LightSite(crate::cli::LightSiteArgs { .. })
        | Command::ComposeDeploy(crate::cli::ComposeDeployArgs { .. })
        | Command::NativeDeploy(crate::cli::NativeDeployArgs { .. })
        | Command::MigrateStack(crate::cli::MigrateStackArgs { .. })
        | Command::TenantProvision(crate::cli::TenantProvisionArgs { .. })
        | Command::TenantAudit(crate::cli::TenantAuditArgs { .. })
        | Command::UninstallCoolify(crate::cli::UninstallCoolifyArgs { .. })
        | Command::PurgeDockerHost(crate::cli::PurgeDockerHostArgs { .. })) => {
            coolify::dispatch_coolify_platform_ops(command, config_path, json).await
        }
        _ => Err(CoolifyError::Validation("grupo platform ops invalido".into())),
    }
}
