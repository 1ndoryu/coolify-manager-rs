/*
 * [F8] Comando: deploy-theme
 * Despliega o actualiza el tema Glory en un sitio existente.
 * Pre-deploy: backup automatico del sitio (salvo --skip-backup).
 * Post-deploy: health check de TODOS los sitios del servidor.
 */

use crate::config::Settings;
use crate::domain::{BackupTier, SmtpConfig};
use crate::error::CoolifyError;
use crate::infra::docker;
use crate::infra::ssh_client::SshClient;
use crate::infra::validation;
use crate::services::{backup_manager, health_manager, theme_manager};

use std::path::Path;

/* Params del comando deploy-theme (119A-6). Estructura Copy: `= *p` sin mover. */
#[derive(Clone, Copy)]
pub struct ParamsDeployTheme<'a> {
    pub config_path: &'a Path,
    pub site_name: &'a str,
    pub glory_branch: Option<&'a str>,
    pub library_branch: Option<&'a str>,
    pub update: bool,
    pub skip_react: bool,
    pub force: bool,
    pub skip_backup: bool,
}

/* [104A-46] Rust template no usa el flujo WordPress (git pull dentro del contenedor).
 * [154A-7] Tanto --update como deploy completo usan deploy-service (zero-downtime):
 * build imagen nueva en paralelo mientras el contenedor viejo sigue sirviendo,
 * luego swap rápido (~2-5s). Antes, --update usaba redeploy (STOP+START = 3-10min downtime).
 * (119A-6: extraído de execute para bajar del límite funcion-larga.) */
async fn delegar_template_rust(
    config_path: &Path,
    site_name: &str,
    template: &crate::domain::StackTemplate,
    update: bool,
    skip_backup: bool,
) -> Option<std::result::Result<(), CoolifyError>> {
    if *template != crate::domain::StackTemplate::Rust {
        return None;
    }
    if update {
        println!(
            "Sitio '{site_name}' es template Rust — usando deploy-service zero-downtime (build paralelo + swap)..."
        );
    } else {
        println!(
            "Sitio '{site_name}' es template Rust — usando deploy-service (build completo)..."
        );
    }
    Some(
        crate::commands::deploy_service::execute(
            config_path,
            site_name,
            false,
            false,
            false,
            skip_backup,
            None,
        )
        .await,
    )
}

pub async fn execute(p: &ParamsDeployTheme<'_>) -> std::result::Result<(), CoolifyError> {
    let ParamsDeployTheme {
        config_path,
        site_name,
        glory_branch,
        library_branch,
        update,
        skip_react,
        force,
        skip_backup,
    } = *p;
    let settings = Settings::load(config_path)?;
    let site = settings.get_site(site_name)?;
    validation::assert_site_ready(site)?;

    /* [104A-46] Rust template no usa el flujo WordPress (git pull dentro del contenedor). */
    if let Some(resultado) =
        delegar_template_rust(config_path, site_name, &site.template, update, skip_backup).await
    {
        return resultado;
    }

    /* [F2] Safety check: verificar que todos los sitios del servidor existen en Coolify */
    println!("Verificando estado de sitios en Coolify...");
    validation::pre_deploy_safety_check(&settings, site_name).await?;

    let glory_branch = glory_branch.unwrap_or(&site.glory_branch);
    let library_branch = library_branch.unwrap_or(&site.library_branch);
    let stack_uuid = site.stack_uuid.as_deref().ok_or_else(|| {
        CoolifyError::Validation(format!("Sitio '{site_name}' no tiene stack_uuid"))
    })?;
    let target = settings.resolve_site_target(site)?;

    let mut ssh = SshClient::from_vps(&target.vps);
    ssh.connect().await?;

    /* [F8] Backup automatico pre-deploy — protege contra desastres.
     * Si falla el backup, el deploy se cancela (salvo --skip-backup). */
    if !skip_backup && site.backup_policy.enabled {
        println!("Creando backup pre-deploy de '{site_name}'...");
        /* [19AA-6] Mismo reintento y tolerancia que deploy-service ante una app en bucle. */
        match crate::services::backup_tolerancia::con_reintento_por_bucle(
            crate::services::backup_tolerancia::ESPERA_REINTENTO,
            || {
                backup_manager::create_site_backup(
                    &settings,
                    config_path,
                    site,
                    &ssh,
                    BackupTier::Manual,
                    Some("pre-deploy"),
                )
            },
        )
        .await
        {
            Ok(manifest) => {
                println!(
                    "Backup pre-deploy creado: {} ({} artifacts)",
                    manifest.backup_id,
                    manifest.artifacts.len()
                );
            }
            Err(error)
                if crate::services::backup_tolerancia::es_error_contenedor_inestable(&error) =>
            {
                crate::services::backup_tolerancia::avisar_sin_backup_db("deploy", &error);
            }
            Err(error) => {
                tracing::warn!("Backup pre-deploy fallo: {error}");
                println!("ADVERTENCIA: Backup pre-deploy fallo: {error}");
                println!("Usa --skip-backup para forzar deploy sin backup.");
                return Err(error);
            }
        }
    } else if !skip_backup {
        tracing::info!("Backups deshabilitados para '{site_name}', saltando backup pre-deploy");
    }

    let wp_container = docker::find_wordpress_container(&ssh, stack_uuid).await?;

    let effective_smtp: Option<SmtpConfig> = site
        .smtp_config
        .clone()
        .or_else(|| settings.smtp.as_ref().map(|s| s.as_smtp_config()));

    /* [CM-DEPLOY-TEMA-ACTIVO] Se despliega al tema que WordPress sirve de verdad.
     * `themeName` de settings.json es una suposicion y puede apuntar a un
     * directorio que WP no carga (caso guillermo: 'glorytemplate' configurado,
     * 'glory' activo): el deploy terminaria en verde sin publicar nada. */
    let tema_activo =
        theme_manager::resolver_tema_activo(&ssh, &wp_container, &site.theme_name).await;
    let tema_activo = tema_activo.as_str();

    let params_tema = ActualizarTema {
        settings: &settings,
        site,
        ssh: &ssh,
        wp_container: &wp_container,
        stack_uuid,
        glory_branch,
        library_branch,
        skip_react,
        force,
        effective_smtp: effective_smtp.as_ref(),
        theme_name: tema_activo,
    };
    desplegar_tema(&params_tema, update).await?;

    println!("Tema desplegado exitosamente en '{site_name}'.");

    verificar_salud_colateral(&settings, site_name, &target, &ssh).await?;

    Ok(())
}

