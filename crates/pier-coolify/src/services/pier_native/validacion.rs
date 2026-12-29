/* Motor pier-native (PR-011): validacion de entradas y release id determinista.
 *
 * Reglas duras: sitio/dominio/health path con la misma lista blanca que
 * pier-compose, nombre de binario sin rutas ni `..`, artefacto local no vacio
 * hasheado con SHA-256 (entra en el release id) y `PORT` reservado al motor.
 */

use super::tipos::NativeDeploySpec;
use crate::services::pier_compose::validacion::{
    parsear_env, validar_fqdn, validar_health_path, validar_site,
};
use pier_core::contract::hash_plan;
use pier_core::error::CoolifyError;

use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// Version del contrato de release (entra en el hash del release id).
pub const RELEASE_VERSION: &str = "pier-native-v1";

/// Valida el nombre del binario dentro del release (sin rutas ni `..`).
pub fn validar_binary(binary: &str) -> Result<String, CoolifyError> {
    let binary = binary.trim();
    let bytes = binary.as_bytes();
    let primero_ok = bytes.first().map(u8::is_ascii_alphanumeric).unwrap_or(false);
    let valido = primero_ok
        && bytes.len() <= 64
        && !binary.contains("..")
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if !valido {
        return Err(CoolifyError::Validation(format!(
            "Nombre de binario invalido '{binary}': usa [A-Za-z0-9][A-Za-z0-9._-]{{0,63}} sin '..'"
        )));
    }
    Ok(binary.to_string())
}

/// Calcula SHA-256 hex (minusculas) y tamano en bytes del artefacto local.
pub fn hash_artifact(path: &Path) -> Result<(String, u64), CoolifyError> {
    if !path.is_file() {
        return Err(CoolifyError::Validation(format!(
            "El artefacto '{}' no existe o no es un archivo regular",
            path.display()
        )));
    }
    let mut archivo = File::open(path).map_err(|error| {
        CoolifyError::Validation(format!(
            "No se pudo abrir el artefacto '{}': {error}",
            path.display()
        ))
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut total: u64 = 0;
    loop {
        let leidos = archivo.read(&mut buffer).map_err(|error| {
            CoolifyError::Validation(format!(
                "No se pudo leer el artefacto '{}': {error}",
                path.display()
            ))
        })?;
        if leidos == 0 {
            break;
        }
        hasher.update(&buffer[..leidos]);
        total += leidos as u64;
    }
    if total == 0 {
        return Err(CoolifyError::Validation(format!(
            "El artefacto '{}' esta vacio",
            path.display()
        )));
    }
    let hex: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok((hex, total))
}

/// Directorio base del sitio en el host (`/srv/tenants/<id>/sites/<site>` si hay tenant).
pub fn site_root_dir(spec: &NativeDeploySpec) -> String {
    match &spec.tenant {
        Some(tenant) => format!("/srv/tenants/{tenant}/sites/{}", spec.site),
        None => format!("/srv/native/{}", spec.site),
    }
}

/// Directorio de datos del sitio (`/srv/tenants/<id>/data/<site>` si hay tenant).
pub fn data_dir(spec: &NativeDeploySpec) -> String {
    match &spec.tenant {
        Some(tenant) => format!("/srv/tenants/{tenant}/data/{}", spec.site),
        None => format!("/srv/native/{}/data", spec.site),
    }
}

/// Usuario de servicio del sitio (el del tenant si lo hay; si no, `pier-<site>`).
pub fn usuario_servicio(spec: &NativeDeploySpec) -> String {
    match &spec.tenant {
        Some(tenant) => format!("pier-t-{tenant}"),
        None => format!("pier-{}", spec.site),
    }
}

/// Release id determinista (12 hex) de la especificacion completa.
pub fn release_id(spec: &NativeDeploySpec) -> String {
    let mut entorno: Vec<String> = spec
        .env
        .iter()
        .map(|(clave, valor)| format!("{clave}={valor}"))
        .collect();
    entorno.sort();
    let mut partes = vec![
        RELEASE_VERSION.to_string(),
        spec.site.clone(),
        spec.fqdn.clone(),
        spec.binary.clone(),
        spec.artifact_sha256.clone(),
        spec.health_path.clone(),
        entorno.join("\n"),
    ];
    if let Some(tenant) = &spec.tenant {
        partes.push(format!("tenant:{tenant}"));
    }
    hash_plan(&partes)[..12].to_string()
}

impl NativeDeploySpec {
    /// Construye y valida la especificacion desde los argumentos del CLI.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        site: &str,
        fqdn: &str,
        binary: Option<&str>,
        artifact_path: &Path,
        health_path: &str,
        env_items: &[String],
        env_file: Option<&Path>,
    ) -> Result<Self, CoolifyError> {
        let site = validar_site(site)?;
        let fqdn = validar_fqdn(fqdn)?;
        let health_path = validar_health_path(health_path)?;
        let nombre = match binary {
            Some(valor) => valor.trim().to_string(),
            None => artifact_path
                .file_name()
                .and_then(|nombre| nombre.to_str())
                .unwrap_or("")
                .to_string(),
        };
        let binary = validar_binary(&nombre)?;
        let env = parsear_env(env_items, env_file)?;
        if env.iter().any(|(clave, _)| clave == "PORT") {
            return Err(CoolifyError::Validation(
                "La variable PORT la asigna el motor pier-native para el puerto azul/verde; quitala del entorno"
                    .to_string(),
            ));
        }
        let (artifact_sha256, artifact_size) = hash_artifact(artifact_path)?;
        Ok(Self {
            site,
            fqdn,
            binary,
            artifact_path: artifact_path.to_path_buf(),
            artifact_sha256,
            artifact_size,
            health_path,
            env,
            tenant: None,
        })
    }

    /// Vincula el sitio a un tenant (PR-013): usuario y slice del tenant, arbol y datos propios.
    pub fn con_tenant(mut self, tenant: Option<&str>) -> Result<Self, CoolifyError> {
        self.tenant = match tenant {
            Some(id) => Some(crate::services::pier_tenant::validar_tenant_id(id)?),
            None => None,
        };
        Ok(self)
    }
}
