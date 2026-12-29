use crate::cli::Command;

use pier_core::error::CoolifyError;

use std::path::Path;

pub(super) async fn dispatch_site_commands(
    command: Command,
    config_path: &Path,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::Import(crate::cli::ImportArgs {
            name,
            file,
            fix_urls,
        }) => pier_legacy::commands::import_database::execute(config_path, &name, &file, fix_urls).await,
        Command::Export(crate::cli::ExportArgs { name, output }) => {
            pier_coolify::commands::export_database::execute(config_path, &name, output.as_deref()).await
        }
        Command::WpSecurity(crate::cli::WpSecurityArgs {
            name,
            audit,
            user,
            password,
        }) => {
            pier_legacy::commands::wordpress_security::execute(
                config_path,
                &name,
                audit,
                user.as_deref(),
                password.as_deref(),
            )
            .await
        }
        Command::Exec(crate::cli::ExecArgs {
            name,
            command,
            php,
            target,
        }) => {
            pier_coolify::commands::exec_command::execute(
                config_path,
                &name,
                command.as_deref(),
                php.as_deref(),
                &target,
            )
            .await
        }
        /* [257B-1] Agregados campos since, until, pattern al comando Logs */
        Command::Logs(crate::cli::LogsArgs {
            name,
            lines,
            target,
            wp_debug,
            filter,
            docker_socket,
            since,
            until,
            pattern,
        }) => {
            pier_coolify::commands::view_logs::execute(&pier_coolify::commands::view_logs::ParamsViewLogs {
                config_path,
                site_name: &name,
                lines,
                target: &target,
                wp_debug,
                filter: filter.as_deref(),
                docker_socket: docker_socket.as_deref(),
                since: since.as_deref(),
                until: until.as_deref(),
                pattern: pattern.as_deref(),
            })
            .await
        }
        Command::Debug(crate::cli::DebugArgs {
            name,
            enable,
            disable,
            status,
        }) => pier_legacy::commands::debug_site::execute(config_path, &name, enable, disable, status).await,
        Command::Cache(crate::cli::CacheArgs { name, action, all }) => {
            pier_legacy::commands::cache_site::execute(config_path, name.as_deref(), &action, all).await
        }
        Command::GitStatus(crate::cli::GitStatusArgs { name }) => pier_legacy::commands::git_status::execute(config_path, &name).await,
        Command::SetDomain(crate::cli::SetDomainArgs { name, domain }) => {
            pier_legacy::commands::set_domain::execute(config_path, &name, &domain).await
        }
        Command::Diagnose(crate::cli::DiagnoseArgs { name }) => {
            pier_coolify::commands::diagnose::execute(config_path, &name, json).await
        }
        _ => Err(CoolifyError::Validation("grupo site invalido".into())),
    }
}
