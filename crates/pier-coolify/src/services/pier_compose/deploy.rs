/* Motor pier-compose (PR-010): ejecucion del deploy sobre SSH.
 *
 * El cliente solo transporta el script determinista y parsea su salida
 * (`DEPLOY_STATUS`, `RELEASE_ID`, `PREVIOUS_RELEASE`, `HEALTH`, `ROLLED_BACK`,
 * `PORT`, `REASON`). Un fallo con rollback se reporta como `RolledBack`.
 */

use super::plantillas::{build_deploy_script, parse_deploy_output, sh_quote};
use super::tipos::{ComposeDeployOutput, ComposeDeployReport, ComposeDeploySpec};
use super::validacion::release_id;
use pier_core::config::DeploymentTargetConfig;
use pier_core::error::CoolifyError;
use pier_ssh::ssh_client::SshClient;

/// Ejecuta el deploy compose en el target (blue-green + healthcheck + rollback).
pub async fn deploy_compose_site(
    target: &DeploymentTargetConfig,
    spec: &ComposeDeploySpec,
) -> Result<ComposeDeployReport, CoolifyError> {
    let release = release_id(spec);
    let script = build_deploy_script(spec, &release);
    let mut ssh = SshClient::from_vps(&target.vps);
    ssh.connect().await?;
    let output = ssh
        .execute(&format!("bash -lc {}", sh_quote(&script)))
        .await?;
    if !output.success() {
        return Err(CoolifyError::Validation(format!(
            "Fallo ejecutando deploy compose de '{}' en '{}': {}",
            spec.site, target.name, output.stderr
        )));
    }
    let parsed = parse_deploy_output(&output.stdout);
    match parsed.status.as_str() {
        "deployed" | "unchanged" => Ok(reportar(target, spec, &release, parsed)),
        "failed" => Err(CoolifyError::RolledBack(format!(
            "deploy compose de '{}' fallo ({}); rollback atomico: release anterior '{}' sigue activa",
            spec.site,
            parsed.reason.as_deref().unwrap_or("desconocido"),
            parsed.previous_release.as_deref().unwrap_or("ninguna")
        ))),
        otro => Err(CoolifyError::Validation(format!(
            "Respuesta inesperada del deploy compose de '{}': '{}'",
            spec.site, otro
        ))),
    }
}

fn reportar(
    target: &DeploymentTargetConfig,
    spec: &ComposeDeploySpec,
    release: &str,
    parsed: ComposeDeployOutput,
) -> ComposeDeployReport {
    let port = parsed.port.unwrap_or(0);
    let mut notes = Vec::new();
    if parsed.status == "unchanged" {
        notes.push(format!(
            "Release {release} ya activa y sana en 127.0.0.1:{port}; sin cambios."
        ));
    } else {
        notes.push(format!(
            "Release {release} activa en https://{} -> 127.0.0.1:{port}.",
            spec.fqdn
        ));
        if let Some(previo) = &parsed.previous_release {
            notes.push(format!(
                "Release anterior {previo} detenida tras el cambio de proxy."
            ));
        }
    }
    ComposeDeployReport {
        target: target.name.clone(),
        target_ip: target.vps.ip.clone(),
        site: spec.site.clone(),
        fqdn: spec.fqdn.clone(),
        image: spec.image.clone(),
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
