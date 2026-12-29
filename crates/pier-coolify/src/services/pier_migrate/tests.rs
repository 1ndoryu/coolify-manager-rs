/* Tests del motor pier-migrate: validacion, manifiesto, plan, script y parseo. */

use super::plantillas::{build_migrate_script, DELIMITADOR_DEPLOY};
use super::tipos::{DestinoSpec, MigrateParams, MigrateSpec, RuntimeDestino, RuntimeOrigen};
use super::{build_pier_toml, parse_migrate_output, plan_migrate};

use pier_core::error::CoolifyError;
use pier_core::manifest::{Manifest, Runtime};

use std::path::Path;

fn construir(
    origen: &str,
    destino: &str,
    image: Option<&str>,
    artifact: Option<&Path>,
    dns: Option<&str>,
) -> Result<MigrateSpec, CoolifyError> {
    let env = vec![
        "APP_ENV=produccion".to_string(),
        "DB_PASS=clave-db-1".to_string(),
    ];
    let params = MigrateParams {
        site: "blog",
        fqdn: "blog.ejemplo.test",
        origen,
        destino,
        source: (origen != "nativo").then_some("blog"),
        health_path: "/salud",
        env: &env,
        env_file: None,
        image,
        container_port: 3000,
        artifact,
        binary: None,
        dns_ip: dns,
    };
    MigrateSpec::build(&params)
}

fn spec_compose(origen: &str) -> MigrateSpec {
    construir(origen, "compose", Some("ghcr.io/acme/blog:1.0.0"), None, None).unwrap()
}

fn spec_nativo(origen: &str) -> MigrateSpec {
    let dir = tempfile::tempdir().unwrap();
    let artefacto = dir.path().join("app");
    std::fs::write(&artefacto, "hola").unwrap();
    construir(origen, "nativo", None, Some(&artefacto), Some("203.0.113.50")).unwrap()
}

#[test]
fn validacion_rechaza_combinaciones_invalidas() {
    assert!(construir("docker", "nativo", None, Some(Path::new("x")), None).is_err());
    assert!(construir("contenedor", "docker", None, None, None).is_err());
    assert!(construir("contenedor", "compose", None, None, None).is_err());
    assert!(construir("contenedor", "nativo", None, None, None).is_err());
    assert!(construir("contenedor", "compose", Some("ghcr.io/acme/blog:1.0.0"), None, Some("no-ip")).is_err());
    let dir = tempfile::tempdir().unwrap();
    let artefacto = dir.path().join("app");
    std::fs::write(&artefacto, "hola").unwrap();
    assert!(construir("contenedor", "compose", Some("ghcr.io/acme/blog:1.0.0"), Some(&artefacto), None).is_err());
    assert!(construir("nativo", "compose", Some("ghcr.io/acme/blog:1.0.0"), None, None).is_ok());
}

