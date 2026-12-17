/* Bloque extraido a modulo propio para mantener el archivo bajo el tope de lineas. */
use super::*;

pub(crate) fn create_backup_archive(
    source_dir: &Path,
    archive_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    let backup_name = source_dir
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| {
            CoolifyError::Validation(format!("Ruta de backup invalida: {}", source_dir.display()))
        })?;
    let archive_file = File::create(archive_path)?;
    let encoder = GzEncoder::new(archive_file, Compression::default());
    let mut builder = Builder::new(encoder);
    builder.append_dir_all(backup_name, source_dir)?;
    builder.finish()?;
    Ok(())
}

pub(crate) fn extract_backup_archive(
    archive_path: &Path,
    destination_root: &Path,
) -> std::result::Result<(), CoolifyError> {
    let archive_file = File::open(archive_path)?;
    let decoder = GzDecoder::new(archive_file);
    let mut archive = Archive::new(decoder);
    archive.unpack(destination_root)?;
    Ok(())
}

/// Poda backups antiguos en el almacenamiento remoto segun la politica de retencion del sitio.
/// Los nombres de archivo contienen timestamp (YYYYmmdd_HHMMSS), se ordenan desc y se conservan los N mas recientes.
pub(crate) async fn prune_retention(
    remote_client: &RemoteClient,
    site: &SiteConfig,
    tier: &BackupTier,
) -> std::result::Result<(), CoolifyError> {
    let keep = match tier {
        BackupTier::Daily => site.backup_policy.daily_keep,
        BackupTier::Weekly => site.backup_policy.weekly_keep,
        BackupTier::Manual => return Ok(()),
    };

    let tier_name = tier.to_string();
    let files = remote_client
        .list_tier_files(&site.nombre, &tier_name)
        .await?;

    /* Los archivos ya vienen ordenados desc por nombre (timestamp). Eliminar los que sobran. */
    let to_delete: Vec<_> = files.into_iter().skip(keep).collect();
    for (file_id, name) in &to_delete {
        tracing::info!("Eliminando backup antiguo: {name} (id: {file_id})");
        remote_client.delete_file(file_id).await?;
    }

    if !to_delete.is_empty() {
        println!(
            "Retencion: eliminados {} backup(s) antiguos del tier {tier_name}",
            to_delete.len()
        );
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)] // Firma común de los exportadores de copias del módulo.
pub(crate) async fn export_database_binding(
    _settings: &Settings,
    _site: &SiteConfig,
    ssh: &SshClient,
    app_container: &str,
    db_container: &str,
    engine: DatabaseEngine,
    _logical_name: &str,
    output_file: &Path,
) -> std::result::Result<(), CoolifyError> {
    match engine {
        DatabaseEngine::Mariadb => {
            let (db_name, db_user, db_password) =
                database_manager::resolve_wordpress_credentials(ssh, app_container).await?;
            database_manager::export_database(
                ssh,
                db_container,
                &db_name,
                &db_user,
                &db_password,
                output_file,
            )
            .await
        }
        DatabaseEngine::Postgres => {
            let (db_name, db_user, db_password) =
                database_manager::resolve_postgres_credentials(ssh, app_container).await?;
            database_manager::export_postgres_database(
                ssh,
                db_container,
                &db_name,
                &db_user,
                &db_password,
                output_file,
            )
            .await
        }
    }
}

#[allow(clippy::too_many_arguments)] // Firma común de los restauradores de copias del módulo.
pub(crate) async fn restore_database_artifact(
    _settings: &Settings,
    _site: &SiteConfig,
    ssh: &SshClient,
    app_container: &str,
    caps: &site_capabilities::SiteCapabilities,
    stack_uuid: &str,
    artifact: &BackupArtifact,
    local_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    let binding = caps
        .database_bindings
        .iter()
        .find(|candidate| candidate.logical_name == artifact.logical_name)
        .ok_or_else(|| {
            CoolifyError::Validation(format!(
                "No existe binding DB para '{}'",
                artifact.logical_name
            ))
        })?;
    let db_container = caps
        .resolve_database_container(ssh, stack_uuid, binding)
        .await?;
    match binding.engine {
        DatabaseEngine::Mariadb => {
            let (db_name, db_user, db_password) =
                database_manager::resolve_wordpress_credentials(ssh, app_container).await?;
            database_manager::import_database(
                ssh,
                &db_container,
                local_path,
                &db_name,
                &db_user,
                &db_password,
            )
            .await
        }
        DatabaseEngine::Postgres => {
            let (db_name, db_user, db_password) =
                database_manager::resolve_postgres_credentials(ssh, app_container).await?;
            database_manager::import_postgres_database(
                ssh,
                &db_container,
                local_path,
                &db_name,
                &db_user,
                &db_password,
            )
            .await
        }
    }
}

pub(crate) async fn archive_container_path(
    ssh: &SshClient,
    container_id: &str,
    source_path: &str,
    local_output: &Path,
) -> std::result::Result<(), CoolifyError> {
    let remote_archive = format!("/tmp/cm_backup_{}.tar.gz", sanitize_path_name(source_path));
    let stripped = source_path.trim_start_matches('/');
    let command = format!(
        "test -e {path} && tar --warning=no-file-changed -czf {archive} -C / {stripped}",
        path = source_path,
        archive = remote_archive,
        stripped = stripped,
    );
    let result = docker::docker_exec(ssh, container_id, &command).await?;
    if !result.success() {
        return Err(CoolifyError::Docker {
            exit_code: result.exit_code,
            stderr: format!("No se pudo empaquetar '{source_path}': {}", result.stderr),
        });
    }
    docker::copy_from_container(ssh, container_id, &remote_archive, local_output).await?;
    let _ = docker::docker_exec(ssh, container_id, &format!("rm -f {remote_archive}")).await;
    Ok(())
}

pub(crate) async fn restore_archive_to_container(
    ssh: &SshClient,
    container_id: &str,
    local_archive: &Path,
    target_path: &str,
) -> std::result::Result<(), CoolifyError> {
    let remote_archive = format!("/tmp/cm_restore_{}.tar.gz", sanitize_path_name(target_path));
    docker::copy_to_container(ssh, local_archive, container_id, &remote_archive).await?;
    let command = format!(
        "mkdir -p {target_parent} && tar -xzf {archive} -C / && rm -f {archive}",
        target_parent = parent_dir(target_path),
        archive = remote_archive,
    );
    let result = docker::docker_exec(ssh, container_id, &command).await?;
    if !result.success() {
        return Err(CoolifyError::Docker {
            exit_code: result.exit_code,
            stderr: format!("No se pudo restaurar '{target_path}': {}", result.stderr),
        });
    }
    Ok(())
}

pub(crate) fn parent_dir(path: &str) -> String {
    Path::new(path)
        .parent()
        .map(|parent| parent.display().to_string())
        .unwrap_or_else(|| "/".to_string())
}

pub(crate) fn hash_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut value = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut value, "{:02x}", byte);
    }
    value
}

