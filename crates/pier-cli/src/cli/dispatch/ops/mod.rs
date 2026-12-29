/* Dispatcher central de ops CLI (split 119A-5 del antiguo ops.rs).
 * La concentración del switch responde al contrato funcional 245A-9;
 * cada grupo vive en su submódulo y la entrada sigue en
 * dispatch::ops::dispatch_ops_commands sin cambios para dispatch.rs. */
use crate::cli::Command;

use pier_core::error::CoolifyError;

use std::path::Path;

mod coolify;
mod host;
mod ligero;
mod plataforma;
mod seguridad;
mod sitios;

pub(super) async fn dispatch_ops_commands(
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
        | Command::DeleteDns(crate::cli::DeleteDnsArgs { .. })
        | Command::Audit(crate::cli::AuditArgs { .. })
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
            plataforma::dispatch_platform_ops(command, config_path, json).await
        }
        command @ (Command::HardenSsh(crate::cli::HardenSshArgs { .. })
        | Command::EnforceHostSecurity(crate::cli::EnforceHostSecurityArgs { .. })
        | Command::Tailscale(crate::cli::TailscaleArgs { .. })) => {
            seguridad::dispatch_security_ops(command, config_path).await
        }
        command @ (Command::OptimizeHost(crate::cli::OptimizeHostArgs { .. })
        | Command::MaintainHost(crate::cli::MaintainHostArgs { .. })
        | Command::CheckMaintenanceWindow(crate::cli::CheckMaintenanceWindowArgs { .. })
        | Command::ScheduleMaintenance(crate::cli::ScheduleMaintenanceArgs { .. })
        | Command::Archivar(crate::cli::ArchivarArgs { .. })
        | Command::Espacio(crate::cli::EspacioArgs { .. })) => {
            host::dispatch_host_ops(command, config_path).await
        }
        Command::InstallBackups(crate::cli::InstallBackupsArgs {
            target,
            dry_run,
            uninstall,
        }) => {
            pier_coolify::commands::install_backups::execute(config_path, target.as_deref(), dry_run, uninstall)
                .await
        }
        Command::HostExec(crate::cli::HostExecArgs { command, target }) => {
            pier_host::commands::host_exec::execute(config_path, &command, target.as_deref()).await
        }
        /* [119A-4 F2] registry-login: auth Docker VPS contra registry privado */
        Command::RegistryLogin(crate::cli::RegistryLoginArgs {
            host,
            user,
            target,
            dry_run,
        }) => {
            let settings = pier_core::config::Settings::load(config_path)?;
            let args = pier_coolify::commands::registry_login::RegistryLoginArgs {
                host,
                user,
                target,
                dry_run,
            };
            pier_coolify::commands::registry_login::run(&settings, &args).await
        }
        command @ (Command::RunSql(crate::cli::RunSqlArgs { .. })
        | Command::DbCheck(crate::cli::DbCheckArgs { .. })
        | Command::DbMigrate(crate::cli::DbMigrateArgs { .. })
        | Command::DbCompare(crate::cli::DbCompareArgs { .. })) => dispatch_db_ops(command, config_path, json).await,
        _ => Err(CoolifyError::Validation(
            "subcomando fuera del grupo ops".to_string(),
        )),
    }
}

/* Subgrupo base de datos: consultas, migraciones, comparación y restores. */
async fn dispatch_db_ops(
    command: Command,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::RunSql(crate::cli::RunSqlArgs {
            name,
            query,
            file,
            dry_run,
        }) => {
            pier_coolify::commands::run_sql::execute(
                config_path,
                &name,
                query.as_deref(),
                file.as_deref(),
                dry_run,
            )
            .await
        }
        Command::DbCheck(crate::cli::DbCheckArgs {
            name,
            expected_tables,
        }) => pier_coolify::commands::db_check::execute(config_path, &name, expected_tables.as_deref()).await,
        Command::DbMigrate(crate::cli::DbMigrateArgs {
            name,
            migrations_dir,
            file,
            dry_run,
        }) => {
            pier_coolify::commands::db_migrate::execute(
                config_path,
                &name,
                migrations_dir.as_deref(),
                file.as_deref(),
                dry_run,
            )
            .await
        }
        Command::DbCompare(crate::cli::DbCompareArgs {
            name,
            dump,
            against,
            tables,
            ignore_columns,
            limit_diff,
            no_tmp_container,
            extract_limit,
        }) => {
            pier_legacy::commands::db_compare::run(
                config_path,
                pier_legacy::services::compare_manager::CompareOptions {
                    site_name: name,
                    dump,
                    against,
                    tables,
                    ignore_columns,
                    limit_diff,
                    json,
                    no_tmp_container,
                    extract_limit,
                },
            )
            .await
        }
        _ => Err(CoolifyError::Validation(
            "subcomando fuera del grupo ops".to_string(),
        )),
    }
}
