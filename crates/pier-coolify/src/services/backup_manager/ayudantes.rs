/* Split 119A-5 de backup_manager.rs — ayudantes locales/remotos y materializacion.
 * Codigo verbatim del original (lineas 642-793 + 1103-1468); solo cambia visibilidad. */

use super::tipos::{BackupArtifact, BackupManifest, RemoteClient, MANIFEST_FILE};
use pier_core::config::{RemoteBackupConfig, Settings};
use pier_core::domain::{BackupTier, DatabaseEngine, SiteConfig};
use pier_core::error::CoolifyError;
use pier_ssh::docker;
use pier_core::infra::google_drive::GoogleDriveClient;
use pier_ssh::ssh_backup::SshBackupClient;
use pier_ssh::ssh_client::SshClient;
use pier_core::infra::validation;
use crate::services::database_manager;
use pier_host::services::site_capabilities;

use chrono::Local;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use sha2::{Digest, Sha256};
use std::fs;
use std::fs::File;
use std::path::{Path, PathBuf};
use tar::{Archive, Builder};

#[path = "ayudantes_parte.rs"]
mod ayudantes_parte;
pub(super) use ayudantes_parte::*;

pub(super) fn resolve_backup_root(settings: &Settings, config_path: &Path) -> PathBuf {
    let relative = PathBuf::from(&settings.backup_storage.local_dir);
    if relative.is_absolute() {
        return relative;
    }
    /* [119A-5] canonicalize: local_dir de config; se rechaza traversal `..`. */
    if validation::validar_ruta_relativa(&settings.backup_storage.local_dir, "backup").is_err() {
        return config_path
            .parent()
            .unwrap_or(Path::new("."))
            .join("backups");
    }
    let base = config_path.parent().unwrap_or(Path::new("."));
    /* [119A-5] canonicalize: unir_relativo_seguro valida + canonicalize + starts_with. */
    let joined =
        validation::unir_relativo_seguro(base, &settings.backup_storage.local_dir, "backup")
            .unwrap_or_else(|_| base.join("backups"));
    /* canonicalize cuando existe para normalizar el root. */
    if let (Ok(canon_base), Ok(canon_joined)) = (base.canonicalize(), joined.canonicalize()) {
        if canon_joined.starts_with(&canon_base) {
            return canon_joined;
        }
    }
    joined
}

pub(super) fn build_backup_id(label: Option<&str>) -> String {
    let base = Local::now().format("%Y%m%d_%H%M%S").to_string();
    match label {
        Some(value) if !value.trim().is_empty() => {
            format!("{}-{}", base, sanitize_path_name(value))
        }
        _ => base,
    }
}

pub(super) fn sanitize_path_name(value: &str) -> String {
    value
        .chars()
        .map(|character| match character {
            'a'..='z' | 'A'..='Z' | '0'..='9' => character,
            _ => '_',
        })
        .collect::<String>()
        .trim_matches('_')
        .to_string()
}

#[allow(dead_code)] // Lo usarán los comandos de manifiesto; hoy no tiene llamadas.
pub(super) fn write_manifest(
    directory: &Path,
    manifest: &BackupManifest,
) -> std::result::Result<(), CoolifyError> {
    let json = serde_json::to_string_pretty(manifest).map_err(|error| {
        CoolifyError::Validation(format!("No se pudo serializar manifiesto: {error}"))
    })?;
    fs::write(directory.join(MANIFEST_FILE), json)?;
    Ok(())
}

pub(super) fn read_manifest(path: &Path) -> std::result::Result<BackupManifest, CoolifyError> {
    let content = fs::read_to_string(path)?;
    serde_json::from_str(&content).map_err(|error| {
        CoolifyError::Validation(format!("Manifiesto invalido '{}': {error}", path.display()))
    })
}

pub(super) fn build_artifact(
    kind: &str,
    logical_name: &str,
    file_path: &Path,
    original_path: Option<String>,
) -> std::result::Result<BackupArtifact, CoolifyError> {
    let bytes = fs::read(file_path)?;
    let size_bytes = bytes.len() as u64;
    let sha256 = hash_bytes(&bytes);
    Ok(BackupArtifact {
        kind: kind.to_string(),
        logical_name: logical_name.to_string(),
        relative_path: file_path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .ok_or_else(|| {
                CoolifyError::Validation(format!("Ruta invalida: {}", file_path.display()))
            })?,
        original_path,
        size_bytes,
        sha256,
    })
}

pub(super) fn validate_backup_dir(
    directory: &Path,
    manifest: &BackupManifest,
) -> std::result::Result<(), CoolifyError> {
    if manifest.artifacts.is_empty() {
        return Err(CoolifyError::Validation("Backup sin artifacts".to_string()));
    }

    for artifact in &manifest.artifacts {
        /* [119A-5] canonicalize: relative_path validado antes de leer. */
        let artifact_path =
            validation::unir_relativo_seguro(directory, &artifact.relative_path, "backup")?;
        if !artifact_path.exists() {
            return Err(CoolifyError::Validation(format!(
                "Artifacto faltante: {}",
                artifact.relative_path
            )));
        }
        let bytes = fs::read(&artifact_path)?;
        if bytes.is_empty() {
            return Err(CoolifyError::Validation(format!(
                "Artifacto vacio: {}",
                artifact.relative_path
            )));
        }
        let actual_hash = hash_bytes(&bytes);
        if actual_hash != artifact.sha256 {
            return Err(CoolifyError::Validation(format!(
                "Checksum invalido en {}",
                artifact.relative_path
            )));
        }
    }

    Ok(())
}

