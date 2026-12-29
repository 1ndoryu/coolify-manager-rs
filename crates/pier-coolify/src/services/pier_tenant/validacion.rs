/* Motor pier-tenant (PR-013): validacion de la especificacion y parseo de salidas.
 *
 * Los rangos de cuotas y el formato del id vienen del manifiesto (`pier-core`)
 * para que `[[tenants]]` y el motor compartan una sola fuente.
 */

use super::tipos::{
    TenantAuditOutput, TenantHallazgo, TenantOutput, TenantProvisionReport, TenantSpec,
};
use pier_core::error::CoolifyError;
use pier_core::manifest::{
    es_id_tenant, Tenant, TENANT_CPU_PCT, TENANT_DISK_MB, TENANT_MEMORY_MB, TENANT_TASKS_MAX,
};

/// Valida el id del tenant y lo devuelve normalizado.
pub fn validar_tenant_id(id: &str) -> Result<String, CoolifyError> {
    let id = id.trim();
    if !es_id_tenant(id) {
        return Err(CoolifyError::Validation(format!(
            "Id de tenant invalido '{id}': usa [a-z0-9][a-z0-9-]{{1,23}} sin guion final"
        )));
    }
    Ok(id.to_string())
}

fn validar_cuota(campo: &str, valor: u64, rango: (u64, u64)) -> Result<(), CoolifyError> {
    if (rango.0..=rango.1).contains(&valor) {
        return Ok(());
    }
    Err(CoolifyError::Validation(format!(
        "{campo} fuera de rango ({}..={})",
        rango.0, rango.1
    )))
}

impl TenantSpec {
    /// Construye y valida la especificacion desde argumentos o manifiesto.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        id: &str,
        name: Option<&str>,
        cpu_pct: u32,
        memory_mb: u64,
        tasks_max: u32,
        disk_mb: u64,
        sites: &[String],
    ) -> Result<Self, CoolifyError> {
        let id = validar_tenant_id(id)?;
        if sites.is_empty() {
            return Err(CoolifyError::Validation(format!(
                "El tenant '{id}' requiere al menos un sitio"
            )));
        }
        validar_cuota(
            "cpu_pct",
            u64::from(cpu_pct),
            (u64::from(TENANT_CPU_PCT.0), u64::from(TENANT_CPU_PCT.1)),
        )?;
        validar_cuota("memory_mb", memory_mb, TENANT_MEMORY_MB)?;
        validar_cuota(
            "tasks_max",
            u64::from(tasks_max),
            (u64::from(TENANT_TASKS_MAX.0), u64::from(TENANT_TASKS_MAX.1)),
        )?;
        validar_cuota("disk_mb", disk_mb, TENANT_DISK_MB)?;
        let nombre = name
            .map(str::trim)
            .filter(|valor| !valor.is_empty())
            .unwrap_or(id.as_str())
            .to_string();
        Ok(Self {
            id,
            name: nombre,
            cpu_pct,
            memory_mb,
            tasks_max,
            disk_mb,
            sites: sites.to_vec(),
        })
    }

    /// Convierte un tenant validado del manifiesto `pier.toml`.
    pub fn from_manifest(tenant: &Tenant) -> Result<Self, CoolifyError> {
        Self::build(
            &tenant.id,
            tenant.name.as_deref(),
            tenant.cpu_pct,
            tenant.memory_mb,
            tenant.tasks_max,
            tenant.disk_mb,
            &tenant.sites,
        )
    }
}

/// Parsea las lineas `CLAVE=valor` del script de aprovisionamiento.
pub fn parse_tenant_output(raw: &str) -> TenantOutput {
    let mut salida = TenantOutput::default();
    for linea in raw.lines() {
        let Some((clave, valor)) = linea.trim().split_once('=') else {
            continue;
        };
        let valor = valor.trim();
        match clave {
            "TENANT_STATUS" => salida.status = valor.to_string(),
            "TENANT" => salida.tenant = valor.to_string(),
            "USER" => salida.user = valor.to_string(),
            "SLICE" => salida.slice = valor.to_string(),
            "NETWORK" => salida.network = valor.to_string(),
            "ROOT" => salida.root = valor.to_string(),
            "SITES" => salida.sites = valor.parse::<u32>().unwrap_or(0),
            "REASON" => salida.reason = (!valor.is_empty()).then(|| valor.to_string()),
            _ => {}
        }
    }
    salida
}

