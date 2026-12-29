/* Motor pier-compose (PR-010): tipos del deploy seguro en Docker Compose puro.
 *
 * Un deploy es un release inmutable bajo `/srv/hosting/<site>/releases/<id>`
 * con compose + `.env` (0600) + metadata; el proxy Caddy apunta al puerto
 * azul/verde y `current` es un symlink atomico al release activo.
 */

use serde::{Deserialize, Serialize};

/// Especificacion validada de un deploy compose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeDeploySpec {
    /// Nombre del sitio (`[a-z0-9][a-z0-9-]{0,31}`).
    pub site: String,
    /// Dominio publico servido por Caddy.
    pub fqdn: String,
    /// Referencia OCI fijada (tag distinto de `latest` o `@sha256:<64 hex>`).
    pub image: String,
    /// Puerto HTTP que escucha el contenedor por dentro.
    pub container_port: u16,
    /// Ruta HTTP del healthcheck (empieza por `/`).
    pub health_path: String,
    /// Variables de entorno ordenadas por clave (nunca se imprimen valores).
    pub env: Vec<(String, String)>,
    /// Montaje del directorio `data/` del sitio dentro del contenedor (p. ej. `/data`).
    pub data_mount: Option<String>,
    /// Tenant dueno del sitio (PR-013): arbol `/srv/tenants/<id>` y red `pier-t-<id>`.
    pub tenant: Option<String>,
}

/// Resultado parseado del script remoto (`CLAVE=valor` por linea).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComposeDeployOutput {
    pub status: String,
    pub release_id: String,
    pub previous_release: Option<String>,
    pub health: String,
    pub rolled_back: bool,
    pub port: Option<u16>,
    pub reason: Option<String>,
}

/// Reporte de deploy compose que ve el operador o agente.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ComposeDeployReport {
    pub target: String,
    pub target_ip: String,
    pub site: String,
    pub fqdn: String,
    pub image: String,
    pub release_id: String,
    pub previous_release: Option<String>,
    pub status: String,
    pub health: String,
    pub port: u16,
    pub rolled_back: bool,
    pub notes: Vec<String>,
}
