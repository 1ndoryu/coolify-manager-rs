/* Motor pier-native (PR-011): plan verificable del deploy nativo.
 *
 * El plan comparte el contrato de `pier plan` (acciones + plan_hash) y nunca
 * incluye valores de entorno: solo el conteo de variables y el sha256 del
 * artefacto (que ya viaja en el release id).
 */

use super::tipos::NativeDeploySpec;
use super::validacion::{release_id, site_root_dir, usuario_servicio};
use pier_core::contract::{Plan, PlanAction};
use pier_core::error::CoolifyError;

/// Deriva el plan verificable (acciones + plan_hash) de un deploy nativo.
pub fn plan_deploy(spec: &NativeDeploySpec, target_name: &str) -> Result<Plan, CoolifyError> {
    let release = release_id(spec);
    let sha_corto = spec
        .artifact_sha256
        .get(..12)
        .unwrap_or(spec.artifact_sha256.as_str());
    let accion = |id: String, kind: &str, description: String| PlanAction {
        id,
        kind: kind.to_string(),
        target: spec.site.clone(),
        runtime: Some("native".to_string()),
        server: Some(target_name.to_string()),
        domain: Some(spec.fqdn.clone()),
        mutates: true,
        description,
    };
    let ambito = match &spec.tenant {
        Some(tenant) => format!(" (tenant {tenant}, slice pier-t-{tenant}.slice)"),
        None => String::new(),
    };
    let usuario = usuario_servicio(spec);
    let acciones = vec![
        accion(
            format!("native:{}:release", spec.site),
            "native-release",
            format!(
                "preparar release {release} con binario {} (sha256 {sha_corto}..., {} bytes) y {} variables de entorno en {}/releases/{release}{ambito}",
                spec.binary,
                spec.artifact_size,
                spec.env.len(),
                site_root_dir(spec)
            ),
        ),
        accion(
            format!("native:{}:deploy", spec.site),
            "native-deploy",
            format!(
                "usar el usuario aislado {usuario}, instalar unidad systemd endurecida pier-{}@.service y arrancar la instancia {release} en un puerto libre 21000..23999 esperando healthcheck {}",
                spec.site, spec.health_path
            ),
        ),
        accion(
            format!("native:{}:proxy", spec.site),
            "native-proxy",
            format!(
                "validar y recargar Caddy para {} hacia el release {release}",
                spec.fqdn
            ),
        ),
        accion(
            format!("native:{}:rollback", spec.site),
            "native-rollback",
            "si el arranque, el healthcheck o Caddy fallan, detener la instancia nueva y conservar la anterior (rollback atomico E11)".to_string(),
        ),
    ];
    Ok(Plan::from_actions(None, acciones))
}