#[test]
fn spec_expone_data_dir_release_y_artefacto_por_destino() {
    let compose = spec_compose("coolify");
    assert_eq!(compose.origen, RuntimeOrigen::Coolify);
    assert_eq!(compose.destino, RuntimeDestino::Compose);
    assert_eq!(compose.data_dir(), "/srv/hosting/blog/data");
    assert_eq!(compose.container_port(), 3000);
    assert!(compose.artifact().is_none());
    assert_eq!(compose.source.as_deref(), Some("blog"));
    assert!(matches!(compose.spec, DestinoSpec::Compose(_)));

    let nativo = spec_nativo("contenedor");
    assert_eq!(nativo.data_dir(), "/srv/native/blog/data");
    assert_eq!(nativo.container_port(), 0);
    assert!(nativo.artifact().is_some());
    assert_eq!(nativo.source.as_deref(), Some("blog"));
    assert_eq!(nativo.dns_ip.as_deref(), Some("203.0.113.50"));
    assert!(matches!(nativo.spec, DestinoSpec::Nativo(_)));

    let release = compose.release_id();
    assert_eq!(release, spec_compose("coolify").release_id());
    assert_eq!(release.len(), 12);
    assert!(release.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    assert_ne!(release, nativo.release_id());
}

#[test]
fn plan_tiene_cinco_acciones_y_no_filtra_entorno() {
    let compose = spec_compose("coolify");
    let plan = plan_migrate(&compose, "principal").unwrap();
    let ids = plan
        .actions
        .iter()
        .map(|accion| accion.id.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        ids,
        vec![
            "migrate:blog:cut",
            "migrate:blog:data",
            "migrate:blog:inspect",
            "migrate:blog:rollback",
            "migrate:blog:start",
        ]
    );
    assert!(plan.actions.iter().all(|accion| accion.mutates));
    assert!(plan
        .actions
        .iter()
        .all(|accion| accion.runtime.as_deref() == Some("compose")));
    let json = plan.to_json_compact().unwrap();
    assert!(!json.contains("clave-db-1"));
    assert!(!json.contains("produccion"));
    assert_eq!(plan.plan_hash, plan_migrate(&compose, "principal").unwrap().plan_hash);

    let nativo = spec_nativo("contenedor");
    let plan_nativo = plan_migrate(&nativo, "principal").unwrap();
    assert!(plan_nativo
        .actions
        .iter()
        .all(|accion| accion.runtime.as_deref() == Some("native")));
    assert_ne!(plan.plan_hash, plan_nativo.plan_hash);
}

#[test]
fn manifiesto_generado_parsea_para_compose_y_nativo() {
    let compose = build_pier_toml(&spec_compose("coolify"), "principal", "203.0.113.10", "deploy");
    let manifest = Manifest::parse(&compose).unwrap();
    assert_eq!(manifest.servers.len(), 1);
    assert_eq!(manifest.servers[0].host, "203.0.113.10");
    let sitio = &manifest.sites[0];
    assert_eq!(sitio.name, "blog");
    assert_eq!(sitio.runtime, Runtime::Compose);
    assert_eq!(sitio.domain, "blog.ejemplo.test");
    assert_eq!(sitio.healthcheck.as_ref().unwrap().path, "/salud");
    assert_eq!(sitio.secrets.len(), 2);
    assert!(sitio.secrets.contains_key("APP_ENV"));
    assert!(sitio.secrets.contains_key("DB_PASS"));
    assert_eq!(sitio.volumes[0].source, "data");
    assert_eq!(sitio.volumes[0].target, "/data");
    assert_eq!(sitio.compose.as_ref().unwrap().image.as_deref(), Some("ghcr.io/acme/blog:1.0.0"));
    assert!(sitio.native.is_none());
    assert!(!compose.contains("clave-db-1"));

    let nativo = build_pier_toml(&spec_nativo("contenedor"), "principal", "203.0.113.10", "deploy");
    let manifest = Manifest::parse(&nativo).unwrap();
    let sitio = &manifest.sites[0];
    assert_eq!(sitio.runtime, Runtime::Native);
    let native = sitio.native.as_ref().unwrap();
    assert_eq!(native.service_name, "pier-blog@.service");
    assert_eq!(native.release_dir, "/srv/native/blog/releases");
    assert_eq!(native.binary, "app");
    assert_eq!(native.user.as_deref(), Some("pier-blog"));
    assert!(sitio.compose.is_none());
    assert!(!nativo.contains("clave-db-1"));
}

#[test]
fn script_migracion_ordena_fases_y_embebe_el_deploy_destino() {
    let compose = spec_compose("coolify");
    let release = compose.release_id();
    let script = build_migrate_script(&compose, &release);
    assert!(script.starts_with("set -euo pipefail\n"));
    assert_eq!(script.matches(&format!("\n{DELIMITADOR_DEPLOY}\n")).count(), 1);
    assert!(script.contains("MIGRATE_STATUS migrated"));
    assert!(script.contains("revertir_destino() {"));
    assert!(script.contains("docker stop \"$source_ref\""));
    assert!(script.contains("docker inspect -f '{{index .Config.Labels \"coolify.managed\"}}' \"$source_ref\""));
    assert!(script.contains("REASON env_faltante"));
    assert!(script.contains("DATA_SHA256"));
    let inspeccion = script.find("emitir SOURCE_RUNNING").unwrap();
    let deploy = script.find("cat >\"$work/deploy.sh\"").unwrap();
    let paralelo = script.find("emitir PARALLEL_OK 1").unwrap();
    let corte = script.find("docker stop \"$source_ref\"").unwrap();
    let cierre = script.find("emitir MIGRATE_STATUS migrated").unwrap();
    assert!(inspeccion < deploy && deploy < paralelo && paralelo < corte && corte < cierre);
    assert!(script.contains("DEPLOY_STATUS"));
    assert!(!script.contains("clave-db-1"));

    let nativo = spec_nativo("contenedor");
    let release_nativo = nativo.release_id();
    let script = build_migrate_script(&nativo, &release_nativo);
    assert!(script.contains("docker stop \"$source_ref\""));
    assert!(!script.contains("then\nelse"));
    assert!(script.contains("dns_file=\"$root/etc/pier/dns/$fqdn.a\""));
    assert!(script.contains("emitir DNS_CUT \"$dns_cut\""));
    assert!(script.contains("REASON parar_origen"));
    assert!(script.contains("REASON postcorte"));
    assert_eq!(script.matches(&format!("\n{DELIMITADOR_DEPLOY}\n")).count(), 1);
    assert!(script.contains(&format!("release_id='{release_nativo}'")));

    let desde_nativo = spec_compose("nativo");
    let release_compose = desde_nativo.release_id();
    let script = build_migrate_script(&desde_nativo, &release_compose);
    assert!(script.contains("systemctl disable \"pier-${site}@${src_release}.service\""));
    assert!(script.contains("systemctl stop \"pier-${site}@${src_release}.service\""));
    assert!(script.contains("src_dir=\"$(readlink -f \"$native_root/current\")\""));
    assert!(script.contains("origen='nativo'"));
    assert!(script.contains("destino='compose'"));
}

#[test]
fn parse_migrate_output_lee_contrato_y_rollback() {
    let ok = "\
SOURCE_REFERENCE=blog
SOURCE_IMAGE=node:24
SOURCE_ENV_KEYS=APP_ENV DB_PASS
DATA_ESTADO=copiado
DATA_DB=sqlite
DATA_SHA256=abc123
MIGRATE_STATUS=migrated
FROM=contenedor
TO=nativo
RELEASE_ID=0123456789ab
PREVIOUS_RELEASE=
PORT=21500
HEALTH=ok
PARALLEL_OK=1
SOURCE_STOPPED=1
DNS_CUT=1
ROLLED_BACK=0
";
    let salida = parse_migrate_output(ok);
    assert_eq!(salida.status, "migrated");
    assert_eq!(salida.release_id, "0123456789ab");
    assert_eq!(salida.port, Some(21500));
    assert_eq!(salida.source_reference, "blog");
    assert_eq!(salida.source_image.as_deref(), Some("node:24"));
    assert_eq!(salida.source_env_keys, vec!["APP_ENV", "DB_PASS"]);
    assert!(salida.parallel_ok && salida.source_stopped && salida.dns_cut);
    assert!(!salida.rolled_back);
    assert!(salida.previous_release.is_none());

    let fallo = "MIGRATE_STATUS=failed\nREASON=env_faltante\nFALTAN=DB_PASS SECRET_KEY\nROLLED_BACK=0\n";
    let salida = parse_migrate_output(fallo);
    assert_eq!(salida.status, "failed");
    assert_eq!(salida.reason.as_deref(), Some("env_faltante"));
    assert_eq!(salida.faltan, vec!["DB_PASS", "SECRET_KEY"]);
    assert!(!salida.rolled_back);
    assert_eq!(parse_migrate_output("basura sin contrato").status, "");
}

#[test]
fn scripts_generados_tienen_sintaxis_bash_valida() {
    let dir = tempfile::tempdir().unwrap();
    let artefacto = dir.path().join("app");
    std::fs::write(&artefacto, "hola").unwrap();
    let casos = [
        construir("coolify", "compose", Some("ghcr.io/acme/blog:1.0.0"), None, Some("203.0.113.50")),
        construir("contenedor", "compose", Some("ghcr.io/acme/blog:1.0.0"), None, None),
        construir("nativo", "compose", Some("ghcr.io/acme/blog:1.0.0"), None, Some("203.0.113.50")),
        construir("coolify", "nativo", None, Some(&artefacto), None),
        construir("contenedor", "nativo", None, Some(&artefacto), Some("203.0.113.50")),
        construir("nativo", "nativo", None, Some(&artefacto), None),
    ];
    for (i, spec) in casos.iter().enumerate() {
        let spec = spec.as_ref().unwrap();
        let script = build_migrate_script(spec, &spec.release_id());
        let ruta = dir.path().join(format!("migrate-{i}.sh"));
        std::fs::write(&ruta, script).unwrap();
        let salida = std::process::Command::new("bash")
            .arg("-n")
            .arg(&ruta)
            .output()
            .unwrap();
        assert!(
            salida.status.success(),
            "bash -n fallo para {} -> {}: {}",
            spec.origen.as_str(),
            spec.destino.as_str(),
            String::from_utf8_lossy(&salida.stderr)
        );
    }
}
