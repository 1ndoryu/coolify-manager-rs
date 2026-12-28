/*
 * Comando: exec-command
 * Ejecuta un comando bash o PHP dentro del contenedor del sitio.
 */

use pier_core::config::Settings;
use pier_core::error::CoolifyError;
use pier_ssh::docker;
use pier_ssh::ssh_client::SshClient;
use pier_core::infra::validation;

use std::path::Path;

pub async fn execute(
    config_path: &Path,
    site_name: &str,
    command: Option<&str>,
    php_code: Option<&str>,
    target: &str,
) -> std::result::Result<(), CoolifyError> {
    if command.is_none() && php_code.is_none() {
        return Err(CoolifyError::Validation(
            "Especifica --command o --php".into(),
        ));
    }

    let settings = Settings::load(config_path)?;
    let site = settings.get_site(site_name)?;
    validation::assert_site_ready(site)?;

    let stack_uuid = site.stack_uuid.as_deref().ok_or_else(|| {
        CoolifyError::Validation(format!("Sitio '{site_name}' no tiene stack_uuid"))
    })?;
    let target_config = settings.resolve_site_target(site)?;

    let mut ssh = SshClient::from_vps(&target_config.vps);
    ssh.connect().await?;

    /* [114A-6] Soporte para target 'app' (contenedor Rust/glory) y 'websocket' (Bun).
     * Sin esto, exec solo encontraba contenedores WordPress por defecto. */
    let container_id = match target {
        "site" => docker::find_site_container(&ssh, stack_uuid).await?,
        "mariadb" => docker::find_mariadb_container(&ssh, stack_uuid).await?,
        "postgres" => docker::find_postgres_container(&ssh, stack_uuid).await?,
        "app" => docker::find_app_container(&ssh, stack_uuid).await?,
        "websocket" => docker::find_websocket_container(&ssh, stack_uuid).await?,
        _ => docker::find_wordpress_container(&ssh, stack_uuid).await?,
    };

    let cmd = if let Some(php) = php_code {
        /* Ejecutar PHP inline */
        format!("echo '{}' | php", php.replace('\'', "'\\''"))
    } else {
        command
            .ok_or_else(|| CoolifyError::Validation("Especifica --command".into()))?
            .to_string()
    };

    let result = docker::docker_exec(&ssh, &container_id, &cmd).await?;

    if !result.stdout.is_empty() {
        print!("{}", result.stdout);
    }
    if !result.stderr.is_empty() {
        eprint!("{}", result.stderr);
    }

    if !result.success() {
        return Err(CoolifyError::Docker {
            exit_code: result.exit_code,
            stderr: "Comando fallo".into(),
        });
    }

    Ok(())
}
