/* Bloque extraido a modulo propio para mantener el archivo bajo el tope de lineas. */
use super::*;

/* [F10] Rollback completo: revierte git Y reinstala dependencias + rebuild.
 * Sin reinstalar deps, el rollback deja el sitio con vendor/node_modules del
 * codigo nuevo pero fuentes del codigo viejo — peor que antes del deploy. */
pub(super) async fn rollback_repositorios(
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
pub(super) async fn reportar_cambios_git(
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
            imprimir_log_git(ssh, container, theme_dir, antes, despues).await;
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
            imprimir_log_git(ssh, container, glory_dir, antes, despues).await;
        }
        (Some(_), Some(_)) => println!("Glory: sin cambios"),
        _ => println!("Glory: hash anterior no disponible"),
    }

    println!("-------------------");
}
async fn imprimir_log_git(
    ssh: &SshClient,
    container: &str,
    theme_dir: &str,
    antes: &str,
    despues: &str,
) {
    let cmd = format!("cd {} && git log --oneline --stat {}..{}", theme_dir, antes, despues);
    let Ok(log) = docker::docker_exec(ssh, container, &cmd).await else { return; };
    if !log.stdout.trim().is_empty() {
        println!("{}", log.stdout.trim());
    }
}

