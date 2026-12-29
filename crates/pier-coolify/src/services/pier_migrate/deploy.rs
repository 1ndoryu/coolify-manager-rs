/* Motor pier-migrate (PR-012): ejecucion de la migracion sobre SSH.
 *
 * El cliente sube el artefacto cuando el destino es nativo, ejecuta el script
 * determinista y parsea su salida (`MIGRATE_STATUS`, `REASON`, `FALTAN`,
 * `RELEASE_ID`, `PORT`, `PARALLEL_OK`, `SOURCE_STOPPED`, `DNS_CUT`,
 * `DATA_SHA256`, `ROLLED_BACK`). Un fallo con rollback se reporta como
 * `RolledBack`.
 */

use super::plantillas::build_migrate_script;
use super::tipos::{MigrateOutput, MigrateReport, MigrateSpec};
use super::validacion::parse_migrate_output;
use crate::services::pier_compose::plantillas::sh_quote;
use pier_core::config::DeploymentTargetConfig;
use pier_core::error::CoolifyError;
use pier_ssh::ssh_client::SshClient;

/// Ejecuta la migracion en el target (inspeccion, datos, deploy destino, corte y rollback).
pub async fn migrate_site(
    target: &DeploymentTargetConfig,
    spec: &MigrateSpec,
) -> Result<MigrateReport, CoolifyError> {
    let release = spec.release_id();
    let script = build_migrate_script(spec, &release);
    let mut ssh = SshClient::from_vps(&target.vps);
    ssh.connect().await?;
    if let Some(artifact) = spec.artifact() {
        let remoto = format!("/srv/native/{}/incoming/{}", spec.site(), release);
        ssh.upload_file_streamed(artifact, &remoto).await?;
    }
    let output = ssh
        .execute(&format!("bash -lc {}", sh_quote(&script)))
        .await?;
    if !output.success() {
        return Err(CoolifyError::Validation(format!(
            "Fallo ejecutando migracion de '{}' en '{}': {}",
            spec.site(),
            target.name,
            output.stderr
        )));
    }
    let parsed = parse_migrate_output(&output.stdout);
    match parsed.status.as_str() {
        "migrated" | "unchanged" => Ok(reportar(target, spec, &release, parsed)),
        "failed" => Err(CoolifyError::RolledBack(mensaje_fallo(spec, &parsed))),
        otro => Err(CoolifyError::Validation(format!(
            "Respuesta inesperada de la migracion de '{}': '{}'",
            spec.site(),
            otro
        ))),
    }
}

fn mensaje_fallo(spec: &MigrateSpec, parsed: &MigrateOutput) -> String {
    let motivo = parsed.reason.as_deref().unwrap_or("desconocido");
    let detalle = if parsed.faltan.is_empty() {
        String::new()
    } else {
        format!("; faltan variables: {}", parsed.faltan.join(", "))
    };
    let estado = if parsed.rolled_back {
        "el destino se revirtio y el origen sigue sirviendo"
    } else {
        "el origen no se toco"
    };
    format!(
        "migracion de '{}' ({} -> {}) fallo ({motivo}{detalle}); {estado}",
        spec.site(),
        spec.origen.as_str(),
        spec.destino.as_str()
    )
}

fn notas(spec: &MigrateSpec, release: &str, parsed: &MigrateOutput) -> Vec<String> {
    let port = parsed.port.unwrap_or(0);
    if parsed.status == "unchanged" {
        return vec![format!(
            "Release {release} ya activo y origen detenido; migracion sin cambios en 127.0.0.1:{port}."
        )];
    }
    let mut notes = vec![format!(
        "Release {release} de {} activo en https://{} -> 127.0.0.1:{port}.",
        spec.destino.as_str(),
        spec.fqdn()
    )];
    if parsed.parallel_ok {
        notes.push(format!(
            "Arranque paralelo verificado: origen '{}' y destino respondieron {} antes del corte.",
            parsed.source_reference,
            spec.health_path()
        ));
    }
    let dns = match (parsed.dns_cut, &spec.dns_ip) {
        (true, Some(ip)) => format!("DNS de {} apuntado a {ip}", spec.fqdn()),
        _ => "sin cambio de DNS (mismo host)".to_string(),
    };
    notes.push(format!(
        "Origen {} '{}' detenido tras el corte; {dns}.",
        spec.origen.as_str(),
        parsed.source_reference
    ));
    if !parsed.data_sha256.is_empty() {
        let corto: String = parsed.data_sha256.chars().take(12).collect();
        let modo = if parsed.data_db.is_empty() {
            "archivos"
        } else {
            parsed.data_db.as_str()
        };
        notes.push(format!("Datos copiados y verificados (sha256 {corto}, modo {modo})."));
    }
    notes
}

fn reportar(
    target: &DeploymentTargetConfig,
    spec: &MigrateSpec,
    release: &str,
    parsed: MigrateOutput,
) -> MigrateReport {
    let notes = notas(spec, release, &parsed);
    let health = if parsed.health.is_empty() {
        "ok".to_string()
    } else {
        parsed.health.clone()
    };
    let referencia = if parsed.source_reference.is_empty() {
        spec.source.clone().unwrap_or_else(|| spec.site().to_string())
    } else {
        parsed.source_reference.clone()
    };
    MigrateReport {
        target: target.name.clone(),
        target_ip: target.vps.ip.clone(),
        site: spec.site().to_string(),
        fqdn: spec.fqdn().to_string(),
        from: spec.origen.as_str().to_string(),
        to: spec.destino.as_str().to_string(),
        source_reference: referencia,
        source_image: parsed.source_image.clone(),
        source_env_keys: parsed.source_env_keys.clone(),
        release_id: release.to_string(),
        previous_release: parsed.previous_release.clone(),
        status: parsed.status.clone(),
        health,
        port: parsed.port.unwrap_or(0),
        parallel_ok: parsed.parallel_ok,
        source_stopped: parsed.source_stopped,
        dns_cut: parsed.dns_cut,
        data_sha256: parsed.data_sha256.clone(),
        rolled_back: parsed.rolled_back,
        notes,
    }
}
