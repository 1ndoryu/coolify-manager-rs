/* Split 119A-5 de cli/dispatch/ops.rs — comandos del runtime ligero.
 * Código verbatim del original; solo cambia visibilidad a pub(super). */
use crate::cli::Command;

use pier_core::error::CoolifyError;

use std::path::Path;

pub(super) async fn dispatch_lightweight_platform_ops(
    command: Command,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::BootstrapTargetLight(crate::cli::BootstrapTargetLightArgs { target, dry_run }) => {
            pier_coolify::commands::bootstrap_target_light::execute(config_path, &target, dry_run).await
        }
        Command::ProvisionStatic(crate::cli::ProvisionStaticArgs {
            target,
            site,
            fqdn,
            access_user,
            access_password,
        }) => {
            pier_coolify::commands::provision_static::execute(
                config_path,
                &target,
                &site,
                fqdn.as_deref(),
                access_user.as_deref(),
                access_password.as_deref(),
                json,
            )
            .await
        }
        Command::InventoryLight(crate::cli::InventoryLightArgs { target }) => {
            pier_coolify::commands::inventory_light::execute(config_path, &target, json).await
        }
        Command::LightBackup(crate::cli::LightBackupArgs {
            target,
            site,
            tier,
            label,
            list,
        }) => {
            pier_coolify::commands::light_backup::execute(
                config_path,
                &target,
                &site,
                &tier,
                label.as_deref(),
                list,
                json,
            )
            .await
        }
        Command::LightRestore(crate::cli::LightRestoreArgs {
            target,
            site,
            backup_id,
            access_password,
            skip_safety_snapshot,
        }) => {
            pier_coolify::commands::light_restore::execute(
                config_path,
                &target,
                &site,
                &backup_id,
                access_password.as_deref(),
                skip_safety_snapshot,
                json,
            )
            .await
        }
        Command::LightSite(crate::cli::LightSiteArgs {
            target,
            site,
            action,
            fqdn,
            access_user,
            access_password,
            delete_volumes,
            confirm,
        }) => {
            pier_coolify::commands::light_site::execute(&pier_coolify::commands::light_site::ParamsLightSite {
                config_path,
                target_name: &target,
                site_name: &site,
                action: &action,
                fqdn: fqdn.as_deref(),
                access_user: access_user.as_deref(),
                access_password: access_password.as_deref(),
                delete_volumes,
                confirm: confirm.as_deref(),
                json,
            })
            .await
        }
        Command::ComposeDeploy(args) => dispatch_compose_deploy(args, config_path, json).await,
        Command::NativeDeploy(args) => dispatch_native_deploy(args, config_path, json).await,
        Command::MigrateStack(args) => dispatch_migrate_stack(args, config_path, json).await,
        Command::TenantProvision(args) => dispatch_tenant_provision(args, config_path, json).await,
        Command::TenantAudit(args) => dispatch_tenant_audit(args, config_path, json).await,
        _ => Err(CoolifyError::Validation("grupo lightweight platform ops invalido".into())),
    }
}

async fn dispatch_compose_deploy(
    args: crate::cli::ComposeDeployArgs,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    let crate::cli::ComposeDeployArgs {
        target,
        site,
        domain,
        image,
        container_port,
        health_path,
        env,
        env_file,
        tenant,
        dry_run,
        print_script,
    } = args;
    pier_coolify::commands::compose_deploy::execute(
        &pier_coolify::commands::compose_deploy::ParamsComposeDeploy {
            config_path,
            target_name: &target,
            site: &site,
            domain: &domain,
            image: &image,
            container_port,
            health_path: &health_path,
            env: &env,
            env_file: env_file.as_deref(),
            tenant: tenant.as_deref(),
            dry_run,
            print_script,
            json,
        },
    )
    .await
}

async fn dispatch_native_deploy(
    args: crate::cli::NativeDeployArgs,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    let crate::cli::NativeDeployArgs {
        target,
        site,
        domain,
        artifact,
        binary,
        health_path,
        env,
        env_file,
        tenant,
        dry_run,
        print_script,
    } = args;
    pier_coolify::commands::native_deploy::execute(
        &pier_coolify::commands::native_deploy::ParamsNativeDeploy {
            config_path,
            target_name: &target,
            site: &site,
            domain: &domain,
            artifact: &artifact,
            binary: binary.as_deref(),
            health_path: &health_path,
            env: &env,
            env_file: env_file.as_deref(),
            tenant: tenant.as_deref(),
            dry_run,
            print_script,
            json,
        },
    )
    .await
}

async fn dispatch_migrate_stack(
    args: crate::cli::MigrateStackArgs,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    let crate::cli::MigrateStackArgs {
        target,
        site,
        domain,
        from,
        to,
        source,
        image,
        artifact,
        binary,
        container_port,
        health_path,
        env,
        env_file,
        dns_ip,
        print_manifest,
        dry_run,
        print_script,
    } = args;
    pier_coolify::commands::migrate_stack::execute(
        &pier_coolify::commands::migrate_stack::ParamsMigrateStack {
            config_path,
            target_name: &target,
            site: &site,
            domain: &domain,
            from: &from,
            to: &to,
            source: source.as_deref(),
            image: image.as_deref(),
            artifact: artifact.as_deref(),
            binary: binary.as_deref(),
            container_port,
            health_path: &health_path,
            env: &env,
            env_file: env_file.as_deref(),
            dns_ip: dns_ip.as_deref(),
            print_manifest,
            dry_run,
            print_script,
            json,
        },
    )
    .await
}

async fn dispatch_tenant_provision(
    args: crate::cli::TenantProvisionArgs,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    let crate::cli::TenantProvisionArgs {
        target,
        manifest,
        tenant,
        dry_run,
        print_script,
    } = args;
    pier_coolify::commands::tenant::provision::execute(
        &pier_coolify::commands::tenant::provision::ParamsTenantProvision {
            config_path,
            target_name: &target,
            manifest_path: &manifest,
            tenant: tenant.as_deref(),
            dry_run,
            print_script,
            json,
        },
    )
    .await
}

async fn dispatch_tenant_audit(
    args: crate::cli::TenantAuditArgs,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    let crate::cli::TenantAuditArgs {
        target,
        manifest,
        tenant,
        print_script,
    } = args;
    pier_coolify::commands::tenant::audit::execute(
        &pier_coolify::commands::tenant::audit::ParamsTenantAudit {
            config_path,
            target_name: &target,
            manifest_path: &manifest,
            tenant: tenant.as_deref(),
            print_script,
            json,
        },
    )
    .await
}
