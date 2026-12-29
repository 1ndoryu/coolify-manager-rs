use crate::cli::Command;

use pier_core::error::CoolifyError;

use std::path::Path;

pub(super) async fn dispatch_deploy_commands(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::New(crate::cli::NewArgs { .. }) => dispatch_new_site(command, config_path).await,
        Command::Deploy(crate::cli::DeployArgs { .. }) => dispatch_deploy_theme(command, config_path).await,
        Command::DeployService(crate::cli::DeployServiceArgs {
            name,
            skip_build,
            seed,
            skip_compose_sync,
            skip_backup,
            image,
        }) => {
            pier_coolify::commands::deploy_service::execute(
                config_path,
                &name,
                skip_build,
                seed,
                skip_compose_sync,
                skip_backup,
                image.as_deref(),
            )
            .await
        }
        Command::BuildLaptop(crate::cli::BuildLaptopArgs {
            name,
            dockerfile,
            target,
            tag,
            keep_tarball,
            sin_envio,
            docker_bin,
        }) => {
            dispatch_build_laptop(
                config_path,
                ArgsBuildLaptop {
                    name,
                    dockerfile,
                    target,
                    tag,
                    keep_tarball,
                    sin_envio,
                    docker_bin,
                },
            )
            .await
        }
        Command::DeleteSite(crate::cli::DeleteSiteArgs { .. })
        | Command::SetCompose(crate::cli::SetComposeArgs { .. })
        | Command::OfficialDeploy(crate::cli::OfficialDeployArgs { .. })
        | Command::SetBuildMode(crate::cli::SetBuildModeArgs { .. })
        | Command::Restart(crate::cli::RestartArgs { .. })
        | Command::Stop(crate::cli::StopArgs { .. })
        | Command::Backup(crate::cli::BackupArgs { .. })
        | Command::Restore(crate::cli::RestoreArgs { .. })
        | Command::RestorePgData(crate::cli::RestorePgDataArgs { .. })
        | Command::Health(crate::cli::HealthArgs { .. }) => dispatch_deploy_lifecycle(command, config_path).await,
        _ => Err(CoolifyError::Validation("grupo deploy invalido".into())),
    }
}

/* [06AA-4] Rama deploy-theme de dispatch_deploy_commands. Extraída del
 * match (funcion-larga-rs). */
async fn dispatch_deploy_theme(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    let Command::Deploy(crate::cli::DeployArgs {
        name,
        glory_branch,
        library_branch,
        update,
        skip_react,
        force,
        skip_backup,
    }) = command
    else {
        return Err(CoolifyError::Validation("grupo deploy invalido".into()));
    };
    pier_legacy::commands::deploy_theme::execute(&pier_legacy::commands::deploy_theme::ParamsDeployTheme {
        config_path,
        site_name: &name,
        glory_branch: glory_branch.as_deref(),
        library_branch: library_branch.as_deref(),
        update,
        skip_react,
        force,
        skip_backup,
    })
    .await
}

/* [06AA-4] Rama new-site de dispatch_deploy_commands: construye los
 * Params y delega. Extraída del match (funcion-larga-rs). Recibe el Command
 * completo para no multiplicar parámetros (parametros-excesivos-rs). */
async fn dispatch_new_site(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    let Command::New(crate::cli::NewArgs {
        name,
        domain,
        glory_branch,
        library_branch,
        template,
        target,
        repo_url,
        app_bin,
        frontend_dir,
        image,
        build_mode,
        skip_theme,
        skip_cache,
    }) = command
    else {
        return Err(CoolifyError::Validation("grupo deploy invalido".into()));
    };
    pier_legacy::commands::new_site::execute(&pier_legacy::commands::new_site::ParamsNewSite {
        config_path,
        site_name: &name,
        domain: &domain,
        glory_branch: &glory_branch,
        library_branch: &library_branch,
        template: &template,
        target_name: target.as_deref(),
        repo_url: repo_url.as_deref(),
        app_bin: app_bin.as_deref(),
        frontend_dir: frontend_dir.as_deref(),
        image: image.as_deref(),
        build_mode: &build_mode,
        skip_theme,
        skip_cache,
    })
    .await
}

/* [06AA-4] Argumentos de la rama build-laptop, agrupados: ocho parámetros sueltos
 * no caben en la firma (parametros-excesivos-rs) y el struct los nombra igual que
 * el subcomando, así que el call site queda plano. */
struct ArgsBuildLaptop {
    name: Option<String>,
    dockerfile: Option<String>,
    target: Option<String>,
    tag: Option<String>,
    keep_tarball: bool,
    sin_envio: bool,
    docker_bin: String,
}

/* [06AA-4] Rama build-laptop de dispatch_deploy_commands: modo sitio
 * (--name) o modo fichero (--dockerfile + --tag). Extraída del match
 * (funcion-larga-rs); sin cambios de comportamiento. */
