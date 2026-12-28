/*
 * Validacion de los bloques de runtime del sitio (`coolify | compose | native`).
 *
 * Cada runtime exige su bloque (`[sites.coolify]`, `[sites.compose]` o
 * `[sites.native]`) y rechaza los bloques de los otros runtimes.
 */

use super::reglas::{es_ruta_absoluta, es_ruta_relativa};
use super::tipos::{Runtime, Server, Site};
use super::validacion::Issues;

impl Site {
    pub(super) fn validar_runtime(&self, base: &str, servers: &[Server], issues: &mut Issues) {
        match self.runtime {
            Runtime::Coolify => self.validar_coolify(base, servers, issues),
            Runtime::Compose => self.validar_compose(base, issues),
            Runtime::Native => self.validar_native(base, issues),
        }
    }

    fn validar_coolify(&self, base: &str, servers: &[Server], issues: &mut Issues) {
        if self.compose.is_some() {
            issues.push(
                format!("{base}.compose"),
                "bloque compose no corresponde a runtime = \"coolify\"",
            );
        }
        if self.native.is_some() {
            issues.push(
                format!("{base}.native"),
                "bloque native no corresponde a runtime = \"coolify\"",
            );
        }
        let Some(coolify) = &self.coolify else {
            issues.push(
                format!("{base}.coolify"),
                "runtime = \"coolify\" requiere [sites.coolify]",
            );
            return;
        };
        if coolify.project_uuid.trim().is_empty() {
            issues.push(
                format!("{base}.coolify.project_uuid"),
                "project_uuid requerido",
            );
        }
        if coolify.server_uuid.trim().is_empty() {
            issues.push(
                format!("{base}.coolify.server_uuid"),
                "server_uuid requerido",
            );
        }
        if coolify
            .environment
            .as_deref()
            .is_some_and(|valor| valor.trim().is_empty())
        {
            issues.push(
                format!("{base}.coolify.environment"),
                "environment no puede ser vacio",
            );
        }
        if coolify
            .stack_uuid
            .as_deref()
            .is_some_and(|valor| valor.trim().is_empty())
        {
            issues.push(
                format!("{base}.coolify.stack_uuid"),
                "stack_uuid no puede ser vacio",
            );
        }
        let Some(server) = servers.iter().find(|server| server.name == self.server) else {
            return;
        };
        if server.coolify.is_none() {
            issues.push(
                format!("{base}.server"),
                format!(
                    "runtime = \"coolify\" requiere [servers.coolify] en el servidor '{}'",
                    self.server
                ),
            );
        }
    }

    fn validar_compose(&self, base: &str, issues: &mut Issues) {
        if self.coolify.is_some() {
            issues.push(
                format!("{base}.coolify"),
                "bloque coolify no corresponde a runtime = \"compose\"",
            );
        }
        if self.native.is_some() {
            issues.push(
                format!("{base}.native"),
                "bloque native no corresponde a runtime = \"compose\"",
            );
        }
        let Some(compose) = &self.compose else {
            issues.push(
                format!("{base}.compose"),
                "runtime = \"compose\" requiere [sites.compose]",
            );
            return;
        };
        if compose.compose_file.is_none() && compose.image.is_none() {
            issues.push(format!("{base}.compose"), "define compose_file o image");
        }
        if let Some(archivo) = &compose.compose_file {
            if !es_ruta_relativa(archivo) {
                issues.push(
                    format!("{base}.compose.compose_file"),
                    "compose_file invalido: ruta relativa portable (sin '/', '..' ni unidad Windows)",
                );
            }
        }
        if let Some(imagen) = &compose.image {
            if imagen.trim().is_empty() || imagen.chars().any(char::is_whitespace) {
                issues.push(
                    format!("{base}.compose.image"),
                    "image invalida: referencia OCI sin espacios",
                );
            }
        }
        if compose
            .service
            .as_deref()
            .is_some_and(|valor| valor.trim().is_empty())
        {
            issues.push(
                format!("{base}.compose.service"),
                "service no puede ser vacio",
            );
        }
    }

    fn validar_native(&self, base: &str, issues: &mut Issues) {
        if self.coolify.is_some() {
            issues.push(
                format!("{base}.coolify"),
                "bloque coolify no corresponde a runtime = \"native\"",
            );
        }
        if self.compose.is_some() {
            issues.push(
                format!("{base}.compose"),
                "bloque compose no corresponde a runtime = \"native\"",
            );
        }
        let Some(native) = &self.native else {
            issues.push(
                format!("{base}.native"),
                "runtime = \"native\" requiere [sites.native]",
            );
            return;
        };
        if native.service_name.trim().is_empty()
            || native.service_name.chars().any(char::is_whitespace)
        {
            issues.push(
                format!("{base}.native.service_name"),
                "service_name invalido: no vacio y sin espacios",
            );
        }
        if !es_ruta_absoluta(&native.release_dir) || native.release_dir.len() <= 1 {
            issues.push(
                format!("{base}.native.release_dir"),
                "release_dir invalido: ruta absoluta del servidor (sin '..')",
            );
        }
        if native.binary.trim().is_empty()
            || native.binary.contains('/')
            || native.binary.chars().any(char::is_whitespace)
        {
            issues.push(
                format!("{base}.native.binary"),
                "binary invalido: nombre de binario sin rutas ni espacios",
            );
        }
        if native
            .user
            .as_deref()
            .is_some_and(|usuario| {
                usuario.trim().is_empty() || usuario.chars().any(char::is_whitespace)
            })
        {
            issues.push(
                format!("{base}.native.user"),
                "user invalido: no vacio y sin espacios",
            );
        }
    }
}