/// Arma el reporte de aprovisionamiento (puro, sin SSH).
pub(super) fn reporte_provision(
    target_name: &str,
    target_ip: &str,
    spec: &TenantSpec,
    parsed: TenantOutput,
) -> TenantProvisionReport {
    let estado = if parsed.status.is_empty() {
        "provisioned".to_string()
    } else {
        parsed.status.clone()
    };
    let notes = if estado == "unchanged" {
        vec![format!(
            "Tenant '{}' ya aprovisionado con las mismas cuotas; sin cambios en {}.",
            spec.id,
            spec.root_dir()
        )]
    } else {
        vec![
            format!(
                "Usuario '{}' sin login con data/, backups/ y sites/ bajo {} (0750/0700).",
                spec.linux_user(),
                spec.root_dir()
            ),
            format!(
                "Slice '{}' con CPUQuota={}%, MemoryMax={}M y TasksMax={}; red Docker '{}' aislada.",
                spec.slice(),
                spec.cpu_pct,
                spec.memory_mb,
                spec.tasks_max,
                spec.network()
            ),
        ]
    };
    TenantProvisionReport {
        target: target_name.to_string(),
        target_ip: target_ip.to_string(),
        tenant: spec.id.clone(),
        name: spec.name.clone(),
        status: estado,
        user: spec.linux_user(),
        slice: spec.slice(),
        network: spec.network(),
        root: spec.root_dir(),
        sites: spec.sites.clone(),
        quotas: spec.cuotas(),
        notes,
    }
}

/// Parsea la salida del script de auditoria (`AUDIT_TENANT`, `DISK`, `CROSSING`, `FINDING`).
pub fn parse_audit_output(raw: &str) -> TenantAuditOutput {
    let mut salida = TenantAuditOutput::default();
    for linea in raw.lines() {
        aplicar_linea_auditoria(&mut salida, linea);
    }
    salida
}

fn aplicar_linea_auditoria(salida: &mut TenantAuditOutput, linea: &str) {
    let partes: Vec<&str> = linea.split_whitespace().collect();
    match partes.as_slice() {
        ["AUDIT_STATUS", estado, ..] => salida.status = (*estado).to_string(),
        ["AUDIT_TENANT", id, ..] => salida.ids.push((*id).to_string()),
        ["SITE", id, site, ..] => salida
            .sitios
            .push(((*id).to_string(), (*site).to_string())),
        ["DISK", id, usado, presupuesto, estado, ..] => {
            registrar_disco(salida, id, usado, presupuesto, estado);
        }
        ["CROSSING", id, tipo, resto @ ..] => {
            salida.hallazgos.push(hallazgo(id, tipo, resto, true));
        }
        ["FINDING", id, tipo, resto @ ..] => {
            salida.hallazgos.push(hallazgo(id, tipo, resto, false));
        }
        _ => {}
    }
}

fn registrar_disco(
    salida: &mut TenantAuditOutput,
    id: &str,
    usado: &str,
    presupuesto: &str,
    estado: &str,
) {
    let usado_n = usado.parse::<u64>().unwrap_or(0);
    let presupuesto_n = presupuesto.parse::<u64>().unwrap_or(0);
    salida
        .discos
        .push((id.to_string(), usado_n, presupuesto_n));
    if estado == "over" {
        salida.hallazgos.push(TenantHallazgo {
            tenant: id.to_string(),
            tipo: "disco_excedido".to_string(),
            detalle: format!("{usado_n}/{presupuesto_n} MB"),
            cruce: false,
        });
    }
}

fn hallazgo(id: &str, tipo: &str, resto: &[&str], cruce: bool) -> TenantHallazgo {
    TenantHallazgo {
        tenant: id.to_string(),
        tipo: tipo.to_string(),
        detalle: resto.join(" "),
        cruce,
    }
}
