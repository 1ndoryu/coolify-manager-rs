/*
 * Validacion del manifiesto `pier.toml` (PR-006).
 *
 * `Manifest::validate` recorre servidores, sitios y tenants y acumula todos
 * los problemas en `Issues`; cada bloque vive en `validacion_sitio.rs`,
 * `validacion_runtime.rs` y `validacion_tenant.rs`.
 */

use std::collections::{BTreeMap, BTreeSet};

use super::error::{ManifestError, ManifestIssue};
use super::reglas::{es_direccion_host, es_slug, es_url_http};
use super::secret::SecretRef;
use super::tipos::{Manifest, Server, Site};
use super::SCHEMA_VERSION;

fn recoger_env(secret: &SecretRef, vars: &mut BTreeSet<String>) {
    if let Some(var) = secret.env_var() {
        vars.insert(var.to_string());
    }
}

/// Acumulador de problemas de validacion.
#[derive(Default)]
pub(super) struct Issues {
    items: Vec<ManifestIssue>,
}

impl Issues {
    pub(super) fn push(&mut self, path: impl Into<String>, message: impl Into<String>) {
        self.items.push(ManifestIssue {
            path: path.into(),
            message: message.into(),
        });
    }

    pub(super) fn finish(self) -> Result<(), ManifestError> {
        if self.items.is_empty() {
            Ok(())
        } else {
            Err(ManifestError { issues: self.items })
        }
    }
}

impl Manifest {
    /// Valida el manifiesto completo y reporta todos los problemas juntos.
    pub fn validate(&self) -> Result<(), ManifestError> {
        let mut issues = Issues::default();
        if self.version != SCHEMA_VERSION {
            issues.push(
                "version",
                format!(
                    "version {} no soportada (se espera version = {SCHEMA_VERSION})",
                    self.version
                ),
            );
        }
        self.validar_servidores(&mut issues);
        self.validar_sitios(&mut issues);
        self.validar_tenants(&mut issues);
        issues.finish()
    }

    fn validar_servidores(&self, issues: &mut Issues) {
        let mut nombres = BTreeSet::new();
        for (i, server) in self.servers.iter().enumerate() {
            let base = format!("servers[{i}]");
            server.validate(&base, issues);
            if !nombres.insert(server.name.as_str()) {
                issues.push(
                    format!("{base}.name"),
                    format!("servidor '{}' duplicado", server.name),
                );
            }
        }
    }

    fn validar_sitios(&self, issues: &mut Issues) {
        let mut nombres = BTreeSet::new();
        let mut duenos_dominio: BTreeMap<&str, &str> = BTreeMap::new();
        for (i, site) in self.sites.iter().enumerate() {
            let base = format!("sites[{i}]");
            site.validate(&base, &self.servers, issues);
            if !nombres.insert(site.name.as_str()) {
                issues.push(
                    format!("{base}.name"),
                    format!("sitio '{}' duplicado", site.name),
                );
            }
            Self::validar_dominios_unicos(&base, site, &mut duenos_dominio, issues);
        }
    }

    fn validar_dominios_unicos<'a>(
        base: &str,
        site: &'a Site,
        duenos: &mut BTreeMap<&'a str, &'a str>,
        issues: &mut Issues,
    ) {
        let dominios = std::iter::once(&site.domain).chain(site.extra_domains.iter());
        for dominio in dominios {
            let Some(previo) = duenos.insert(dominio.as_str(), site.name.as_str()) else {
                continue;
            };
            if previo != site.name {
                issues.push(
                    format!("{base}.domain"),
                    format!("dominio '{dominio}' ya usado por el sitio '{previo}'"),
                );
            }
        }
    }

    /// Variables de entorno referenciadas con `env:VAR`, ordenadas y sin duplicados.
    pub fn required_env_vars(&self) -> Vec<String> {
        let mut vars = BTreeSet::new();
        for server in &self.servers {
            for secret in [&server.ssh_key, &server.ssh_password]
                .into_iter()
                .flatten()
            {
                recoger_env(secret, &mut vars);
            }
            if let Some(coolify) = &server.coolify {
                recoger_env(&coolify.api_token, &mut vars);
            }
        }
        for site in &self.sites {
            for secret in site.secrets.values() {
                recoger_env(secret, &mut vars);
            }
        }
        vars.into_iter().collect()
    }
}

impl Server {
    pub(super) fn validate(&self, base: &str, issues: &mut Issues) {
        if !es_slug(&self.name) {
            issues.push(
                format!("{base}.name"),
                "nombre invalido: usa [a-z0-9][a-z0-9_-]* (max 63)",
            );
        }
        if !es_direccion_host(&self.host) {
            issues.push(
                format!("{base}.host"),
                "host invalido: IP o nombre sin esquema, espacios ni rutas",
            );
        }
        if self.user.is_empty() || self.user.chars().any(char::is_whitespace) {
            issues.push(
                format!("{base}.user"),
                "usuario invalido: no vacio y sin espacios",
            );
        }
        if self.port == 0 {
            issues.push(format!("{base}.port"), "puerto invalido: rango 1..=65535");
        }
        if let Some(coolify) = &self.coolify {
            if !es_url_http(&coolify.base_url) {
                issues.push(
                    format!("{base}.coolify.base_url"),
                    "base_url invalida: usa http:// o https:// con host",
                );
            }
        }
    }
}

impl Site {
    pub(super) fn validate(&self, base: &str, servers: &[Server], issues: &mut Issues) {
        self.validar_identidad(base, servers, issues);
        self.validar_dominios(base, issues);
        self.validar_runtime(base, servers, issues);
        self.validar_healthcheck(base, issues);
        self.validar_secretos(base, issues);
        self.validar_volumenes(base, issues);
        self.validar_tls_rollback_backup(base, issues);
    }
}