/* Elige entre instalar el tema entero o actualizarlo (git pull + build).
 * [CM-DEPLOY-TEMA-ACTIVO] Ambos caminos reciben el tema YA resuelto. */
async fn desplegar_tema(
    p: &ActualizarTema<'_>,
    update: bool,
) -> std::result::Result<(), CoolifyError> {
    if update {
        return deploy_actualizar(p).await;
    }
    theme_manager::install_glory_theme(
        p.ssh,
        p.wp_container,
        &p.settings.glory,
        p.glory_branch,
        p.library_branch,
        p.theme_name,
        p.skip_react,
    )
    .await
}

/* Rama --update: git pull del tema + Glory con rollback ante fallo. */
struct ActualizarTema<'a> {
    settings: &'a Settings,
    site: &'a crate::domain::SiteConfig,
    ssh: &'a SshClient,
    wp_container: &'a str,
    stack_uuid: &'a str,
    glory_branch: &'a str,
    library_branch: &'a str,
    skip_react: bool,
    force: bool,
    effective_smtp: Option<&'a SmtpConfig>,
    /* Tema resuelto desde WordPress (CM-DEPLOY-TEMA-ACTIVO), no el configurado. */
    theme_name: &'a str,
}

async fn deploy_actualizar(p: &ActualizarTema<'_>) -> std::result::Result<(), CoolifyError> {
    let theme_dir = format!("/var/www/html/wp-content/themes/{}", p.theme_name);
    let glory_dir = format!("{}/Glory", theme_dir);

    let previous_git = docker::docker_exec(
        p.ssh,
        p.wp_container,
        &format!("cd {} && git rev-parse HEAD", theme_dir),
    )
    .await
    .ok()
    .map(|result| result.stdout.trim().to_string())
    .filter(|hash| !hash.is_empty());

    let previous_glory_git = docker::docker_exec(
        p.ssh,
        p.wp_container,
        &format!("cd {} && git rev-parse HEAD 2>/dev/null", glory_dir),
    )
    .await
    .ok()
    .map(|result| result.stdout.trim().to_string())
    .filter(|hash| !hash.is_empty());

    let update_result =
        theme_manager::update_glory_theme(&theme_manager::ParamsActualizacionTema {
            ssh: p.ssh,
            container_id: p.wp_container,
            stack_uuid: p.stack_uuid,
            glory_config: &p.settings.glory,
            glory_branch: p.glory_branch,
            library_branch: p.library_branch,
            theme_name: p.theme_name,
            skip_react: p.skip_react,
            force: p.force,
            php_config: p.site.php_config.as_ref(),
            smtp_config: p.effective_smtp,
            disable_wp_cron: p.site.disable_wp_cron,
        })
        .await;

    if let Err(error) = update_result {
        revertir_ante_fallo(
            p.ssh,
            p.wp_container,
            &theme_dir,
            &glory_dir,
            previous_git.as_deref(),
            previous_glory_git.as_deref(),
        )
        .await;
        return Err(error);
    }

    if let Err(error) = health_manager::assert_site_healthy(p.settings, p.site, p.ssh).await {
        revertir_ante_fallo(
            p.ssh,
            p.wp_container,
            &theme_dir,
            &glory_dir,
            previous_git.as_deref(),
            previous_glory_git.as_deref(),
        )
        .await;
        return Err(error);
    }

    /* QL11: Reportar cambios git despues de deploy exitoso */
    reportar_cambios_git(
        p.ssh,
        p.wp_container,
        &theme_dir,
        &glory_dir,
        previous_git.as_deref(),
        previous_glory_git.as_deref(),
    )
    .await;
    Ok(())
}

