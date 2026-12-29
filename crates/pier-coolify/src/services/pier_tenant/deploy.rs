/* Motor pier-tenant (PR-013): ejecucion por SSH de aprovisionamiento y auditoria.
 *
 * `provision_tenant` ejecuta el script idempotente y reporta el estado del
 * tenant; `audit_tenants` ejecuta la auditoria y arma el reporte con la cuenta
 * de cruces entre tenants (`crossings`, metrica S4). El armado del reporte es
 * puro (`informe_auditoria`) para probarlo sin host.
 */

use super::plantillas::{build_audit_script, build_provision_script};
use super::tipos::{
    TenantAuditOutput, TenantAuditReport, TenantEstado, TenantProvisionReport, TenantSpec,
};
use super::validacion::{parse_audit_output, parse_tenant_output, reporte_provision};
use crate::services::pier_compose::plantillas::sh_quote;
use pier_core::config::DeploymentTargetConfig;
use pier_core::error::CoolifyError;
use pier_ssh::ssh_client::SshClient;

async fn ejecutar(target: &DeploymentTargetConfig, script: &str) -> Result<String, CoolifyError> {
    let mut ssh = SshClient::from_vps(&target.vps);
    ssh.connect().await?;
    let output = ssh
        .execute(&format!("bash -lc {}", sh_quote(script)))
        .await?;
    if !output.success() {
        return Err(CoolifyError::Validation(format!(
            "Fallo ejecutando script de tenant en '{}': {}",
            target.name, output.stderr
        )));
    }
    Ok(output.stdout)
}

/// Aprovisiona el tenant en el host del target (usuario, arbol, slice y red).
pub async fn provision_tenant(
    target: &DeploymentTargetConfig,
    spec: &TenantSpec,
) -> Result<TenantProvisionReport, CoolifyError> {
    let script = build_provision_script(spec);
    let stdout = ejecutar(target, &script).await?;
    let parsed = parse_tenant_output(&stdout);
    match parsed.status.as_str() {
        "provisioned" | "unchanged" => Ok(reporte_provision(
            &target.name,
            &target.vps.ip,
            spec,
            parsed,
        )),
        "failed" => Err(CoolifyError::Validation(format!(
            "aprovisionamiento del tenant '{}' fallo ({})",
            spec.id,
            parsed.reason.as_deref().unwrap_or("desconocido")
        ))),
        otro => Err(CoolifyError::Validation(format!(
            "Respuesta inesperada al aprovisionar '{}': '{}'",
            spec.id, otro
        ))),
    }
}

/// Audita los tenants en el host del target y cuenta los cruces entre ellos (S4).
pub async fn audit_tenants(
    target: &DeploymentTargetConfig,
    specs: &[TenantSpec],
) -> Result<TenantAuditReport, CoolifyError> {
    let script = build_audit_script(specs);
    let stdout = ejecutar(target, &script).await?;
    let parsed = parse_audit_output(&stdout);
    Ok(informe_auditoria(
        &target.name,
        &target.vps.ip,
        specs,
        parsed,
    ))
}

/// Arma el reporte de auditoria (puro): `ok` exige estado ok, cero cruces y todos sanos.
pub(super) fn informe_auditoria(
    target_name: &str,
    target_ip: &str,
    specs: &[TenantSpec],
    parsed: TenantAuditOutput,
) -> TenantAuditReport {
    let mut tenants = Vec::new();
    for spec in specs {
        let hallazgos: Vec<_> = parsed
            .hallazgos
            .iter()
            .filter(|hallazgo| hallazgo.tenant == spec.id)
            .collect();
        let auditado = parsed.ids.iter().any(|id| id == &spec.id);
        let findings: Vec<String> = hallazgos
            .iter()
            .map(|hallazgo| format!("{}: {}", hallazgo.tipo, hallazgo.detalle))
            .collect();
        let (disk_used_mb, disk_mb) = parsed
            .discos
            .iter()
            .find(|(tenant, _, _)| tenant == &spec.id)
            .map(|(_, usado, presupuesto)| (*usado, *presupuesto))
            .unwrap_or((0, spec.disk_mb));
        tenants.push(TenantEstado {
            id: spec.id.clone(),
            ok: auditado && findings.is_empty(),
            sites: spec.sites.clone(),
            disk_used_mb,
            disk_mb,
            findings,
        });
    }
    let crossings = parsed
        .hallazgos
        .iter()
        .filter(|hallazgo| hallazgo.cruce)
        .count() as u32;
    let status = if parsed.status.is_empty() {
        "failed".to_string()
    } else {
        parsed.status.clone()
    };
    let ok = status == "ok"
        && crossings == 0
        && !tenants.is_empty()
        && tenants.iter().all(|tenant| tenant.ok);
    let mut notes = vec![format!(
        "{} tenants auditados, {} cruces entre tenants",
        tenants.len(),
        crossings
    )];
    if status == "degraded" {
        notes.push(
            "sonda de acceso degradada: no se pudo verificar con su (se requiere root en el host)"
                .to_string(),
        );
    }
    if crossings > 0 {
        notes.push(
            "hay accesos o fronteras cruzadas entre tenants: revisa permisos, redes y unidades"
                .to_string(),
        );
    }
    TenantAuditReport {
        target: target_name.to_string(),
        target_ip: target_ip.to_string(),
        status,
        tenants,
        crossings,
        ok,
        notes,
    }
}
