use crate::cli::Command;

use pier_core::error::CoolifyError;

use std::path::Path;

pub(super) async fn dispatch_misc_commands(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::List(crate::cli::ListArgs { detailed }) => pier_coolify::commands::list_sites::execute(config_path, detailed).await,
        Command::AuthDrive => pier_coolify::commands::auth_drive::execute(config_path).await,
        Command::Failover(crate::cli::FailoverArgs {
            name,
            target,
            backup_id,
            switch_dns,
            skip_provision,
        }) => {
            pier_coolify::commands::failover::execute(
                config_path,
                &name,
                &target,
                backup_id.as_deref(),
                switch_dns,
                skip_provision,
            )
            .await
        }
        Command::SyncEnv(crate::cli::SyncEnvArgs {
            name,
            direction,
            dry_run,
            env_file,
            only,
        }) => {
            pier_coolify::commands::sync_env::execute(
                config_path,
                &name,
                &direction,
                dry_run,
                env_file.as_deref(),
                &only,
            )
            .await
        }
        Command::GetConfigPath => {
            println!("{}", config_path.display());
            Ok(())
        }
        _ => Err(CoolifyError::Validation(
            "subcomando fuera del grupo misc".to_string(),
        )),
    }
}
