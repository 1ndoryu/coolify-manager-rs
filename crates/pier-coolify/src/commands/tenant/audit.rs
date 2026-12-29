/* Comando tenant-audit (PR-013): audita el aislamiento multi-tenant (S4 = cruces).
 *
 * - `--print-script`: imprime el script remoto de auditoria (auditoria/sandbox).
 * - sin flags: ejecuta la auditoria por SSH; si hay cruces o hallazgos, termina
 *   con error (codigo distinto de 0) despues de imprimir el reporte.
 */

use super::comun::cargar_specs;
use crate::services::pier_tenant;
use pier_core::config::Settings;
use pier_core::error::CoolifyError;

use std::path::Path;

/// Parametros del comando tenant-audit.
pub struct ParamsTenantAudit<'a> {
    pub config_path: &'a Path,
    pub target_name: &'a str,
    pub manifest_path: &'a Path,
    pub tenant: Option<&'a str>,
    pub print_script: bool,
    pub json: bool,
}

pub async fn execute(p: &ParamsTenantAudit<'_>) -> std::result::Result<(), CoolifyError> {
    let specs = cargar_specs(p.manifest_path, p.tenant)?;
    if p.print_script {
        println!("{}", pier_tenant::build_audit_script(&specs));
        return Ok(());
    }

    let settings = Settings::load(p.config_path)?;
    let target = settings.get_target(p.target_name)?.clone();
    let report = pier_tenant::audit_tenants(&target, &specs).await?;

    if p.json {
        println!(
            "{}",
            serde_json::to_string(&report)
                .map_err(|error| CoolifyError::Validation(error.to_string()))?
        );
    } else {
        println!(
            "Target: {} ({}) | Tenants: {} | Crossings: {} | Status: {}",
            report.target,
            report.target_ip,
            report.tenants.len(),
            report.crossings,
            report.status
        );
        for tenant in &report.tenants {
            let estado = if tenant.ok { "ok" } else { "hallazgos" };
            println!(
                "- {}: {} | disco {} / {} MB | sitios {}",
                tenant.id,
                estado,
                tenant.disk_used_mb,
                tenant.disk_mb,
                tenant.sites.join(", ")
            );
            for finding in &tenant.findings {
                println!("    * {finding}");
            }
        }
        for note in &report.notes {
            println!("- {note}");
        }
    }
    if !report.ok {
        return Err(CoolifyError::Validation(format!(
            "Auditoria multi-tenant con {} cruces y estado '{}'",
            report.crossings, report.status
        )));
    }
    Ok(())
}
