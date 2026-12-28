/*
 * Comando: debug-site
 * Activa o desactiva WP_DEBUG en un sitio WordPress.
 */

use pier_core::config::Settings;
use pier_core::error::CoolifyError;
use pier_ssh::docker;
use pier_ssh::ssh_client::SshClient;
use pier_core::infra::validation;
use crate::services::site_manager;

use std::path::Path;

pub async fn execute(
    config_path: &Path,
    site_name: &str,
    enable: bool,
    disable: bool,
    _status: bool,
) -> std::result::Result<(), CoolifyError> {
    let settings = Settings::load(config_path)?;
    let site = settings.get_site(site_name)?;
    validation::assert_site_ready(site)?;

    let stack_uuid = site.stack_uuid.as_deref().ok_or_else(|| {
        CoolifyError::Validation(format!("Sitio '{site_name}' no tiene stack_uuid"))
    })?;
    let target = settings.resolve_site_target(site)?;

    let mut ssh = SshClient::from_vps(&target.vps);
    ssh.connect().await?;

    let wp_container = docker::find_wordpress_container(&ssh, stack_uuid).await?;

    if enable {
        site_manager::set_debug_mode(&ssh, &wp_container, true).await?;
        println!("WP_DEBUG activado en '{site_name}'.");
    } else if disable {
        site_manager::set_debug_mode(&ssh, &wp_container, false).await?;
        println!("WP_DEBUG desactivado en '{site_name}'.");
    } else {
        /* Status por defecto */
        let result = docker::docker_exec(
            &ssh,
            &wp_container,
            "grep 'WP_DEBUG' /var/www/html/wp-config.php 2>/dev/null || echo 'WP_DEBUG no encontrado'",
        )
        .await?;
        println!("{}", result.stdout.trim());
    }

    Ok(())
}
