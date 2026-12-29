/* Motor pier-native (PR-011): ejecucion del deploy sobre SSH.
 *
 * El cliente sube el artefacto por streaming a `/srv/native/<site>/incoming/<id>`,
 * ejecuta el script determinista y parsea su salida (`DEPLOY_STATUS`,
 * `RELEASE_ID`, `PREVIOUS_RELEASE`, `HEALTH`, `ROLLED_BACK`, `PORT`, `REASON`).
 * Un fallo con rollback se reporta como `RolledBack`.
 */

use super::plantillas::build_deploy_script;
use super::tipos::{NativeDeployReport, NativeDeploySpec};
use super::validacion::{release_id, site_root_dir};
use crate::services::pier_compose::plantillas::sh_quote;
use crate::services::pier_compose::{parse_deploy_output, ComposeDeployOutput};
use pier_core::config::DeploymentTargetConfig;
use pier_core::error::CoolifyError;
use pier_ssh::ssh_client::SshClient;

/// Ejecuta el deploy nativo en el target (systemd blue-green + healthcheck + rollback).
pub async fn deploy_native_site(
    target: &DeploymentTargetConfig,
    spec: &NativeDeploySpec,
) -> Result<NativeDeployReport, CoolifyError> {
    let release = release_id(spec);
    let script = build_deploy_script(spec, &release);
    let mut ssh = SshClient::from_vps(&target.vps);
    ssh.connect().await?;
    let remoto = format!("{}/incoming/{release}", site_root_dir(spec));
    ssh.upload_file_streamed(&spec.artifact_path, &remoto)
        .await?;
    let output = ssh
        .execute(&format!("bash -lc {}", sh_quote(&script)))
        .await?;
    if !output.success() {
        return Err(CoolifyError::Validation(format!(
            "Fallo ejecutando deploy nativo de '{}' en '{}': {}",
            spec.site, target.name, output.stderr
        )));
    }
    let parsed = parse_deploy_output(&output.stdout);
    match parsed.status.as_str() {
        "deployed" | "unchanged" => Ok(reportar(target, spec, &release, parsed)),
        "failed" => Err(CoolifyError::RolledBack(format!(
            "deploy nativo de '{}' fallo ({}); rollback atomico: release anterior '{}' sigue activa",
            spec.site,
            parsed.reason.as_deref().unwrap_or("desconocido"),
            parsed.previous_release.as_deref().unwrap_or("ninguna")
        ))),
        otro => Err(CoolifyError::Validation(format!(
            "Respuesta inesperada del deploy nativo de '{}': '{}'",
            spec.site, otro
        ))),
    }
}

fn reportar(
    target: &DeploymentTargetConfig,
    spec: &NativeDeploySpec,
    release: &str,
    parsed: ComposeDeployOutput,
) -> NativeDeployReport {
    let port = parsed.port.unwrap_or(0);
    let usuario = super::validacion::usuario_servicio(spec);
    let mut notes = Vec::new();
    if parsed.status == "unchanged" {
        notes.push(format!(
            "Release {release} ya activa y sana en 127.0.0.1:{port}; sin cambios."
        ));
    } else {
        notes.push(format!(
            "Release {release} activa en https://{} -> 127.0.0.1:{port} como pier-{}@{release} (usuario {usuario}).",
            spec.fqdn, spec.site
        ));
        if let Some(previo) = &parsed.previous_release {
            notes.push(format!(
                "Instancia anterior pier-{}@{previo} detenida tras el cambio de proxy.",
                spec.site
            ));
        }
    }
    NativeDeployReport {
        target: target.name.clone(),
        target_ip: target.vps.ip.clone(),
        site: spec.site.clone(),
        fqdn: spec.fqdn.clone(),
        binary: spec.binary.clone(),
        artifact_sha256: spec.artifact_sha256.clone(),
        release_id: release.to_string(),
        previous_release: parsed.previous_release.clone(),
        status: parsed.status.clone(),
        health: if parsed.health.is_empty() {
            "ok".to_string()
        } else {
            parsed.health.clone()
        },
        port,
        rolled_back: parsed.rolled_back,
        notes,
    }
}
