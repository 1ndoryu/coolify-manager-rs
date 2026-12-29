/* Motor pier-tenant (PR-013): modelo multi-cliente para hosting VPS.
 *
 * Un tenant agrupa los sitios de un cliente en un host y define su frontera de
 * aislamiento: usuario/grupo Linux `pier-t-<id>`, arbol `/srv/tenants/<id>`
 * (data, backups y sites con permisos 0750/0700), slice systemd
 * `pier-t-<id>.slice` con cuotas CPU/RAM/tareas, red Docker `pier-t-<id>` y
 * presupuesto de disco auditado.
 */

use serde::{Deserialize, Serialize};

/// Prefijo comun de usuario, red y slice del tenant.
pub const PREFIJO_TENANT: &str = "pier-t-";

/// Especificacion validada de un tenant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TenantSpec {
    /// Id unico (`[a-z0-9][a-z0-9-]{1,23}`).
    pub id: String,
    /// Nombre legible del cliente.
    pub name: String,
    /// Cuota de CPU en porcentaje de un nucleo.
    pub cpu_pct: u32,
    /// Memoria maxima en MiB.
    pub memory_mb: u64,
    /// Tareas maximas del slice.
    pub tasks_max: u32,
    /// Presupuesto de disco en MiB.
    pub disk_mb: u64,
    /// Sitios del manifiesto que pertenecen al tenant.
    pub sites: Vec<String>,
}

impl TenantSpec {
    /// Usuario y grupo Linux dedicados del tenant.
    pub fn linux_user(&self) -> String {
        format!("{PREFIJO_TENANT}{}", self.id)
    }

    /// Slice systemd con las cuotas cgroups v2 del tenant.
    pub fn slice(&self) -> String {
        format!("{PREFIJO_TENANT}{}.slice", self.id)
    }

    /// Red Docker aislada del tenant.
    pub fn network(&self) -> String {
        format!("{PREFIJO_TENANT}{}", self.id)
    }

    /// Raiz del arbol del tenant en el host.
    pub fn root_dir(&self) -> String {
        format!("/srv/tenants/{}", self.id)
    }

    /// Directorio de datos de un sitio del tenant.
    pub fn data_dir(&self, site: &str) -> String {
        format!("/srv/tenants/{}/data/{site}", self.id)
    }

    /// Directorio de backups de un sitio del tenant.
    pub fn backup_dir(&self, site: &str) -> String {
        format!("/srv/tenants/{}/backups/{site}", self.id)
    }

    /// Directorio de releases de un sitio del tenant.
    pub fn sites_dir(&self, site: &str) -> String {
        format!("/srv/tenants/{}/sites/{site}", self.id)
    }

    /// Huella determinista de la especificacion (marca de idempotencia y plan).
    pub fn huella(&self) -> String {
        let partes = vec![
            self.id.clone(),
            self.name.clone(),
            self.cpu_pct.to_string(),
            self.memory_mb.to_string(),
            self.tasks_max.to_string(),
            self.disk_mb.to_string(),
            self.sites.join(","),
        ];
        pier_core::contract::hash_plan(&partes)
    }

    /// Resumen legible de las cuotas.
    pub fn cuotas(&self) -> String {
        format!(
            "cpu {}% | mem {} MB | tasks {} | disco {} MB",
            self.cpu_pct, self.memory_mb, self.tasks_max, self.disk_mb
        )
    }
}

/// Salida parseada del script de aprovisionamiento (`CLAVE=valor`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TenantOutput {
    pub status: String,
    pub tenant: String,
    pub user: String,
    pub slice: String,
    pub network: String,
    pub root: String,
    pub sites: u32,
    pub reason: Option<String>,
}

/// Reporte de aprovisionamiento de un tenant.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TenantProvisionReport {
    pub target: String,
    pub target_ip: String,
    pub tenant: String,
    pub name: String,
    pub status: String,
    pub user: String,
    pub slice: String,
    pub network: String,
    pub root: String,
    pub sites: Vec<String>,
    pub quotas: String,
    pub notes: Vec<String>,
}

/// Hallazgo de auditoria: cruce entre tenants (`cruce = true`) o problema interno.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenantHallazgo {
    pub tenant: String,
    pub tipo: String,
    pub detalle: String,
    pub cruce: bool,
}

/// Estado auditado de un tenant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenantEstado {
    pub id: String,
    pub ok: bool,
    pub sites: Vec<String>,
    pub disk_used_mb: u64,
    pub disk_mb: u64,
    pub findings: Vec<String>,
}

/// Salida parseada del script de auditoria.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TenantAuditOutput {
    pub status: String,
    pub ids: Vec<String>,
    pub hallazgos: Vec<TenantHallazgo>,
    pub discos: Vec<(String, u64, u64)>,
    pub sitios: Vec<(String, String)>,
}

/// Reporte de auditoria multi-tenant (`crossings` es la metrica S4).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TenantAuditReport {
    pub target: String,
    pub target_ip: String,
    pub status: String,
    pub tenants: Vec<TenantEstado>,
    pub crossings: u32,
    pub ok: bool,
    pub notes: Vec<String>,
}
