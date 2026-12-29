/* Motor pier-migrate (PR-012): tipos de la migracion entre runtimes.
 *
 * La especificacion reutiliza los motores de destino (`pier-compose` y
 * `pier-native`) tal cual: una migracion no inventa un deploy nuevo, solo
 * inspecciona el origen, copia los datos y ejecuta el motor del destino con
 * verificacion paralela, corte y rollback inmediato.
 */

use serde::{Deserialize, Serialize};

use crate::services::pier_compose::ComposeDeploySpec;
use crate::services::pier_native::NativeDeploySpec;
use pier_core::error::CoolifyError;

use std::path::Path;

/// Runtime del stack origen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeOrigen {
    /// Contenedor gestionado por Coolify (etiqueta `coolify.managed=true`).
    Coolify,
    /// Contenedor o compose propio (Docker).
    Contenedor,
    /// Release nativa activa de pier-native (systemd).
    Nativo,
}

impl RuntimeOrigen {
    /// Parsea `coolify | contenedor | nativo`.
    pub fn parse(valor: &str) -> Result<Self, CoolifyError> {
        match valor.trim() {
            "coolify" => Ok(Self::Coolify),
            "contenedor" => Ok(Self::Contenedor),
            "nativo" => Ok(Self::Nativo),
            otro => Err(CoolifyError::Validation(format!(
                "Origen invalido '{otro}': usa coolify, contenedor o nativo"
            ))),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Coolify => "coolify",
            Self::Contenedor => "contenedor",
            Self::Nativo => "nativo",
        }
    }
}

/// Runtime de destino: siempre un runtime de Pier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeDestino {
    /// Docker Compose puro con Caddy (pier-compose).
    Compose,
    /// Bare-metal systemd con Caddy (pier-native).
    Nativo,
}

impl RuntimeDestino {
    /// Parsea `compose | nativo`.
    pub fn parse(valor: &str) -> Result<Self, CoolifyError> {
        match valor.trim() {
            "compose" => Ok(Self::Compose),
            "nativo" => Ok(Self::Nativo),
            otro => Err(CoolifyError::Validation(format!(
                "Destino invalido '{otro}': usa compose o nativo"
            ))),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Compose => "compose",
            Self::Nativo => "nativo",
        }
    }
}

/// Deploy destino ya validado por el motor que lo va a ejecutar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DestinoSpec {
    Compose(ComposeDeploySpec),
    Nativo(NativeDeploySpec),
}

impl DestinoSpec {
    pub fn site(&self) -> &str {
        match self {
            Self::Compose(spec) => &spec.site,
            Self::Nativo(spec) => &spec.site,
        }
    }

    pub fn fqdn(&self) -> &str {
        match self {
            Self::Compose(spec) => &spec.fqdn,
            Self::Nativo(spec) => &spec.fqdn,
        }
    }

    pub fn health_path(&self) -> &str {
        match self {
            Self::Compose(spec) => &spec.health_path,
            Self::Nativo(spec) => &spec.health_path,
        }
    }

    pub fn env(&self) -> &[(String, String)] {
        match self {
            Self::Compose(spec) => &spec.env,
            Self::Nativo(spec) => &spec.env,
        }
    }

    pub fn runtime(&self) -> RuntimeDestino {
        match self {
            Self::Compose(_) => RuntimeDestino::Compose,
            Self::Nativo(_) => RuntimeDestino::Nativo,
        }
    }

    /// Release id determinista que asigna el motor de destino.
    pub fn release_id(&self) -> String {
        match self {
            Self::Compose(spec) => crate::services::pier_compose::release_id(spec),
            Self::Nativo(spec) => crate::services::pier_native::release_id(spec),
        }
    }

    /// Directorio de datos del sitio en el host destino (convencion de cada motor).
    pub fn data_dir(&self) -> String {
        match self.runtime() {
            RuntimeDestino::Compose => format!("/srv/hosting/{}/data", self.site()),
            RuntimeDestino::Nativo => format!("/srv/native/{}/data", self.site()),
        }
    }
}

/// Parametros crudos del CLI para construir la especificacion.
pub struct MigrateParams<'a> {
    pub site: &'a str,
    pub fqdn: &'a str,
    pub origen: &'a str,
    pub destino: &'a str,
    pub source: Option<&'a str>,
    pub health_path: &'a str,
    pub env: &'a [String],
    pub env_file: Option<&'a Path>,
    pub image: Option<&'a str>,
    pub container_port: u16,
    pub artifact: Option<&'a Path>,
    pub binary: Option<&'a str>,
    pub dns_ip: Option<&'a str>,
}

/// Especificacion validada de una migracion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrateSpec {
    pub origen: RuntimeOrigen,
    pub destino: RuntimeDestino,
    /// Contenedor origen (contenedor/coolify); `None` cuando el origen es nativo.
    pub source: Option<String>,
    /// IP del corte DNS (`None` = mismo host, solo se corta el proxy Caddy).
    pub dns_ip: Option<String>,
    pub spec: DestinoSpec,
}

impl MigrateSpec {
    pub fn site(&self) -> &str {
        self.spec.site()
    }

    pub fn fqdn(&self) -> &str {
        self.spec.fqdn()
    }

    pub fn health_path(&self) -> &str {
        self.spec.health_path()
    }

    pub fn env(&self) -> &[(String, String)] {
        self.spec.env()
    }

    pub fn release_id(&self) -> String {
        self.spec.release_id()
    }

    pub fn data_dir(&self) -> String {
        self.spec.data_dir()
    }

    /// Artefacto local a subir cuando el destino es nativo.
    pub fn artifact(&self) -> Option<&Path> {
        match &self.spec {
            DestinoSpec::Compose(_) => None,
            DestinoSpec::Nativo(spec) => Some(&spec.artifact_path),
        }
    }

    /// Puerto HTTP interno del contenedor cuando el destino es compose.
    pub fn container_port(&self) -> u16 {
        match &self.spec {
            DestinoSpec::Compose(spec) => spec.container_port,
            DestinoSpec::Nativo(_) => 0,
        }
    }
}

/// Salida parseada del script remoto (`CLAVE=valor` por linea).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MigrateOutput {
    pub status: String,
    pub reason: Option<String>,
    pub faltan: Vec<String>,
    pub release_id: String,
    pub previous_release: Option<String>,
    pub port: Option<u16>,
    pub health: String,
    pub parallel_ok: bool,
    pub source_stopped: bool,
    pub dns_cut: bool,
    pub data_sha256: String,
    pub data_db: String,
    pub source_reference: String,
    pub source_image: Option<String>,
    pub source_env_keys: Vec<String>,
    pub rolled_back: bool,
}

/// Reporte de migracion que ve el operador o agente.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MigrateReport {
    pub target: String,
    pub target_ip: String,
    pub site: String,
    pub fqdn: String,
    pub from: String,
    pub to: String,
    pub source_reference: String,
    pub source_image: Option<String>,
    pub source_env_keys: Vec<String>,
    pub release_id: String,
    pub previous_release: Option<String>,
    pub status: String,
    pub health: String,
    pub port: u16,
    pub parallel_ok: bool,
    pub source_stopped: bool,
    pub dns_cut: bool,
    pub data_sha256: String,
    pub rolled_back: bool,
    pub notes: Vec<String>,
}
