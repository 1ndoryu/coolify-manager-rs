/* Comandos tenant-* (PR-013): carga de tenants desde el manifiesto `pier.toml`. */

use crate::services::pier_tenant::TenantSpec;
use pier_core::error::CoolifyError;
use pier_core::manifest::Manifest;

use std::path::Path;

/// Carga el manifiesto y devuelve las specs de los tenants pedidos (todos si no se indica `--tenant`).
pub(super) fn cargar_specs(
    manifest_path: &Path,
    tenant: Option<&str>,
) -> Result<Vec<TenantSpec>, CoolifyError> {
    let manifest = Manifest::load(manifest_path)
        .map_err(|error| CoolifyError::Validation(error.to_string()))?;
    if manifest.tenants.is_empty() {
        return Err(CoolifyError::Validation(format!(
            "El manifiesto '{}' no declara [[tenants]]",
            manifest_path.display()
        )));
    }
    match tenant {
        Some(id) => {
            let elegido = manifest
                .tenants
                .iter()
                .find(|candidato| candidato.id == id)
                .ok_or_else(|| {
                    CoolifyError::Validation(format!(
                        "Tenant '{id}' no declarado en '{}'",
                        manifest_path.display()
                    ))
                })?;
            Ok(vec![TenantSpec::from_manifest(elegido)?])
        }
        None => manifest
            .tenants
            .iter()
            .map(TenantSpec::from_manifest)
            .collect(),
    }
}
