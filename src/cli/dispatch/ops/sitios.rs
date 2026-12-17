/* Split 119A-5 de cli/dispatch/ops.rs — comandos de plataforma por sitio.
 * Código verbatim del original; solo cambia visibilidad a pub(super). */
use crate::cli::Command;

use coolify_manager::commands;
use coolify_manager::error::CoolifyError;

use std::path::Path;

pub(super) async fn dispatch_site_platform_ops(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::Redeploy(crate::cli::RedeployArgs { name, skip_backup }) => {
            commands::redeploy::execute(config_path, &name, skip_backup).await
        }
        Command::FixDbAuth(crate::cli::FixDbAuthArgs { name, dry_run }) => {
            commands::fix_db_auth::execute(config_path, &name, dry_run).await
        }
        Command::DeployWebsocket(crate::cli::DeployWebsocketArgs { name }) => {
            commands::deploy_websocket::execute(config_path, &name).await
        }
        Command::RunScript(crate::cli::RunScriptArgs {
            name,
            file,
            interpreter,
            target,
            args,
        }) => {
            commands::run_script::execute(
                config_path,
                &name,
                &file,
                interpreter.as_deref(),
                &target,
                args.as_deref(),
            )
            .await
        }
        Command::Smtp(crate::cli::SmtpArgs {
            name,
            all,
            test,
            test_email,
            status,
        }) => {
            commands::setup_smtp::execute(
                config_path,
                name.as_deref(),
                all,
                test,
                test_email.as_deref(),
                status,
            )
            .await
        }
        Command::Migrate(crate::cli::MigrateArgs {
            name,
            target,
            dry_run,
            switch_dns,
        }) => {
            commands::migrate_site::execute(config_path, &name, &target, dry_run, switch_dns).await
        }
        Command::SwitchDns(crate::cli::SwitchDnsArgs {
            name,
            target,
            ip,
            dry_run,
        }) => {
            commands::switch_dns::execute(
                config_path,
                &name,
                target.as_deref(),
                ip.as_deref(),
                dry_run,
            )
            .await
        }
        /* [156A-1] setup-site-dns: configura DNS completo + verifica HTTPS */
        Command::SetupSiteDns(crate::cli::SetupSiteDnsArgs { .. }) | Command::DeleteDns(crate::cli::DeleteDnsArgs { .. }) => {
            dispatch_site_dns_ops(command, config_path).await
        }
        _ => unreachable!("grupo site platform ops invalido"),
    }
}

/* Subgrupo DNS por sitio: setup completo y borrado de registros. */
async fn dispatch_site_dns_ops(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    match command {
        /* [156A-1] setup-site-dns: configura DNS completo + verifica HTTPS */
        Command::SetupSiteDns(crate::cli::SetupSiteDnsArgs {
            name,
            ip,
            dry_run,
            skip_verify,
        }) => {
            let settings = coolify_manager::config::Settings::load(config_path)?;
            let args = commands::setup_site_dns::SetupSiteDnsArgs {
                name,
                ip,
                dry_run,
                skip_verify,
            };
            commands::setup_site_dns::run(&settings, &args).await
        }
        /* [B4-4] delete-dns: retira un registro huérfano con confirmación tipada */
        Command::DeleteDns(crate::cli::DeleteDnsArgs {
            provider,
            zone,
            name,
            ip,
            confirm,
            dry_run,
        }) => {
            let args = commands::delete_dns::DeleteDnsArgs {
                provider,
                zone,
                name,
                ip,
                confirm,
                dry_run,
            };
            commands::delete_dns::run(config_path, &args).await
        }
        _ => unreachable!("grupo site dns ops invalido"),
    }
}
