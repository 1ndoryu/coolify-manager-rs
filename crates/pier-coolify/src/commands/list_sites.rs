/*
 * Comando: list-sites
 * Lista todos los sitios configurados con su estado.
 */

use pier_core::config::Settings;
use pier_core::error::CoolifyError;
use crate::coolify_api::CoolifyApiClient;

use std::collections::HashMap;
use std::path::Path;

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

    /* Obtener estado real de los servicios si se pide detalle */
    let mut services_by_target: HashMap<String, Vec<pier_core::domain::ServiceInfo>> = HashMap::new();
    if detailed {
        let target_names = recolectar_targets(&settings);

        for target_name in target_names {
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
    }

    if json {
        return imprimir_json(&settings, &services_by_target, detailed);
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

/* Salida JSON compacta del contrato: {"ok":true,"command":"list","sites":[...],"total":N}. */
fn imprimir_json(
    settings: &Settings,
    services_by_target: &HashMap<String, Vec<pier_core::domain::ServiceInfo>>,
    detailed: bool,
) -> std::result::Result<(), CoolifyError> {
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
    println!(
        "{}",
        pier_core::contract::ok_json("list", ListaJson { sites, total })?
    );
    Ok(())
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
