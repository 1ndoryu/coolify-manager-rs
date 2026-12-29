/*
 * Manifiesto declarativo `pier.toml` (PR-006).
 *
 * Esquema versionado y estricto: `version = 1`, inventario portable de
 * servidores (`[[servers]]`), sitios (`[[sites]]`) con runtime
 * `compose | native | coolify`, healthcheck, secretos por referencia
 * (`env:VAR` / `file:RUTA`), volumenes, TLS y rollback, y tenants
 * multi-cliente (`[[tenants]]`, PR-013).
 *
 * Reglas de portabilidad: sin secretos en claro y sin rutas acopladas al
 * equipo local (nada de `C:\...`, `..` ni rutas absolutas donde se espera una
 * ruta relativa al manifiesto). Cualquier campo desconocido es un error.
 *
 * Modulos: `tipos` (esquema), `reglas` (formatos), `validacion*` (reglas por
 * bloque), `error` (mensajes sin eco de valores), `secret` (referencias) e
 * `import` (importador desde `settings.json`).
 */

use std::path::Path;

mod error;
mod import;
mod reglas;
mod secret;
mod tipos;
mod validacion;
mod validacion_runtime;
mod validacion_sitio;
mod validacion_tenant;

#[cfg(test)]
mod tests;

pub use error::{ManifestError, ManifestIssue};
pub use import::{from_settings, to_toml};
pub use reglas::es_id_tenant;
pub use secret::{es_variable_entorno, SecretRef, SecretRefError};
pub use tipos::*;

use error::{error_esquema, error_sintaxis};

/// Version del esquema que entiende este binario.
pub const SCHEMA_VERSION: u32 = 1;

impl Manifest {
    /// Carga y valida un manifiesto desde disco.
    pub fn load(path: &Path) -> Result<Self, ManifestError> {
        let raw = std::fs::read_to_string(path).map_err(|error| {
            ManifestError::single(
                "archivo",
                format!("no se pudo leer '{}': {error}", path.display()),
            )
        })?;
        Self::parse(&raw)
    }

    /// Parsea y valida un manifiesto TOML.
    ///
    /// Los errores de sintaxis reportan solo linea y columna (sin copiar el
    /// contenido de la linea, que podria traer un secreto). Los errores de
    /// esquema tampoco ecoan valores.
    pub fn parse(raw: &str) -> Result<Self, ManifestError> {
        let value: toml::Value = toml::from_str(raw).map_err(|error| error_sintaxis(raw, &error))?;
        let manifest: Self = value
            .try_into()
            .map_err(|error: toml::de::Error| error_esquema(&error))?;
        manifest.validate()?;
        Ok(manifest)
    }
}
