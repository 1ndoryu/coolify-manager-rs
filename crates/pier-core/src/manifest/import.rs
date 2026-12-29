/*
 * Importador `settings.json` -> manifiesto `pier.toml` (PR-006).
 *
 * Convierte la configuracion heredada de Coolify en un manifiesto portable:
 * el VPS base y cada target se vuelven servidores (`[[servers]]`) y cada sitio
 * de `settings.sitios` un `[[sites]]` con `runtime = "coolify"`.
 *
 * Los secretos en claro del settings NUNCA se copian al manifiesto: se emiten
 * como referencias `env:VAR` para que el operador las exporte en su entorno.
 */

use std::collections::{BTreeMap, BTreeSet};

use crate::config::{CoolifyConfig, Settings, VpsConfig};
use crate::domain::SiteConfig;

use super::tipos::default_ssh_port;
use super::*;

/// Nombre del servidor que representa el VPS base de `settings.json`.
pub const SERVIDOR_BASE: &str = "principal";

/// Datos de Coolify que hereda cada sitio segun el servidor donde vive.
#[derive(Clone)]
struct DatosCoolify {
    project_uuid: String,
    server_uuid: String,
    environment: String,
}

/// Construye un manifiesto portable a partir de `settings.json`.
pub fn from_settings(settings: &Settings) -> Manifest {
    let mut usados = BTreeSet::new();
    let mut servidores = Vec::new();
    let mut datos_coolify: BTreeMap<String, DatosCoolify> = BTreeMap::new();

    let base = nombre_unico(SERVIDOR_BASE, &mut usados);
    servidores.push(servidor_desde(
        &base,
        &settings.vps,
        Some(&settings.coolify),
        "",
    ));
    if let Some(datos) = datos_de_coolify(&settings.coolify) {
        datos_coolify.insert(base.clone(), datos);
    }

    let mut mapa_targets: BTreeMap<String, String> = BTreeMap::new();
    for target in &settings.targets {
        let nombre = nombre_unico(&slugify(&target.name, "servidor"), &mut usados);
        let sufijo = sufijo_env(&nombre);
        servidores.push(servidor_desde(
            &nombre,
            &target.vps,
            Some(&target.coolify),
            &sufijo,
        ));
        if let Some(datos) = datos_de_coolify(&target.coolify) {
            datos_coolify.insert(nombre.clone(), datos);
        }
        mapa_targets.insert(target.name.clone(), nombre);
    }

    let mut nombres_sitio = BTreeSet::new();
    let sites = settings
        .sitios
        .iter()
        .map(|site| {
            let nombre = nombre_unico(&slugify(&site.nombre, "sitio"), &mut nombres_sitio);
            sitio_desde(
                site,
                &nombre,
                &base,
                &mapa_targets,
                &datos_coolify,
                settings.smtp.as_ref(),
            )
        })
        .collect();

    Manifest {
        version: SCHEMA_VERSION,
        servers: servidores,
        sites,
        tenants: Vec::new(),
    }
}

/// Serializa el manifiesto a TOML con una cabecera que lista las variables de
/// entorno requeridas por las referencias `env:VAR`.
pub fn to_toml(manifest: &Manifest) -> Result<String, ManifestError> {
    let cuerpo = toml::to_string_pretty(manifest).map_err(|error| {
        ManifestError::single(
            "toml",
            format!("no se pudo serializar el manifiesto: {error}"),
        )
    })?;
    let mut salida = String::new();
    salida.push_str("# Manifiesto pier.toml generado por `pier import-settings`.\n");
    salida.push_str(
        "# Los secretos se referencian por variable de entorno (env:VAR); exportalos antes de desplegar.\n",
    );
    let vars = manifest.required_env_vars();
    if !vars.is_empty() {
        salida.push_str(&format!("# Variables requeridas: {}\n", vars.join(", ")));
    }
    salida.push('\n');
    salida.push_str(&cuerpo);
    Ok(salida)
}

fn servidor_desde(
    nombre: &str,
    vps: &VpsConfig,
    coolify: Option<&CoolifyConfig>,
    sufijo: &str,
) -> Server {
    let ssh_key = vps
        .ssh_key
        .as_deref()
        .filter(|valor| !valor.trim().is_empty())
        .map(|_| SecretRef::env_saneado(&format!("PIER_SSH_KEY{sufijo}")));
    let ssh_password = vps
        .ssh_password
        .as_deref()
        .filter(|valor| !valor.trim().is_empty())
        .map(|_| SecretRef::env_saneado(&format!("PIER_SSH_PASSWORD{sufijo}")));
    let coolify = coolify
        .filter(|config| {
            !config.base_url.trim().is_empty() && !config.api_token.trim().is_empty()
        })
        .map(|config| ServerCoolify {
            base_url: config.base_url.trim().trim_end_matches('/').to_string(),
            api_token: SecretRef::env_saneado(&format!("COOLIFY_API_TOKEN{sufijo}")),
        });
    Server {
        name: nombre.to_string(),
        host: vps.ip.trim().to_string(),
        user: vps.user.trim().to_string(),
        port: default_ssh_port(),
        ssh_key,
        ssh_password,
        coolify,
    }
}

fn datos_de_coolify(config: &CoolifyConfig) -> Option<DatosCoolify> {
    if config.project_uuid.trim().is_empty() || config.server_uuid.trim().is_empty() {
        return None;
    }
    Some(DatosCoolify {
        project_uuid: config.project_uuid.trim().to_string(),
        server_uuid: config.server_uuid.trim().to_string(),
        environment: config.environment_name.trim().to_string(),
    })
}

