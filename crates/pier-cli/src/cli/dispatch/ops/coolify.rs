/* Split 119A-5 de cli/dispatch/ops.rs — comandos de plataforma Coolify.
 * Código verbatim del original; solo cambia visibilidad a pub(super). */
use super::ligero;
use crate::cli::Command;

use pier_core::error::CoolifyError;

use std::path::Path;

/* [245A-9] El dispatcher central del manager sigue concentrando muchos comandos.
 * En este bloque solo se incorporan light-backup/light-restore. */
// sentinel-disable-next-line limite-lineas
pub(super) async fn dispatch_coolify_platform_ops(
    command: Command,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::Audit(crate::cli::AuditArgs { target }) => {
            pier_host::commands::audit_vps::execute(config_path, target.as_deref()).await
        }
        Command::AuditControlPlane(crate::cli::AuditControlPlaneArgs {
            target,
            since,
            repair,
        }) => {
            pier_host::commands::audit_control_plane::execute(config_path, target.as_deref(), &since, repair)
                .await
        }
        Command::AuditSecurity(crate::cli::AuditSecurityArgs { target }) => {
            pier_host::commands::audit_security::execute(config_path, target.as_deref()).await
        }
        Command::AuditRedisLatency(crate::cli::AuditRedisLatencyArgs {
            target,
            slowlog_count,
        }) => {
            pier_host::commands::audit_redis_latency::execute(config_path, target.as_deref(), slowlog_count)
                .await
        }
        Command::CoolifyControlPlane(crate::cli::CoolifyControlPlaneArgs {
            target,
            action,
            include_proxy,
        }) => {
            pier_host::commands::coolify_control_plane::execute(config_path, &target, &action, include_proxy)
                .await
        }
        Command::InstallCoolify(crate::cli::InstallCoolifyArgs { target }) => {
            pier_coolify::commands::install_coolify::execute(config_path, &target).await
        }
        command @ (Command::BootstrapTargetLight(crate::cli::BootstrapTargetLightArgs { .. })
        | Command::ProvisionStatic(crate::cli::ProvisionStaticArgs { .. })
        | Command::InventoryLight(crate::cli::InventoryLightArgs { .. })
        | Command::LightBackup(crate::cli::LightBackupArgs { .. })
        | Command::LightRestore(crate::cli::LightRestoreArgs { .. })
        | Command::LightSite(crate::cli::LightSiteArgs { .. })
        | Command::ComposeDeploy(crate::cli::ComposeDeployArgs { .. })
        | Command::NativeDeploy(crate::cli::NativeDeployArgs { .. })
        | Command::MigrateStack(crate::cli::MigrateStackArgs { .. })
        | Command::TenantProvision(crate::cli::TenantProvisionArgs { .. })
        | Command::TenantAudit(crate::cli::TenantAuditArgs { .. })) => {
            ligero::dispatch_lightweight_platform_ops(command, config_path, json).await
        }
        Command::UninstallCoolify(crate::cli::UninstallCoolifyArgs {
            target,
            purge_data,
            confirm,
            dry_run,
        }) => {
            pier_coolify::commands::uninstall_coolify::execute(
                config_path,
                &target,
                purge_data,
                confirm.as_deref(),
                dry_run,
            )
            .await
        }
        Command::PurgeDockerHost(crate::cli::PurgeDockerHostArgs {
            target,
            all_data,
            confirm,
            dry_run,
        }) => {
            pier_host::commands::purge_docker_host::execute(
                config_path,
                &target,
                all_data,
                confirm.as_deref(),
                dry_run,
            )
            .await
        }
        _ => Err(CoolifyError::Validation("grupo coolify platform ops invalido".into())),
    }
}
