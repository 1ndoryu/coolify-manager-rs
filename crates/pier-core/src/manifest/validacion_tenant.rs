/*
 * Validacion de tenants multi-cliente (`[[tenants]]`, PR-013).
 *
 * Cada tenant tiene id unico valido como sufijo Linux/Docker, cuotas dentro de
 * rango, sitios existentes en el manifiesto, un solo servidor por tenant y
 * ningun sitio `runtime = "coolify"` (el aislamiento aplica a compose/native).
 */

use std::collections::{BTreeMap, BTreeSet};

use super::reglas::es_id_tenant;
use super::tipos::{
    Manifest, Runtime, Tenant, TENANT_CPU_PCT, TENANT_DISK_MB, TENANT_MEMORY_MB, TENANT_TASKS_MAX,
};
use super::validacion::Issues;

impl Manifest {
    pub(super) fn validar_tenants(&self, issues: &mut Issues) {
        let mut ids = BTreeSet::new();
        let mut dueno_sitio: BTreeMap<&str, &str> = BTreeMap::new();
        for (i, tenant) in self.tenants.iter().enumerate() {
            let base = format!("tenants[{i}]");
            tenant.validate(&base, self, issues);
            if !ids.insert(tenant.id.as_str()) {
                issues.push(
                    format!("{base}.id"),
                    format!("tenant '{}' duplicado", tenant.id),
                );
            }
            registrar_sitios(&base, tenant, &mut dueno_sitio, issues);
        }
    }
}

fn registrar_sitios<'a>(
    base: &str,
    tenant: &'a Tenant,
    dueno_sitio: &mut BTreeMap<&'a str, &'a str>,
    issues: &mut Issues,
) {
    for sitio in &tenant.sites {
        let Some(previo) = dueno_sitio.insert(sitio.as_str(), tenant.id.as_str()) else {
            continue;
        };
        if previo != tenant.id {
            issues.push(
                format!("{base}.sites"),
                format!(
                    "sitio '{sitio}' asignado a los tenants '{previo}' y '{}'",
                    tenant.id
                ),
            );
        }
    }
}

impl Tenant {
    fn validate(&self, base: &str, manifest: &Manifest, issues: &mut Issues) {
        if !es_id_tenant(&self.id) {
            issues.push(
                format!("{base}.id"),
                "id invalido: usa [a-z0-9][a-z0-9-]{1,23} sin guion final",
            );
        }
        if self
            .name
            .as_deref()
            .is_some_and(|nombre| nombre.trim().is_empty())
        {
            issues.push(format!("{base}.name"), "name no puede ser vacio");
        }
        validar_rango(
            &format!("{base}.cpu_pct"),
            "cpu_pct",
            u64::from(self.cpu_pct),
            (u64::from(TENANT_CPU_PCT.0), u64::from(TENANT_CPU_PCT.1)),
            issues,
        );
        validar_rango(
            &format!("{base}.memory_mb"),
            "memory_mb",
            self.memory_mb,
            TENANT_MEMORY_MB,
            issues,
        );
        validar_rango(
            &format!("{base}.tasks_max"),
            "tasks_max",
            u64::from(self.tasks_max),
            (u64::from(TENANT_TASKS_MAX.0), u64::from(TENANT_TASKS_MAX.1)),
            issues,
        );
        validar_rango(
            &format!("{base}.disk_mb"),
            "disk_mb",
            self.disk_mb,
            TENANT_DISK_MB,
            issues,
        );
        self.validar_sitios(base, manifest, issues);
    }

    fn validar_sitios(&self, base: &str, manifest: &Manifest, issues: &mut Issues) {
        if self.sites.is_empty() {
            issues.push(format!("{base}.sites"), "declara al menos un sitio");
            return;
        }
        let mut servidor: Option<&str> = None;
        let mut vistos = BTreeSet::new();
        for sitio in &self.sites {
            validar_sitio(base, sitio, manifest, &mut servidor, &mut vistos, issues);
        }
    }
}

fn validar_rango(
    ruta: &str,
    campo: &str,
    valor: u64,
    rango: (u64, u64),
    issues: &mut Issues,
) {
    if !(rango.0..=rango.1).contains(&valor) {
        issues.push(
            ruta,
            format!("{campo} fuera de rango ({}..={})", rango.0, rango.1),
        );
    }
}

fn validar_sitio<'a>(
    base: &str,
    sitio: &'a str,
    manifest: &'a Manifest,
    servidor: &mut Option<&'a str>,
    vistos: &mut BTreeSet<&'a str>,
    issues: &mut Issues,
) {
    if !vistos.insert(sitio) {
        issues.push(
            format!("{base}.sites"),
            format!("sitio '{sitio}' repetido en el tenant"),
        );
        return;
    }
    let Some(site) = manifest.sites.iter().find(|site| site.name == sitio) else {
        issues.push(
            format!("{base}.sites"),
            format!("sitio '{sitio}' no existe en [[sites]]"),
        );
        return;
    };
    if site.runtime == Runtime::Coolify {
        issues.push(
            format!("{base}.sites"),
            format!("sitio '{sitio}' usa runtime = \"coolify\"; el tenant exige compose o native"),
        );
    }
    match servidor {
        None => *servidor = Some(site.server.as_str()),
        Some(previo) if *previo != site.server => issues.push(
            format!("{base}.sites"),
            format!(
                "sitio '{sitio}' vive en otro servidor ('{}'); un tenant pertenece a un solo servidor",
                site.server
            ),
        ),
        Some(_) => {}
    }
}