fn sitio_desde(
    site: &SiteConfig,
    nombre: &str,
    servidor_base: &str,
    mapa_targets: &BTreeMap<String, String>,
    datos_coolify: &BTreeMap<String, DatosCoolify>,
    smtp_global: Option<&crate::config::SmtpGlobalConfig>,
) -> Site {
    let server = match &site.target {
        Some(target) => mapa_targets
            .get(target)
            .cloned()
            .unwrap_or_else(|| slugify(target, "servidor")),
        None => servidor_base.to_string(),
    };

    let coolify = datos_coolify.get(&server).map(|datos| SiteCoolify {
        project_uuid: datos.project_uuid.clone(),
        server_uuid: datos.server_uuid.clone(),
        environment: if datos.environment.is_empty() {
            None
        } else {
            Some(datos.environment.clone())
        },
        stack_uuid: site
            .stack_uuid
            .as_deref()
            .map(str::trim)
            .filter(|valor| !valor.is_empty())
            .map(str::to_string),
    });

    let mut secrets = BTreeMap::new();
    let sufijo_sitio = sufijo_env(nombre);
    if let Some(smtp) = &site.smtp_config {
        if !smtp.password.trim().is_empty() {
            secrets.insert(
                "SMTP_PASSWORD".to_string(),
                SecretRef::env_saneado(&format!("SMTP_PASSWORD{sufijo_sitio}")),
            );
        }
    } else if let Some(smtp) = smtp_global {
        if !smtp.password.trim().is_empty() {
            secrets.insert(
                "SMTP_PASSWORD".to_string(),
                SecretRef::env_saneado("SMTP_PASSWORD"),
            );
        }
    }

    let backup = Backup {
        enabled: site.backup_policy.enabled,
        daily_keep: u32::try_from(site.backup_policy.daily_keep).unwrap_or(u32::MAX),
        weekly_keep: u32::try_from(site.backup_policy.weekly_keep).unwrap_or(u32::MAX),
        source_paths: site.backup_policy.source_paths.clone(),
    };

    Site {
        name: nombre.to_string(),
        server,
        runtime: Runtime::Coolify,
        domain: normalizar_dominio(&site.dominio),
        extra_domains: site
            .extra_domains
            .iter()
            .map(|dominio| normalizar_dominio(dominio))
            .collect(),
        healthcheck: Some(Healthcheck {
            path: site.health_check.http_path.clone(),
            timeout_seconds: site.health_check.timeout_seconds,
            fatal_patterns: site.health_check.fatal_patterns.clone(),
        }),
        secrets,
        volumes: Vec::new(),
        tls: Some(Tls {
            enabled: true,
            provider: Some(TlsProvider::LetsEncrypt),
            email: None,
            cert_path: None,
            key_path: None,
        }),
        rollback: Some(Rollback::default()),
        backup: Some(backup),
        coolify,
        compose: None,
        native: None,
    }
}

/// Deja el dominio como host en minusculas: sin esquema, ruta, puerto ni punto final.
fn normalizar_dominio(raw: &str) -> String {
    let mut dominio = raw.trim().to_ascii_lowercase();
    if let Some(resto) = dominio
        .strip_prefix("https://")
        .or_else(|| dominio.strip_prefix("http://"))
    {
        dominio = resto.to_string();
    }
    if let Some((host, _ruta)) = dominio.split_once('/') {
        dominio = host.to_string();
    }
    if let Some((host, _puerto)) = dominio.rsplit_once(':') {
        if !host.is_empty() && !host.contains(':') {
            dominio = host.to_string();
        }
    }
    dominio.trim_end_matches('.').to_string()
}

/// Slug `[a-z0-9][a-z0-9_-]*` (max 63) con respaldo si el nombre queda vacio.
fn slugify(raw: &str, respaldo: &str) -> String {
    let mut salida = String::new();
    let mut ultimo_guion = false;
    for caracter in raw.trim().chars() {
        let caracter = caracter.to_ascii_lowercase();
        if caracter.is_ascii_lowercase() || caracter.is_ascii_digit() || caracter == '_' {
            salida.push(caracter);
            ultimo_guion = false;
        } else if !ultimo_guion && !salida.is_empty() {
            salida.push('-');
            ultimo_guion = true;
        }
    }
    let limpio: String = salida
        .trim_matches('-')
        .chars()
        .take(63)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string();
    if limpio.is_empty() {
        respaldo.to_string()
    } else {
        limpio
    }
}

fn nombre_unico(base: &str, usados: &mut BTreeSet<String>) -> String {
    if usados.insert(base.to_string()) {
        return base.to_string();
    }
    let mut numero = 2u32;
    loop {
        let candidato = format!("{base}-{numero}");
        if usados.insert(candidato.clone()) {
            return candidato;
        }
        numero = numero.saturating_add(1);
    }
}

/// Sufijo `_NOMBRE` para variables de entorno derivadas de un slug.
fn sufijo_env(nombre: &str) -> String {
    let mut sufijo = String::from("_");
    for caracter in nombre.chars() {
        if caracter.is_ascii_alphanumeric() {
            sufijo.push(caracter.to_ascii_uppercase());
        } else {
            sufijo.push('_');
        }
    }
    sufijo
}

#[cfg(test)]
mod tests;
