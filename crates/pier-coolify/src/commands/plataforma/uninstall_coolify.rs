use pier_core::config::Settings;
use pier_core::contract::exigir_confirmacion;
use pier_core::error::CoolifyError;
use crate::services::target_bootstrap_manager;

use std::path::Path;

pub async fn execute(
    config_path: &Path,
    target_name: &str,
    purge_data: bool,
    confirm: Option<&str>,
    dry_run: bool,
) -> std::result::Result<(), CoolifyError> {
    let settings = Settings::load(config_path)?;
    let target = settings.get_target(target_name)?.clone();
    /* [PR-008] Desinstalacion destructiva: sin --dry-run exige --confirm con el target exacto. */
    if !dry_run {
        exigir_confirmacion("uninstall-coolify", &target.name, confirm)?;
    }
    let report = target_bootstrap_manager::uninstall_coolify(&target, purge_data, dry_run).await?;

    println!(
        "Coolify desinstalado en '{}' (modo={})",
        report.target,
        if report.dry_run { "dry-run" } else { "apply" }
    );
    for note in report.notes {
        println!("- {}", note);
    }
    Ok(())
}
