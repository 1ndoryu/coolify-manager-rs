use pier_core::config::Settings;
use pier_core::error::CoolifyError;
use pier_ssh::docker;
use pier_ssh::ssh_client::SshClient;
use pier_core::infra::template_engine;
use pier_core::infra::validation;
use crate::services::wordpress_security_manager;

use std::path::Path;

pub async fn execute(
    config_path: &Path,
    site_name: &str,
    audit: bool,
    user: Option<&str>,
    password: Option<&str>,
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

    if audit || user.is_none() {
        let report =
            wordpress_security_manager::audit_wordpress_security(&ssh, &wp_container).await?;
        println!("debug_enabled={} file_editor_disabled={} force_ssl_admin={} default_admin={} admins={}", report.debug_enabled, report.file_editor_disabled, report.force_ssl_admin, report.has_default_admin_username, report.administrator_count);
        for recommendation in report.recommendations {
            println!("- {recommendation}");
        }
    }

    if let Some(username) = user {
        let generada = password.is_none();
        let generated_password;
        let password = match password {
            Some(value) => value,
            None => {
                generated_password = template_engine::generate_password(24);
                generated_password.as_str()
            }
        };
        wordpress_security_manager::rotate_admin_password(&ssh, &wp_container, username, password)
            .await?;
        /* [PR-008] La password nunca se imprime en claro. */
        println!(
            "Password admin actualizada para '{}': {}{}",
            username,
            pier_core::infra::secrets::mask_secret(password),
            if generada { " (generada; no se muestra en claro)" } else { "" }
        );
    }

    Ok(())
}
