/* Split 119A-5 de cli/dispatch/ops.rs — comandos de mantenimiento del host.
 * Código verbatim del original; solo cambia visibilidad a pub(super). */
use crate::cli::Command;

use pier_core::error::CoolifyError;

use std::path::Path;

pub(super) async fn dispatch_host_ops(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::OptimizeHost(crate::cli::OptimizeHostArgs {
            target,
            swap_gb,
            swappiness,
            vfs_cache_pressure,
            overcommit_memory,
            disable_thp,
            docker_live_restore,
            dry_run,
            samples,
            interval_seconds,
        }) => {
            pier_host::commands::optimize_host::execute(&pier_host::commands::optimize_host::ParamsOptimizeHost {
                config_path,
                target_name: target.as_deref(),
                swap_gb,
                swappiness,
                vfs_cache_pressure,
                overcommit_memory,
                disable_thp,
                docker_live_restore,
                dry_run,
                samples,
                interval_seconds,
            })
            .await
        }
        Command::MaintainHost(crate::cli::MaintainHostArgs {
            target,
            reboot,
            wait,
            dry_run,
            check,
            ..
        }) => {
            pier_host::commands::maintain_host::execute(
                config_path,
                target.as_deref(),
                reboot,
                wait,
                dry_run,
                check,
            )
            .await
        }
        Command::CheckMaintenanceWindow(crate::cli::CheckMaintenanceWindowArgs {
            target,
            apply,
            dry_run,
            force_evaluate,
        }) => {
            pier_host::commands::check_maintenance_window::execute(
                config_path,
                target.as_deref(),
                apply,
                dry_run,
                force_evaluate,
            )
            .await
        }
        Command::ScheduleMaintenance(crate::cli::ScheduleMaintenanceArgs {
            target,
            dry_run,
            remove,
        }) => pier_coolify::commands::schedule_maintenance::execute(config_path, &target, dry_run, remove).await,
        Command::Archivar(args) => dispatch_archivar(config_path, args).await,
        Command::Espacio(crate::cli::EspacioArgs { target }) => {
            pier_host::commands::espacio::execute(config_path, target.as_deref()).await
        }
        _ => Err(CoolifyError::Validation("grupo host ops invalido".into())),
    }
}

/* [PR-008] Brazo de archivar extraido para mantener dispatch_host_ops bajo 100 lineas. */
async fn dispatch_archivar(
    config_path: &Path,
    args: crate::cli::ArchivarArgs,
) -> std::result::Result<(), CoolifyError> {
    pier_host::commands::archivar::execute(
        config_path,
        pier_host::commands::archivar::ArchivarParams {
            origen: &args.origen,
            destino_host: &args.destino_host,
            destino_usuario: &args.destino_usuario,
            destino_ruta: &args.destino_ruta,
            clave_ssh: &args.clave_ssh,
            bwlimit_kbps: args.bwlimit,
            borrar_origen: args.borrar_origen,
            dry_run: args.dry_run,
            confirm: args.confirm.as_deref(),
        },
        args.target.as_deref(),
    )
    .await
}
