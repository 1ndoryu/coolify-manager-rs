/* Motor pier-compose (PR-010): plan verificable del deploy compose.
 *
 * El plan comparte el contrato de `pier plan` (acciones + plan_hash) y nunca
 * incluye valores de entorno: solo el conteo de variables.
 */

use super::tipos::ComposeDeploySpec;
use super::validacion::release_id;
use pier_core::contract::{Plan, PlanAction};
use pier_core::error::CoolifyError;

/// Deriva el plan verificable (acciones + plan_hash) de un deploy compose.
pub fn plan_deploy(spec: &ComposeDeploySpec, target_name: &str) -> Result<Plan, CoolifyError> {
    let release = release_id(spec);
    let accion = |id: String, kind: &str, description: String| PlanAction {
        id,
        kind: kind.to_string(),
        target: spec.site.clone(),
        runtime: Some("compose".to_string()),
        server: Some(target_name.to_string()),
        domain: Some(spec.fqdn.clone()),
        mutates: true,
        description,
    };
    let acciones = vec![
        accion(
            format!("compose:{}:release", spec.site),
            "compose-release",
            format!(
                "preparar release {release} con imagen {} y {} variables de entorno en /srv/hosting/{}/releases/{release}",
                spec.image,
                spec.env.len(),
                spec.site
            ),
        ),
        accion(
            format!("compose:{}:deploy", spec.site),
            "compose-deploy",
            format!(
                "levantar release {release} en un puerto libre 21000..23999 y esperar healthcheck {}",
                spec.health_path
            ),
        ),
        accion(
            format!("compose:{}:proxy", spec.site),
            "compose-proxy",
            format!(
                "validar y recargar Caddy para {} hacia el release {release}",
                spec.fqdn
            ),
        ),
        accion(
            format!("compose:{}:rollback", spec.site),
            "compose-rollback",
            "si el healthcheck o Caddy fallan, detener el release nuevo y conservar el anterior (rollback atomico E11)".to_string(),
        ),
    ];
    Ok(Plan::from_actions(None, acciones))
}
