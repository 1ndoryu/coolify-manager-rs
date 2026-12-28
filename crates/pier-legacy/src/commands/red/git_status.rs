/*
 * Comando: git-status
 * Muestra estado de Git en el tema Glory del contenedor remoto.
 */

use pier_core::config::Settings;
use pier_core::error::CoolifyError;
use pier_ssh::docker;
use pier_ssh::ssh_client::SshClient;
use pier_core::infra::validation;
use pier_host::services::site_capabilities;

use std::path::Path;

pub async fn execute(config_path: &Path, site_name: &str) -> std::result::Result<(), CoolifyError> {
    let settings = Settings::load(config_path)?;
    let site = settings.get_site(site_name)?;
    validation::assert_site_ready(site)?;

    let capabilities = site_capabilities::resolve(site);
    if !capabilities.supports_theme_git {
        println!(
            "git-status no aplica a '{}' (template {:?}): este stack no contiene tema WordPress con repos Git remotos. Usa git status en el repositorio fuente y deploy/redeploy para publicar cambios.",
            site.nombre, site.template
        );
        return Ok(());
    }

    let stack_uuid = site.stack_uuid.as_deref().ok_or_else(|| {
        CoolifyError::Validation(format!("Sitio '{site_name}' no tiene stack_uuid"))
    })?;
    let target = settings.resolve_site_target(site)?;

    let mut ssh = SshClient::from_vps(&target.vps);
    ssh.connect().await?;

    let wp_container = docker::find_wordpress_container(&ssh, stack_uuid).await?;

    /* [CM-DEPLOY-TEMA-ACTIVO] Estado del tema que WordPress sirve, no del configurado:
     * si difieren, el configurado es un directorio que nadie carga. */
    let tema_activo =
        crate::services::theme_manager::resolver_tema_activo(&ssh, &wp_container, &site.theme_name)
            .await;
    let theme_dir = format!("/var/www/html/wp-content/themes/{tema_activo}");
    let glory_dir = format!("{theme_dir}/Glory");

    println!("=== Tema ({tema_activo}) ===");
    let script = format!(
        "cd {theme_dir} && git config --global --add safe.directory {theme_dir} 2>/dev/null; echo 'Branch:' $(git rev-parse --abbrev-ref HEAD) && echo 'Commit:' $(git log -1 --format='%h %s (%cr)') && echo '---' && git status --short",
        theme_dir = theme_dir
    );
    let result = docker::docker_exec(&ssh, &wp_container, &script).await?;
    println!("{}", result.stdout.trim());
    if !result.stderr.is_empty() && !result.stderr.contains("safe.directory") {
        eprintln!("{}", result.stderr.trim());
    }

    /* Estado de la libreria Glory */
    println!("\n=== Libreria Glory ===");
    let script = format!(
        "cd {glory_dir} && git config --global --add safe.directory {glory_dir} 2>/dev/null; echo 'Branch:' $(git rev-parse --abbrev-ref HEAD) && echo 'Commit:' $(git log -1 --format='%h %s (%cr)') && echo '---' && git status --short",
        glory_dir = glory_dir
    );
    let result = docker::docker_exec(&ssh, &wp_container, &script).await?;
    println!("{}", result.stdout.trim());

    Ok(())
}