/* [N1] Construye el cliente remoto segun la configuracion de backupStorage.
 * Soporta Google Drive (legacy) y SSH VPS (recomendado). */
pub(super) async fn build_remote_client(
    settings: &Settings,
    config_path: &Path,
) -> std::result::Result<RemoteClient, CoolifyError> {
    let remote = settings.backup_storage.remote.as_ref().ok_or_else(|| {
        CoolifyError::Validation(
            "No hay configuracion remota de backup en settings.json (backupStorage.remote)"
                .to_string(),
        )
    })?;
    match remote {
        RemoteBackupConfig::GoogleDrive(config) => {
            let client = GoogleDriveClient::new(config_path, config)?;
            Ok(RemoteClient::GoogleDrive(client))
        }
        RemoteBackupConfig::SshRemote(config) => {
            let client = SshBackupClient::new(config).await?;
            Ok(RemoteClient::SshRemote(client))
        }
    }
}

/* Construye un BackupArtifact computando hash y tamaño en VPS1 (sin descargar a local). */
pub(super) async fn build_remote_artifact(
    ssh: &SshClient,
    kind: &str,
    logical_name: &str,
    host_path: &str,
    original_path: Option<String>,
) -> std::result::Result<BackupArtifact, CoolifyError> {
    let hash_result = ssh
        .execute(&format!("sha256sum '{}' | awk '{{print $1}}'", host_path))
        .await?;
    let size_result = ssh.execute(&format!("stat -c%s '{}'", host_path)).await?;

    let sha256 = hash_result.stdout.trim().to_string();
    let size_bytes: u64 = size_result.stdout.trim().parse().map_err(|_| {
        CoolifyError::Validation(format!(
            "No se pudo obtener tamano de VPS1:{}: {}",
            host_path,
            size_result.stdout.trim()
        ))
    })?;

    if sha256.is_empty() || size_bytes == 0 {
        return Err(CoolifyError::Validation(format!(
            "Artifact vacio o sin hash en VPS1:{}",
            host_path,
        )));
    }

    let file_name = host_path
        .rsplit('/')
        .next()
        .unwrap_or(host_path)
        .to_string();

    tracing::info!(
        "Artifact server-side: {} ({:.1} MB, sha256={}...)",
        file_name,
        size_bytes as f64 / 1_048_576.0,
        &sha256[..sha256.len().min(12)]
    );

    Ok(BackupArtifact {
        kind: kind.to_string(),
        logical_name: logical_name.to_string(),
        relative_path: file_name,
        original_path,
        size_bytes,
        sha256,
    })
}

pub(super) fn cleanup_dir(path: &Path) -> std::result::Result<(), std::io::Error> {
    if path.exists() {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

pub(super) async fn materialize_remote_backup(
    settings: &Settings,
    config_path: &Path,
    site_name: &str,
    backup_id: &str,
) -> std::result::Result<Option<PathBuf>, CoolifyError> {
    let client = build_remote_client(settings, config_path).await?;
    let backup_root = resolve_backup_root(settings, config_path);
    /* [119A-5] canonicalize: backup_id viene de CLI, se valida como segmento. */
    validation::validar_segmento_ruta(backup_id, "backup")?;
    let restore_name = format!(".restore-{backup_id}");
    validation::validar_segmento_ruta(&restore_name, "backup")?;
    let temp_root = validation::join_segmento_seguro(&backup_root, &restore_name, "backup")?;
    fs::create_dir_all(&temp_root)?;

    for tier in [BackupTier::Daily, BackupTier::Weekly, BackupTier::Manual] {
        let tier_name = tier.to_string();
        let archive_name = format!("{backup_id}.tar.gz");
        validation::validar_segmento_ruta(&archive_name, "backup")?;
        let archive_path = validation::join_segmento_seguro(&temp_root, &archive_name, "backup")?;

        if !client
            .download(site_name, &tier_name, backup_id, &archive_path)
            .await?
        {
            continue;
        }

        extract_backup_archive(&archive_path, &temp_root)?;
        let _ = fs::remove_file(&archive_path); // limpieza best-effort del archivo temporal

        let candidate = validation::join_segmento_seguro(&temp_root, backup_id, "backup")?;
        if candidate.exists() {
            return Ok(Some(candidate));
        }
    }

    let _ = cleanup_dir(&temp_root);
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_sanitize_path_name() {
        assert_eq!(
            sanitize_path_name("/var/www/html/wp-content"),
            "var_www_html_wp_content"
        );
        assert_eq!(sanitize_path_name("pre-restore"), "pre_restore");
    }

    #[test]
    fn test_hash_bytes_stable() {
        assert_eq!(
            hash_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_backup_archive_roundtrip() {
        let temp = tempdir().unwrap();
        let backup_dir = temp.path().join("20260315_000000-test");
        fs::create_dir_all(&backup_dir).unwrap();
        fs::write(backup_dir.join("manifest.json"), "{}").unwrap();
        fs::write(backup_dir.join("db-wordpress.sql"), "select 1;").unwrap();

        let archive_path = temp.path().join("backup.tar.gz");
        create_backup_archive(&backup_dir, &archive_path).unwrap();
        fs::remove_dir_all(&backup_dir).unwrap();
        extract_backup_archive(&archive_path, temp.path()).unwrap();

        assert!(backup_dir.join("manifest.json").exists());
        assert!(backup_dir.join("db-wordpress.sql").exists());
    }
}
