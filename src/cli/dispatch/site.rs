use crate::cli::Command;

use coolify_manager::commands;
use coolify_manager::error::CoolifyError;

use std::path::Path;

pub(super) async fn dispatch_site_commands(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::Import(crate::cli::ImportArgs {
            name,
            file,
            fix_urls,
        }) => commands::import_database::execute(config_path, &name, &file, fix_urls).await,
        Command::Export(crate::cli::ExportArgs { name, output }) => {
            commands::export_database::execute(config_path, &name, output.as_deref()).await
        }
        Command::WpSecurity(crate::cli::WpSecurityArgs {
            name,
            audit,
            user,
            password,
        }) => {
            commands::wordpress_security::execute(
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
            commands::exec_command::execute(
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
            commands::view_logs::execute(&commands::view_logs::ParamsViewLogs {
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
        }) => commands::debug_site::execute(config_path, &name, enable, disable, status).await,
        Command::Cache(crate::cli::CacheArgs { name, action, all }) => {
            commands::cache_site::execute(config_path, name.as_deref(), &action, all).await
        }
        Command::GitStatus(crate::cli::GitStatusArgs { name }) => commands::git_status::execute(config_path, &name).await,
        Command::SetDomain(crate::cli::SetDomainArgs { name, domain }) => {
            commands::set_domain::execute(config_path, &name, &domain).await
        }
        Command::Diagnose(crate::cli::DiagnoseArgs { name, json }) => {
            commands::diagnose::execute(config_path, &name, json).await
        }
        _ => unreachable!("grupo site invalido"),
    }
}
