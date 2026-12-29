/*
 * Tipos del manifiesto `pier.toml` (PR-006).
 *
 * Todos los structs usan `deny_unknown_fields`: un campo desconocido es un
 * error de esquema, no un silencio. Los secretos son `SecretRef` (referencias
 * `env:VAR` o `file:RUTA`), nunca cadenas en claro.
 */

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::secret::SecretRef;

/// Raiz del manifiesto `pier.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Version del esquema (debe ser `1`).
    pub version: u32,
    /// Inventario portable de servidores.
    #[serde(default)]
    pub servers: Vec<Server>,
    /// Sitios declarados sobre esos servidores.
    #[serde(default)]
    pub sites: Vec<Site>,
    /// Tenants multi-cliente declarados (PR-013).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tenants: Vec<Tenant>,
}

/// Rango valido de CPU del tenant en porcentaje de un nucleo.
pub const TENANT_CPU_PCT: (u32, u32) = (5, 800);
/// Rango valido de memoria del tenant en MiB.
pub const TENANT_MEMORY_MB: (u64, u64) = (32, 65536);
/// Rango valido de tareas del slice del tenant.
pub const TENANT_TASKS_MAX: (u32, u32) = (8, 4096);
/// Rango valido del presupuesto de disco del tenant en MiB.
pub const TENANT_DISK_MB: (u64, u64) = (1, 1048576);

/// Tenant multi-cliente: agrupa los sitios de un cliente en un host con su
/// propia frontera de aislamiento (usuario Linux, red Docker, slice systemd con
/// cuotas y backups segregados).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tenant {
    /// Identificador unico (`[a-z0-9][a-z0-9-]{1,23}`, sin guion final).
    pub id: String,
    /// Nombre legible del cliente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Cuota de CPU en porcentaje de un nucleo (5..=800; por defecto 100).
    #[serde(default = "default_cpu_pct")]
    pub cpu_pct: u32,
    /// Memoria maxima en MiB (32..=65536; por defecto 512).
    #[serde(default = "default_memory_mb")]
    pub memory_mb: u64,
    /// Tareas maximas del slice (8..=4096; por defecto 128).
    #[serde(default = "default_tasks_max")]
    pub tasks_max: u32,
    /// Presupuesto de disco en MiB (1..=1048576; por defecto 1024).
    #[serde(default = "default_disk_mb")]
    pub disk_mb: u64,
    /// Sitios del manifiesto que pertenecen al tenant (al menos uno).
    #[serde(default)]
    pub sites: Vec<String>,
}

/// Servidor del inventario portable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Server {
    /// Nombre logico unico (`[a-z0-9][a-z0-9_-]*`).
    pub name: String,
    /// IP o nombre del servidor (sin esquema ni ruta).
    pub host: String,
    /// Usuario SSH.
    pub user: String,
    /// Puerto SSH (1..=65535).
    #[serde(default = "default_ssh_port")]
    pub port: u16,
    /// Clave SSH por referencia (`env:VAR` o `file:RUTA`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh_key: Option<SecretRef>,
    /// Contrasena SSH por referencia (`env:VAR` o `file:RUTA`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssh_password: Option<SecretRef>,
    /// Conexion a Coolify cuando el servidor hospeda el control plane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coolify: Option<ServerCoolify>,
}

/// Conexion al control plane de Coolify en un servidor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerCoolify {
    /// URL base (`http://` o `https://` con host).
    pub base_url: String,
    /// Token de API por referencia.
    pub api_token: SecretRef,
}

/// Sitio declarado en el manifiesto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    /// Nombre logico unico (`[a-z0-9][a-z0-9_-]*`).
    pub name: String,
    /// Nombre del servidor en `[[servers]]`.
    pub server: String,
    /// Motor de despliegue del sitio.
    pub runtime: Runtime,
    /// Dominio principal (host en minusculas, sin esquema ni ruta).
    pub domain: String,
    /// Dominios adicionales del mismo sitio.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_domains: Vec<String>,
    /// Healthcheck HTTP del sitio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub healthcheck: Option<Healthcheck>,
    /// Secretos del sitio: clave -> referencia (`env:VAR` o `file:RUTA`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub secrets: BTreeMap<String, SecretRef>,
    /// Volumenes persistentes del sitio.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub volumes: Vec<Volume>,
    /// Terminacion TLS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<Tls>,
    /// Politica de rollback.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollback: Option<Rollback>,
    /// Politica de backups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup: Option<Backup>,
    /// Bloque de runtime `coolify`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coolify: Option<SiteCoolify>,
    /// Bloque de runtime `compose`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compose: Option<SiteCompose>,
    /// Bloque de runtime `native`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native: Option<SiteNative>,
}