async fn dispatch_build_laptop(
    config_path: &Path,
    args: ArgsBuildLaptop,
) -> std::result::Result<(), CoolifyError> {
    let ArgsBuildLaptop {
        name,
        dockerfile,
        target,
        tag,
        keep_tarball,
        sin_envio,
        docker_bin,
    } = args;
    match (name, dockerfile) {
        (Some(site), None) => {
            pier_coolify::commands::build_laptop::execute(&pier_coolify::commands::build_laptop::ParamsBuildLaptop {
                config_path,
                site_name: &site,
                tag: tag.as_deref(),
                keep_tarball,
                sin_envio,
                docker_bin: &docker_bin,
            })
            .await
            .map(|tag| {
                println!("Imagen lista: {tag}");
            })
        }
        /* [309A-1/F3] Modo fichero: Dockerfile suelto + tag explícito
         * (Kamples no tiene repo/branch del que derivar sha). */
        (None, Some(df)) => {
            if sin_envio {
                return Err(CoolifyError::Validation(
                    "--sin-envio solo aplica al modo sitio con build_mode=builder".to_string(),
                ));
            }
            let file_tag = tag.as_deref().ok_or_else(|| {
                CoolifyError::Validation(
                    "build-laptop --dockerfile requiere --tag explícito (p. ej. cm-local/kamples:manual001)".to_string(),
                )
            })?;
            pier_coolify::commands::build_laptop::execute_file(&pier_coolify::commands::build_laptop::ParamsBuildLaptopFile {
                config_path,
                dockerfile: &df,
                tag: file_tag,
                target: target.as_deref(),
                keep_tarball,
                docker_bin: &docker_bin,
            })
            .await
        }
        _ => Err(CoolifyError::Validation(
            "build-laptop: usa --name SITIO (modo sitio) o --dockerfile PATH + --tag TAG (modo fichero), no ambos ni ninguno".to_string(),
        )),
    }
}

/* Subgrupo ciclo de vida: borrar, reiniciar, backup/restore y salud. */
async fn dispatch_deploy_lifecycle(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::DeleteSite(crate::cli::DeleteSiteArgs {
            name,
            confirm,
            dry_run,
        }) => pier_coolify::commands::delete_site::execute(config_path, &name, confirm.as_deref(), dry_run).await,
        Command::SetBuildMode(crate::cli::SetBuildModeArgs { name, mode }) => {
            pier_coolify::commands::set_build_mode::execute(config_path, &name, &mode).await
        }
        Command::SetCompose(crate::cli::SetComposeArgs {
            name,
            compose_file,
            stdin,
            dry_run,
        }) => {
            let source = match (compose_file, stdin) {
                (Some(path), false) => pier_coolify::commands::set_compose::ComposeSource::File(path.into()),
                (None, true) => pier_coolify::commands::set_compose::ComposeSource::Stdin,
                _ => return Err(CoolifyError::Validation(
                    "set-compose requiere --compose-file <path> o --stdin (excluyentes)".into(),
                )),
            };
            pier_coolify::commands::set_compose::execute(config_path, &name, &source, dry_run).await
        }
        Command::OfficialDeploy(crate::cli::OfficialDeployArgs { name, dry_run }) => {
            pier_coolify::commands::official_deploy::execute(&pier_coolify::commands::official_deploy::ParamsOfficialDeploy {
                config_path,
                site_name: &name,
                dry_run,
            })
            .await
        }
        Command::Restart(crate::cli::RestartArgs {
            name,
            all,
            only_db,
            only_wordpress,
        }) => {
            pier_coolify::commands::restart_site::execute(
                config_path,
                name.as_deref(),
                all,
                only_db,
                only_wordpress,
            )
            .await
        }
        Command::Stop(crate::cli::StopArgs { name }) => pier_coolify::commands::stop_site::execute(config_path, &name).await,
        Command::Backup(crate::cli::BackupArgs {
            name,
            tier,
            label,
            list,
        }) => {
            pier_coolify::commands::backup_site::execute(config_path, &name, &tier, label.as_deref(), list).await
        }
        Command::Restore(crate::cli::RestoreArgs {
            name,
            backup_id,
            skip_safety_snapshot,
        }) => {
            pier_coolify::commands::restore_backup::execute(config_path, &name, &backup_id, skip_safety_snapshot)
                .await
        }
        Command::RestorePgData(crate::cli::RestorePgDataArgs {
            name,
            file,
            database,
            skip_safety_snapshot,
        }) => {
            pier_coolify::commands::restore_pg_data::execute(
                config_path,
                &name,
                &file,
                database.as_deref(),
                skip_safety_snapshot,
            )
            .await
        }
        Command::Health(crate::cli::HealthArgs {
            name,
            all,
            alert,
            repair,
        }) => {
            pier_coolify::commands::health_check::execute(config_path, name.as_deref(), all, alert, repair).await
        }
        _ => Err(CoolifyError::Validation("grupo deploy invalido".into())),
    }
}