/* Reporta cambios git y hace rollback de ambos repositorios ante un fallo. */
async fn revertir_ante_fallo(
    ssh: &SshClient,
    wp_container: &str,
    theme_dir: &str,
    glory_dir: &str,
    previous_git: Option<&str>,
    previous_glory_git: Option<&str>,
) {
    reportar_cambios_git(
        ssh,
        wp_container,
        theme_dir,
        glory_dir,
        previous_git,
        previous_glory_git,
    )
    .await;
    rollback_repositorios(
        ssh,
        wp_container,
        theme_dir,
        glory_dir,
        previous_git,
        previous_glory_git,
    )
    .await;
}

/* [F7] Health check de TODOS los demas sitios del mismo servidor.
 * Previene el escenario donde deployar un sitio rompe otros silenciosamente. */
async fn verificar_salud_colateral(
    settings: &Settings,
    site_name: &str,
    target: &crate::config::DeploymentTargetConfig,
    ssh: &SshClient,
) -> std::result::Result<(), CoolifyError> {
    println!("Verificando salud de los demas sitios del servidor...");
    let mut unhealthy_sites = Vec::new();
    for other_site in &settings.sitios {
        chequear_sitio_colateral(
            settings,
            site_name,
            &target.vps.ip,
            ssh,
            other_site,
            &mut unhealthy_sites,
        )
        .await;
    }
    if !unhealthy_sites.is_empty() {
        println!(
            "\nADVERTENCIA: {} sitio(s) no saludable(s) tras el deploy: {}",
            unhealthy_sites.len(),
            unhealthy_sites.join(", ")
        );
    }

    Ok(())
}

/* Health check de un sitio colateral: acumula su nombre si no esta sano. */
async fn chequear_sitio_colateral(
    settings: &Settings,
    site_name: &str,
    target_ip: &str,
    ssh: &SshClient,
    other_site: &crate::domain::SiteConfig,
    unhealthy_sites: &mut Vec<String>,
) {
    if other_site.nombre == site_name {
        return;
    }
    /* Solo chequear sitios del mismo target/servidor */
    let other_target = match settings.resolve_site_target(other_site) {
        Ok(t) => t,
        Err(_) => return,
    };
    if other_target.vps.ip != target_ip {
        return;
    }
    match health_manager::run_site_health_check(settings, other_site, ssh).await {
        Ok(report) if report.healthy() => {
            println!("  {} — OK", other_site.nombre);
        }
        Ok(report) => {
            let issues = report.details.join(", ");
            println!("  {} — FALLO: {}", other_site.nombre, issues);
            unhealthy_sites.push(other_site.nombre.clone());
        }
        Err(e) => {
            println!("  {} — ERROR: {}", other_site.nombre, e);
            unhealthy_sites.push(other_site.nombre.clone());
        }
    }
}

/* [F10] Rollback completo: revierte git Y reinstala dependencias + rebuild.
 * Sin reinstalar deps, el rollback deja el sitio con vendor/node_modules del
 * codigo nuevo pero fuentes del codigo viejo — peor que antes del deploy. */
