/* Motor pier-native (PR-011): tipos del deploy seguro fuera de contenedor.
 *
 * Un deploy es un release inmutable bajo `/srv/native/<site>/releases/<id>`
 * con el binario (0755), `.env` (0600) y metadata; el proceso corre como
 * usuario aislado `pier-<site>` bajo una unidad systemd endurecida por
 * instancia (`pier-<site>@<release>.service`), Caddy apunta al puerto
 * azul/verde y `current` es un symlink atomico al release activo.
 */

use serde::{Deserialize, Serialize};

use std::path::PathBuf;

/// Especificacion validada de un deploy nativo (binario + systemd).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeDeploySpec {
    /// Nombre del sitio (`[a-z0-9][a-z0-9-]{0,31}`).
    pub site: String,
    /// Dominio publico servido por Caddy.
    pub fqdn: String,
    /// Nombre del binario dentro del release (`[A-Za-z0-9][A-Za-z0-9._-]{0,63}`).
    pub binary: String,
    /// Ruta local del artefacto a subir por SSH.
    pub artifact_path: PathBuf,
    /// SHA-256 hex (64 minusculas) del artefacto; entra en el release id.
    pub artifact_sha256: String,
    /// Tamano en bytes del artefacto.
    pub artifact_size: u64,
    /// Ruta HTTP del healthcheck (empieza por `/`).
    pub health_path: String,
    /// Variables de entorno ordenadas por clave (nunca se imprimen valores).
    pub env: Vec<(String, String)>,
    /// Tenant dueno del sitio (PR-013): usuario, slice, arbol y datos del tenant.
    pub tenant: Option<String>,
}

/// Reporte de deploy nativo que ve el operador o agente.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NativeDeployReport {
    pub target: String,
    pub target_ip: String,
    pub site: String,
    pub fqdn: String,
    pub binary: String,
    pub artifact_sha256: String,
    pub release_id: String,
    pub previous_release: Option<String>,
    pub status: String,
    pub health: String,
    pub port: u16,
    pub rolled_back: bool,
    pub notes: Vec<String>,
}
