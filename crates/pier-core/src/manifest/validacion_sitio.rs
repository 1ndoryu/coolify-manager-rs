/*
 * Validacion de los bloques del sitio: identidad, dominios, healthcheck,
 * secretos, volumenes, TLS, rollback y backup (PR-006).
 */

use std::collections::BTreeSet;

use super::reglas::{es_email, es_hostname, es_ruta_absoluta, es_ruta_relativa, es_slug};
use super::secret::es_variable_entorno;
use super::tipos::{Server, Site, Tls, TlsProvider};
use super::validacion::Issues;

impl Site {
    pub(super) fn validar_identidad(&self, base: &str, servers: &[Server], issues: &mut Issues) {
        if !es_slug(&self.name) {
            issues.push(
                format!("{base}.name"),
                "nombre invalido: usa [a-z0-9][a-z0-9_-]* (max 63)",
            );
        }
        if !servers.iter().any(|server| server.name == self.server) {
            issues.push(
                format!("{base}.server"),
                format!("servidor '{}' no declarado en [[servers]]", self.server),
            );
        }
    }

    pub(super) fn validar_dominios(&self, base: &str, issues: &mut Issues) {
        if !es_hostname(&self.domain) {
            issues.push(
                format!("{base}.domain"),
                "dominio invalido: host en minusculas sin esquema, puerto ni ruta",
            );
        }
        let mut extras = BTreeSet::new();
        for (j, extra) in self.extra_domains.iter().enumerate() {
            let ruta = format!("{base}.extra_domains[{j}]");
            if !es_hostname(extra) {
                issues.push(
                    ruta.clone(),
                    "dominio invalido: host en minusculas sin esquema, puerto ni ruta",
                );
            }
            if extra == &self.domain || !extras.insert(extra.as_str()) {
                issues.push(ruta, format!("dominio extra '{extra}' duplicado"));
            }
        }
    }

    pub(super) fn validar_healthcheck(&self, base: &str, issues: &mut Issues) {
        let Some(healthcheck) = &self.healthcheck else {
            return;
        };
        let ruta = format!("{base}.healthcheck");
        if !healthcheck.path.starts_with('/')
            || healthcheck.path.chars().any(char::is_whitespace)
        {
            issues.push(
                format!("{ruta}.path"),
                "path invalido: debe empezar con '/' y sin espacios",
            );
        }
        if healthcheck.timeout_seconds == 0 || healthcheck.timeout_seconds > 300 {
            issues.push(
                format!("{ruta}.timeout_seconds"),
                "timeout_seconds fuera de rango (1..=300)",
            );
        }
        for (j, patron) in healthcheck.fatal_patterns.iter().enumerate() {
            if patron.trim().is_empty() {
                issues.push(format!("{ruta}.fatal_patterns[{j}]"), "patron vacio");
            }
        }
    }

    pub(super) fn validar_secretos(&self, base: &str, issues: &mut Issues) {
        for clave in self.secrets.keys() {
            if !es_variable_entorno(clave) {
                issues.push(
                    format!("{base}.secrets.{clave}"),
                    "nombre de secreto invalido: usa [A-Za-z_][A-Za-z0-9_]*",
                );
            }
        }
    }

    pub(super) fn validar_volumenes(&self, base: &str, issues: &mut Issues) {
        let mut destinos = BTreeSet::new();
        for (j, volume) in self.volumes.iter().enumerate() {
            let ruta = format!("{base}.volumes[{j}]");
            if !es_ruta_relativa(&volume.source) {
                issues.push(
                    format!("{ruta}.source"),
                    "source invalido: volumen nombrado o ruta relativa portable (sin '/', '..' ni unidad Windows)",
                );
            }
            if !es_ruta_absoluta(&volume.target) {
                issues.push(
                    format!("{ruta}.target"),
                    "target invalido: ruta absoluta dentro del contenedor (sin '..')",
                );
            }
            if !destinos.insert(volume.target.as_str()) {
                issues.push(
                    format!("{ruta}.target"),
                    format!("target '{}' duplicado en el sitio", volume.target),
                );
            }
        }
    }

    pub(super) fn validar_tls_rollback_backup(&self, base: &str, issues: &mut Issues) {
        if let Some(tls) = &self.tls {
            tls.validate(&format!("{base}.tls"), issues);
        }
        if let Some(rollback) = &self.rollback {
            if rollback.keep_releases == 0 || rollback.keep_releases > 100 {
                issues.push(
                    format!("{base}.rollback.keep_releases"),
                    "keep_releases fuera de rango (1..=100)",
                );
            }
        }
        self.validar_backup(base, issues);
    }

    fn validar_backup(&self, base: &str, issues: &mut Issues) {
        let Some(backup) = &self.backup else {
            return;
        };
        for (j, ruta_backup) in backup.source_paths.iter().enumerate() {
            if !es_ruta_absoluta(ruta_backup) {
                issues.push(
                    format!("{base}.backup.source_paths[{j}]"),
                    "ruta invalida: absoluta dentro del contenedor (sin '..')",
                );
            }
        }
    }
}

impl Tls {
    pub(super) fn validate(&self, base: &str, issues: &mut Issues) {
        if !self.enabled {
            self.validar_deshabilitado(base, issues);
            return;
        }
        match self.provider.unwrap_or(TlsProvider::LetsEncrypt) {
            TlsProvider::None => issues.push(
                format!("{base}.provider"),
                "tls.enabled = true es incompatible con provider = \"none\"",
            ),
            TlsProvider::LetsEncrypt => self.validar_letsencrypt(base, issues),
            TlsProvider::Custom => self.validar_custom(base, issues),
        }
    }

    fn validar_deshabilitado(&self, base: &str, issues: &mut Issues) {
        if self.provider.is_some_and(|p| p != TlsProvider::None) {
            issues.push(
                format!("{base}.provider"),
                "tls.enabled = false exige provider = \"none\" (u omitirlo)",
            );
        }
        if self.cert_path.is_some() || self.key_path.is_some() {
            issues.push(
                format!("{base}.cert_path"),
                "tls deshabilitado no debe declarar cert_path/key_path",
            );
        }
    }

    fn validar_letsencrypt(&self, base: &str, issues: &mut Issues) {
        if self.cert_path.is_some() || self.key_path.is_some() {
            issues.push(
                format!("{base}.provider"),
                "provider = \"letsencrypt\" no usa cert_path/key_path",
            );
        }
        if let Some(email) = &self.email {
            if !es_email(email) {
                issues.push(format!("{base}.email"), "email invalido para ACME");
            }
        }
    }

    fn validar_custom(&self, base: &str, issues: &mut Issues) {
        validar_ruta_certificado(base, "cert_path", self.cert_path.as_deref(), issues);
        validar_ruta_certificado(base, "key_path", self.key_path.as_deref(), issues);
    }
}

fn validar_ruta_certificado(
    base: &str,
    campo: &str,
    ruta: Option<&str>,
    issues: &mut Issues,
) {
    match ruta {
        Some(valor) if es_ruta_absoluta(valor) => {}
        Some(_) => issues.push(
            format!("{base}.{campo}"),
            format!("{campo} invalido: ruta absoluta del servidor"),
        ),
        None => issues.push(
            format!("{base}.{campo}"),
            format!("provider = \"custom\" requiere {campo}"),
        ),
    }
}
