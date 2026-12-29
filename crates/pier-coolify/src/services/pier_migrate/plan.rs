/* Motor pier-migrate (PR-012): plan verificable de la migracion.
 *
 * Cinco acciones con id estable `migrate:<site>:<fase>`: inspeccionar el
 * origen, copiar datos, arrancar el destino en paralelo, cortar DNS/origen y
 * el rollback inmediato que acompaña a cualquier fallo posterior al arranque.
 */

use super::tipos::MigrateSpec;
use pier_core::contract::{Plan, PlanAction};
use pier_core::error::CoolifyError;

fn accion(spec: &MigrateSpec, target_name: &str, fase: &str, kind: &str, description: String) -> PlanAction {
    PlanAction {
        id: format!("migrate:{}:{fase}", spec.site()),
        kind: kind.to_string(),
        target: spec.site().to_string(),
        runtime: Some(match spec.destino {
            super::tipos::RuntimeDestino::Compose => "compose".to_string(),
            super::tipos::RuntimeDestino::Nativo => "native".to_string(),
        }),
        server: Some(target_name.to_string()),
        domain: Some(spec.fqdn().to_string()),
        mutates: true,
        description,
    }
}

/// Plan de la migracion: determinista y sin valores de entorno (solo claves).
pub fn plan_migrate(spec: &MigrateSpec, target_name: &str) -> Result<Plan, CoolifyError> {
    let release = spec.release_id();
    let origen = spec.origen.as_str();
    let destino = spec.destino.as_str();
    let referencia = match &spec.source {
        Some(source) => format!("{origen} '{source}'"),
        None => "release nativo activo".to_string(),
    };
    let corte_dns = match &spec.dns_ip {
        Some(ip) => format!("cortar DNS de {} a {ip} y el proxy a {release}", spec.fqdn()),
        None => format!("cortar el proxy a {release} (mismo host, sin cambio de DNS)"),
    };
    let acciones = vec![
        accion(
            spec,
            target_name,
            "inspect",
            "migrate-inspect",
            format!(
                "inspeccionar el origen ({referencia}) y verificar que el entorno del destino cubre sus claves"
            ),
        ),
        accion(
            spec,
            target_name,
            "data",
            "migrate-data",
            format!(
                "copiar los datos de forma consistente (tar ordenado + sha256; .backup de sqlite si existe) a {}",
                spec.data_dir()
            ),
        ),
        accion(
            spec,
            target_name,
            "start",
            "migrate-start",
            format!(
                "arrancar el release {release} de {destino} en un puerto libre y verificar health {} en paralelo con el origen",
                spec.health_path()
            ),
        ),
        accion(
            spec,
            target_name,
            "cut",
            "migrate-cut",
            format!("{corte_dns} y detener el origen ({referencia})"),
        ),
        accion(
            spec,
            target_name,
            "rollback",
            "migrate-rollback",
            "si el arranque, la verificacion paralela o el corte fallan, revertir el destino y dejar el origen sirviendo".to_string(),
        ),
    ];
    Ok(Plan::from_actions(None, acciones))
}