async fn rollback_repositorios(
    ssh: &SshClient,
    container: &str,
    theme_dir: &str,
    glory_dir: &str,
    prev_theme: Option<&str>,
    prev_glory: Option<&str>,
) {
    if let Some(commit) = prev_theme {
        let rollback = format!("cd {} && git reset --hard {}", theme_dir, commit);
        match docker::docker_exec(ssh, container, &rollback).await {
            Ok(result) if result.success() => {
                tracing::info!("Rollback del tema aplicado a {}", commit)
            }
            Ok(result) => tracing::warn!("Rollback del tema fallo: {}", result.stderr),
            Err(error) => tracing::warn!("Rollback del tema no pudo ejecutarse: {error}"),
        }
    }

    if let Some(commit) = prev_glory {
        let rollback = format!("cd {} && git reset --hard {}", glory_dir, commit);
        match docker::docker_exec(ssh, container, &rollback).await {
            Ok(result) if result.success() => {
                tracing::info!("Rollback de Glory aplicado a {}", commit)
            }
            Ok(result) => tracing::warn!("Rollback de Glory fallo: {}", result.stderr),
            Err(error) => tracing::warn!("Rollback de Glory no pudo ejecutarse: {error}"),
        }
    }

    /* Reinstalar dependencias con el codigo revertido */
    tracing::info!("Reinstalando dependencias tras rollback...");
    let composer_cmd = format!(
        "cd {theme_dir} && composer install --no-dev --optimize-autoloader --no-interaction 2>&1"
    );
    if let Ok(r) = docker::docker_exec(ssh, container, &composer_cmd).await {
        if r.success() {
            tracing::info!("Composer reinstalado tras rollback");
        } else {
            tracing::warn!("Composer install fallo en rollback: {}", r.stderr);
        }
    }

    let npm_cmd =
        format!("cd {theme_dir} && npm install --no-audit --no-fund 2>&1 && npm run build 2>&1");
    if let Ok(r) = docker::docker_exec(ssh, container, &npm_cmd).await {
        if r.success() {
            tracing::info!("npm install + build completado tras rollback");
        } else {
            tracing::warn!("npm build fallo en rollback: {}", r.stderr);
        }
    }
}

/* QL11: Muestra resumen de cambios git al usuario despues de deploy.
 * Compara hashes antes/despues para tema y libreria Glory. */
async fn reportar_cambios_git(
    ssh: &SshClient,
    container: &str,
    theme_dir: &str,
    glory_dir: &str,
    prev_theme: Option<&str>,
    prev_glory: Option<&str>,
) {
    println!("\n--- Cambios Git ---");

    /* Tema principal */
    let new_theme = docker::docker_exec(
        ssh,
        container,
        &format!("cd {} && git rev-parse HEAD", theme_dir),
    )
    .await
    .ok()
    .map(|r| r.stdout.trim().to_string())
    .filter(|h| !h.is_empty());

    match (prev_theme, new_theme.as_deref()) {
        (Some(antes), Some(despues)) if antes != despues => {
            println!(
                "Tema: {} -> {}",
                &antes[..8.min(antes.len())],
                &despues[..8.min(despues.len())]
            );
            if let Ok(log) = docker::docker_exec(
                ssh,
                container,
                &format!(
                    "cd {} && git log --oneline --stat {}..{}",
                    theme_dir, antes, despues
                ),
            )
            .await
            {
                if !log.stdout.trim().is_empty() {
                    println!("{}", log.stdout.trim());
                }
            }
        }
        (Some(_), Some(_)) => println!("Tema: sin cambios"),
        _ => println!("Tema: hash anterior no disponible"),
    }

    /* Libreria Glory */
    let new_glory = docker::docker_exec(
        ssh,
        container,
        &format!("cd {} && git rev-parse HEAD 2>/dev/null", glory_dir),
    )
    .await
    .ok()
    .map(|r| r.stdout.trim().to_string())
    .filter(|h| !h.is_empty());

    match (prev_glory, new_glory.as_deref()) {
        (Some(antes), Some(despues)) if antes != despues => {
            println!(
                "Glory: {} -> {}",
                &antes[..8.min(antes.len())],
                &despues[..8.min(despues.len())]
            );
            if let Ok(log) = docker::docker_exec(
                ssh,
                container,
                &format!(
                    "cd {} && git log --oneline --stat {}..{}",
                    glory_dir, antes, despues
                ),
            )
            .await
            {
                if !log.stdout.trim().is_empty() {
                    println!("{}", log.stdout.trim());
                }
            }
        }
        (Some(_), Some(_)) => println!("Glory: sin cambios"),
        _ => println!("Glory: hash anterior no disponible"),
    }

    println!("-------------------");
}