/// Motor de despliegue declarado por un sitio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
    /// Docker Compose puro gestionado por Pier.
    Compose,
    /// Proceso nativo (systemd) gestionado por Pier.
    Native,
    /// Servicio existente gestionado via API de Coolify.
    Coolify,
}

impl fmt::Display for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let nombre = match self {
            Self::Compose => "compose",
            Self::Native => "native",
            Self::Coolify => "coolify",
        };
        f.write_str(nombre)
    }
}

/// Healthcheck HTTP del sitio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Healthcheck {
    /// Ruta HTTP a sondear (empieza con `/`).
    #[serde(default = "default_health_path")]
    pub path: String,
    /// Timeout en segundos (1..=300).
    #[serde(default = "default_health_timeout")]
    pub timeout_seconds: u64,
    /// Patrones de log que invalidan el healthcheck.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fatal_patterns: Vec<String>,
}

impl Default for Healthcheck {
    fn default() -> Self {
        Self {
            path: default_health_path(),
            timeout_seconds: default_health_timeout(),
            fatal_patterns: Vec::new(),
        }
    }
}

/// Volumen persistente montado en el contenedor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Volume {
    /// Volumen nombrado o ruta relativa portable.
    pub source: String,
    /// Ruta absoluta dentro del contenedor.
    pub target: String,
    /// Montaje de solo lectura.
    #[serde(default, skip_serializing_if = "es_falso")]
    pub read_only: bool,
}

/// Terminacion TLS del sitio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tls {
    /// Activa TLS para el sitio.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Proveedor de certificados (por defecto `letsencrypt`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<TlsProvider>,
    /// Correo ACME (opcional, validado si esta presente).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Certificado propio (solo `provider = "custom"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cert_path: Option<String>,
    /// Clave privada propia (solo `provider = "custom"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_path: Option<String>,
}

/// Proveedor de certificados TLS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TlsProvider {
    /// Certificado automatico ACME (Let's Encrypt).
    LetsEncrypt,
    /// Certificado y clave propios en el servidor.
    Custom,
    /// Sin TLS.
    None,
}

/// Politica de rollback del sitio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rollback {
    /// Permite rollback automatico o manual.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Releases retenidas (1..=100).
    #[serde(default = "default_keep_releases")]
    pub keep_releases: u32,
    /// Revierte automaticamente si el deploy falla.
    #[serde(default = "default_true")]
    pub auto_rollback_on_failure: bool,
}

impl Default for Rollback {
    fn default() -> Self {
        Self {
            enabled: true,
            keep_releases: default_keep_releases(),
            auto_rollback_on_failure: true,
        }
    }
}

/// Politica de backups del sitio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    /// Activa backups del sitio.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Copias diarias retenidas.
    #[serde(default = "default_daily_keep")]
    pub daily_keep: u32,
    /// Copias semanales retenidas.
    #[serde(default = "default_weekly_keep")]
    pub weekly_keep: u32,
    /// Rutas absolutas dentro del contenedor a respaldar.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_paths: Vec<String>,
}

impl Default for Backup {
    fn default() -> Self {
        Self {
            enabled: true,
            daily_keep: default_daily_keep(),
            weekly_keep: default_weekly_keep(),
            source_paths: Vec::new(),
        }
    }
}

/// Bloque `[sites.coolify]`: identificadores del servicio en Coolify.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteCoolify {
    /// UUID del proyecto Coolify.
    pub project_uuid: String,
    /// UUID del servidor Coolify.
    pub server_uuid: String,
    /// Entorno Coolify (por defecto `production`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<String>,
    /// UUID del stack/servicio existente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stack_uuid: Option<String>,
}

/// Bloque `[sites.compose]`: origen del stack Docker Compose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteCompose {
    /// Archivo compose relativo al manifiesto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compose_file: Option<String>,
    /// Imagen OCI precompilada.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Servicio principal dentro del compose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
}

/// Bloque `[sites.native]`: despliegue nativo con systemd.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteNative {
    /// Nombre de la unidad systemd.
    pub service_name: String,
    /// Directorio de releases en el servidor (ruta absoluta).
    pub release_dir: String,
    /// Nombre del binario dentro de la release.
    pub binary: String,
    /// Usuario Linux dedicado (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
}

pub(super) fn default_ssh_port() -> u16 {
    22
}

fn default_cpu_pct() -> u32 {
    100
}

fn default_memory_mb() -> u64 {
    512
}

fn default_tasks_max() -> u32 {
    128
}

fn default_disk_mb() -> u64 {
    1024
}

fn default_true() -> bool {
    true
}

fn es_falso(valor: &bool) -> bool {
    !*valor
}

fn default_health_path() -> String {
    "/".to_string()
}

fn default_health_timeout() -> u64 {
    20
}

fn default_keep_releases() -> u32 {
    3
}

fn default_daily_keep() -> u32 {
    2
}

fn default_weekly_keep() -> u32 {
    2
}
