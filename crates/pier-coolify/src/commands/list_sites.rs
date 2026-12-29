/*
 * Comando: list-sites
 * Lista todos los sitios configurados con su estado.
 */

use pier_core::config::Settings;
use pier_core::error::CoolifyError;
use crate::coolify_api::CoolifyApiClient;

use std::collections::HashMap;
use std::path::Path;

#[derive(serde::Serialize)]
struct SitioJson<'a> {
    name: &'a str,
    domain: &'a str,
    target: &'a str,
    stack_uuid: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'a str>,
}

#[derive(serde::Serialize)]
struct ListaJson<'a> {
    sites: Vec<SitioJson<'a>>,
    total: usize,
}

pub async fn execute(
    config_path: &Path,
    detailed: bool,
    json: bool,
) -> std::result::Result<(), CoolifyError> {
    let settings = Settings::load(config_path)?;

    if settings.sitios.is_empty() && !json {
        println!("No hay sitios configurados.");
        return Ok(());
    }

    let services_by_target = recolectar_servicios(&settings, detailed).await?;

    if json {
        let datos = datos_json(&settings, &services_by_target, detailed);
        println!("{}", pier_core::contract::ok_json("list", datos)?);
        return Ok(());
    }

    println!(
        "{:<15} {:<35} {:<12} {:<25} {}",
        "NOMBRE",
        "DOMINIO",
        "TARGET",
        "STACK UUID",
        if detailed { "ESTADO" } else { "" }
    );
    println!("{}", "-".repeat(if detailed { 105 } else { 90 }));

    for site in &settings.sitios {
        let uuid_display = site.stack_uuid.as_deref().unwrap_or("(sin asignar)");
        let target_name = site.target.as_deref().unwrap_or("default");
        let status = estado_sitio(site, &services_by_target, detailed);

        println!(
            "{:<15} {:<35} {:<12} {:<25} {}",
            site.nombre, site.dominio, target_name, uuid_display, status
        );
    }

    println!("\nTotal: {} sitio(s)", settings.sitios.len());
    Ok(())
}

/// Datos JSON compactos del listado (sin sobre): `{"sites":[...],"total":N}`.
/// Lo usa el servidor MCP para responder sin imprimir a stdout (PR-009).
pub async fn listar_json(
    config_path: &Path,
    detailed: bool,
) -> std::result::Result<String, CoolifyError> {
    let settings = Settings::load(config_path)?;
    let services_by_target = recolectar_servicios(&settings, detailed).await?;
    let datos = datos_json(&settings, &services_by_target, detailed);
    pier_core::contract::to_json_compact(&datos)
}

/* Estado real de los servicios por target: solo se consulta con --detailed. */
async fn recolectar_servicios(
    settings: &Settings,
    detailed: bool,
) -> std::result::Result<HashMap<String, Vec<pier_core::domain::ServiceInfo>>, CoolifyError> {
    let mut services_by_target: HashMap<String, Vec<pier_core::domain::ServiceInfo>> = HashMap::new();
    if !detailed {
        return Ok(services_by_target);
    }
    for target_name in recolectar_targets(settings) {
        let target = if target_name == "default" {
            settings.default_target()
        } else {
            settings.get_target(&target_name)?.clone()
        };
        let api = CoolifyApiClient::new(&target.coolify)?;
        let resultado = api.get_services().await;
        if let Err(e) = &resultado {
            tracing::warn!(
                "No se pudo obtener estado de servicios para '{}': {e}",
                target.name
            );
        }
        services_by_target.insert(target.name.clone(), resultado.unwrap_or_default());
    }
    Ok(services_by_target)
}

/* Estado del servicio del sitio: solo se consulta con --detailed. */
fn estado_sitio<'a>(
    site: &pier_core::domain::SiteConfig,
    services_by_target: &'a HashMap<String, Vec<pier_core::domain::ServiceInfo>>,
    detailed: bool,
) -> &'a str {
    if !detailed {
        return "";
    }
    let target_name = site.target.as_deref().unwrap_or("default");
    services_by_target
        .get(target_name)
        .map(|services| services.as_slice())
        .unwrap_or(&[])
        .iter()
        .find(|s| Some(s.uuid.as_str()) == site.stack_uuid.as_deref())
        .map(|s| s.status.as_str())
        .unwrap_or("desconocido")
}

/* Datos JSON del contrato: sites[] + total (status solo con detalle). */
fn datos_json<'a>(
    settings: &'a Settings,
    services_by_target: &'a HashMap<String, Vec<pier_core::domain::ServiceInfo>>,
    detailed: bool,
) -> ListaJson<'a> {
    let sites: Vec<SitioJson> = settings
        .sitios
        .iter()
        .map(|site| SitioJson {
            name: &site.nombre,
            domain: &site.dominio,
            target: site.target.as_deref().unwrap_or("default"),
            stack_uuid: site.stack_uuid.as_deref(),
            status: detailed.then(|| estado_sitio(site, services_by_target, true)),
        })
        .collect();
    let total = sites.len();
    ListaJson { sites, total }
}

fn recolectar_targets(settings: &Settings) -> Vec<String> {
    let mut target_names = vec!["default".to_string()];
    for site in &settings.sitios {
        if let Some(target) = &site.target {
            if target_names.iter().any(|existing| existing == target) {
                continue;
            }
            target_names.push(target.clone());
        }
    }
    target_names
}
