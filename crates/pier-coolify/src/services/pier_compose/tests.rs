/* Tests del motor pier-compose: validacion, plantillas, plan y parseo. */

use super::plantillas::{build_caddy_site, build_compose_yaml, build_env_file, build_release_env};
use super::tipos::ComposeDeploySpec;
use super::validacion::{
    formatear_env_valor, parsear_env, release_id, validar_fqdn, validar_health_path,
    validar_imagen, validar_site,
};
use super::{build_deploy_script, parse_deploy_output, plan_deploy};

use base64::Engine;

fn spec() -> ComposeDeploySpec {
    ComposeDeploySpec::build(
        "blog",
        "blog.ejemplo.test",
        "ghcr.io/acme/app:1.4.0",
        8080,
        "/salud",
        &[
            "APP_ENV=produccion".to_string(),
            "DB_PASS=clave-db-1".to_string(),
        ],
        None,
    )
    .unwrap()
}

#[test]
fn imagen_oci_exige_tag_fijo_o_digest() {
    assert!(validar_imagen("nginx:1.27-alpine").is_ok());
    assert!(validar_imagen("ghcr.io/acme/app:1.4.0").is_ok());
    assert!(validar_imagen("localhost:5000/app:1.0").is_ok());
    let digest = format!("app@sha256:{}", "a".repeat(64));
    assert!(validar_imagen(&digest).is_ok());
    assert!(validar_imagen("nginx:latest").is_err());
    assert!(validar_imagen("nginx:LATEST").is_err());
    assert!(validar_imagen("nginx").is_err());
    assert!(validar_imagen("").is_err());
    assert!(validar_imagen("nginx:1.27 alpine").is_err());
    assert!(validar_imagen("NGINX:1.27").is_err());
    assert!(validar_imagen("app@sha256:corta").is_err());
    assert!(validar_imagen("app@md5:abc").is_err());
}

#[test]
fn sitio_dominio_y_health_path_tienen_lista_blanca() {
    assert_eq!(validar_site("blog").unwrap(), "blog");
    assert_eq!(validar_site("mi-sitio-2").unwrap(), "mi-sitio-2");
    assert!(validar_site("Blog").is_err());
    assert!(validar_site("-blog").is_err());
    assert!(validar_site("blog/x").is_err());
    assert!(validar_site("").is_err());
    assert_eq!(validar_fqdn("blog.ejemplo.test").unwrap(), "blog.ejemplo.test");
    assert!(validar_fqdn("localhost").is_err());
    assert!(validar_fqdn("blog..test").is_err());
    assert!(validar_fqdn("-blog.test").is_err());
    assert!(validar_fqdn("blog.ejemplo.test;id").is_err());
    assert_eq!(validar_health_path("/salud").unwrap(), "/salud");
    assert_eq!(validar_health_path("/").unwrap(), "/");
    assert!(validar_health_path("salud").is_err());
    assert!(validar_health_path("/salud?x=1").is_err());
    assert!(validar_health_path("/salud;id").is_err());
}

#[test]
fn entorno_se_formatea_y_valida_sin_saltos() {
    assert_eq!(formatear_env_valor("produccion"), "produccion");
    assert_eq!(formatear_env_valor("con espacio"), "'con espacio'");
    assert_eq!(formatear_env_valor("a#b$c"), "'a#b$c'");
    assert_eq!(formatear_env_valor("di'ho"), "\"di'ho\"");
    assert_eq!(formatear_env_valor("di\"ho"), "'di\"ho'");
    let items = vec!["APP_ENV=produccion".to_string(), "DB_PASS=clave-db-1".to_string()];
    let parsed = parsear_env(&items, None).unwrap();
    assert_eq!(parsed[0].0, "APP_ENV");
    assert_eq!(parsed[1].0, "DB_PASS");
    assert!(parsear_env(&["SIN_IGUAL".to_string()], None).is_err());
    assert!(parsear_env(&["1MALA=x".to_string()], None).is_err());
    assert!(parsear_env(&["CLAVE=a\nb".to_string()], None).is_err());
    let dir = tempfile::tempdir().unwrap();
    let ruta = dir.path().join(".env");
    std::fs::write(&ruta, "# comentario\nAPP_ENV=staging\nDB_PASS=otra-clave\n").unwrap();
    let parsed = parsear_env(&["APP_ENV=produccion".to_string()], Some(&ruta)).unwrap();
    assert_eq!(parsed[0], ("APP_ENV".to_string(), "produccion".to_string()));
    assert_eq!(parsed[1], ("DB_PASS".to_string(), "otra-clave".to_string()));
}

#[test]
fn release_id_es_determinista_y_sensible_a_la_especificacion() {
    let base = spec();
    let id = release_id(&base);
    assert_eq!(id.len(), 12);
    assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(id, release_id(&spec()));
    let mut otra_imagen = spec();
    otra_imagen.image = "ghcr.io/acme/app:1.4.1".to_string();
    assert_ne!(id, release_id(&otra_imagen));
    let mut otro_env = spec();
    otro_env.env[1].1 = "clave-db-2".to_string();
    assert_ne!(id, release_id(&otro_env));
    let mut otro_dominio = spec();
    otro_dominio.fqdn = "otro.ejemplo.test".to_string();
    assert_ne!(id, release_id(&otro_dominio));
    let mut otro_puerto = spec();
    otro_puerto.container_port = 9090;
    assert_ne!(id, release_id(&otro_puerto));
    let mut otro_health = spec();
    otro_health.health_path = "/healthz".to_string();
    assert_ne!(id, release_id(&otro_health));
}

#[test]
fn plantillas_generan_compose_env_y_caddy() {
    let s = spec();
    let id = release_id(&s);
    let compose = build_compose_yaml(&s, &id);
    assert!(compose.contains("image: ghcr.io/acme/app:1.4.0"));
    assert!(compose.contains("'127.0.0.1:__PIER_PORT__:8080'"));
    assert!(compose.contains("env_file:"));
    assert!(compose.contains("healthcheck:"));
    assert!(compose.contains("http://127.0.0.1:8080/salud"));
    assert!(compose.contains(&format!("pier.release: \"{id}\"")));
    let env = build_env_file(&s);
    assert_eq!(env, "APP_ENV=produccion\nDB_PASS=clave-db-1\n");
    let release_env = build_release_env(&s, &id);
    assert!(release_env.contains(&format!("PIER_RELEASE_ID={id}")));
    assert!(release_env.contains("PIER_RELEASE_PORT=__PIER_PORT__"));
    let caddy = build_caddy_site(&s.fqdn);
    assert!(caddy.starts_with("blog.ejemplo.test {"));
    assert!(caddy.contains("reverse_proxy 127.0.0.1:__PIER_PORT__"));
    assert!(caddy.contains("X-Content-Type-Options nosniff"));
}

#[test]
fn data_mount_anade_volumen_al_compose_y_entra_en_el_release_id() {
    let base = spec();
    let con_datos = base.clone().con_data_mount(Some("/data")).unwrap();
    let compose = build_compose_yaml(&con_datos, "abc123def456");
    assert!(
        compose.contains("    volumes:\n      - /srv/hosting/blog/data:/data\n"),
        "{compose}"
    );
    assert!(!build_compose_yaml(&base, "abc123def456").contains("volumes:"));
    assert_ne!(release_id(&base), release_id(&con_datos));
    assert_eq!(release_id(&con_datos), release_id(&base.clone().con_data_mount(Some("/data")).unwrap()));
    assert!(base.clone().con_data_mount(Some("data")).is_err());
    assert!(base.clone().con_data_mount(Some("/data/../etc")).is_err());
    assert!(base.clone().con_data_mount(Some("/")).is_err());
    let id = release_id(&con_datos);
    let script = build_deploy_script(&con_datos, &id);
    assert!(script.contains("mkdir -p \"$release_dir\" \"$data_dir\""));
    let embebido = blob_de(&script, "> \"$release_dir/compose.yml\"");
    assert!(embebido.contains("/srv/hosting/blog/data:/data"), "{embebido}");
    assert!(script.contains("s#/srv/#$root/srv/#g"));
}

#[test]
fn tenant_aisla_arbol_red_y_release() {
    let base = spec();
    let con_tenant = base.clone().con_tenant(Some("acme")).unwrap();
    assert_ne!(release_id(&base), release_id(&con_tenant));
    let compose = build_compose_yaml(&con_tenant, "abc123def456");
    assert!(compose.contains("      pier.tenant: \"acme\"\n"), "{compose}");
    assert!(compose.contains("networks:\n  default:\n    name: pier-t-acme\n    external: true\n"), "{compose}");
    assert!(!build_compose_yaml(&base, "abc123def456").contains("networks:"));
    let con_datos = con_tenant.clone().con_data_mount(Some("/data")).unwrap();
    let yaml = build_compose_yaml(&con_datos, "abc123def456");
    assert!(yaml.contains("- /srv/tenants/acme/data/blog:/data\n"), "{yaml}");
    let id = release_id(&con_datos);
    let script = build_deploy_script(&con_datos, &id);
    assert!(script.contains("tenant='acme'"));
    assert!(script.contains("umask 027"));
    assert!(script.contains("tenant_root=\"$root/srv/tenants/$tenant\""));
    assert!(script.contains("site_root=\"$tenant_root/sites/$site\""));
    assert!(script.contains("data_dir=\"$tenant_root/data/$site\""));
    let embebido = blob_de(&script, "> \"$release_dir/compose.yml\"");
    assert!(embebido.contains("/srv/tenants/acme/data/blog:/data"), "{embebido}");
    assert!(script.contains("s#/srv/#$root/srv/#g"));
    let sin_tenant = build_deploy_script(&base, &release_id(&base));
    assert!(!sin_tenant.contains("tenant_root="));
    assert!(base.clone().con_tenant(Some("Acme")).is_err());
    assert!(base.clone().con_tenant(Some("acme-")).is_err());
}

fn blob_de(script: &str, marca: &str) -> String {
    let linea = script
        .lines()
        .find(|linea| linea.contains(marca))
        .expect("linea con la marca");
    let prefijo = "printf '%s' '";
    let inicio = linea.find(prefijo).expect("prefijo printf") + prefijo.len();
    let resto = &linea[inicio..];
    let fin = resto.find('\'').expect("comilla final");
    let crudo = &resto[..fin];
    String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(crudo)
            .expect("base64 valido"),
    )
    .expect("utf8")
}

#[test]
fn script_remoto_empotra_archivos_y_contiene_el_flanco_azul_verde() {
    let s = spec();
    let id = release_id(&s);
    let script = build_deploy_script(&s, &id);
    assert!(script.starts_with("set -euo pipefail\n"));
    assert!(script.contains("site='blog'"));
    assert!(script.contains(&format!("release_id='{id}'")));
    assert!(script.contains("root=\"${PIER_ROOT:-}\""));
    assert!(script.contains("DEPLOY_STATUS unchanged"));
    assert!(script.contains("DEPLOY_STATUS deployed"));
    assert!(script.contains("DEPLOY_STATUS failed"));
    assert!(script.contains("ROLLED_BACK 1"));
    assert!(script.contains("caddy validate --config \"$caddy_config\""));
    assert!(script.contains("mv -Tf \"$current_link.tmp\" \"$current_link\""));
    assert!(script.contains("chmod 600 \"$release_dir/.env\""));
    assert!(script.contains("compose -p \"${site}-${previous}\""));
    let compose = blob_de(&script, "> \"$release_dir/compose.yml\"");
    assert!(compose.contains("image: ghcr.io/acme/app:1.4.0"));
    assert!(compose.contains("__PIER_PORT__:8080"));
    let env = blob_de(&script, "> \"$release_dir/.env\"");
    assert_eq!(env, "APP_ENV=produccion\nDB_PASS=clave-db-1\n");
    let caddy = blob_de(&script, "> \"$caddy_available.new\"");
    assert!(caddy.contains("reverse_proxy 127.0.0.1:__PIER_PORT__"));
    let release_env = blob_de(&script, "> \"$release_dir/release.env\"");
    assert!(release_env.contains("PIER_RELEASE_PORT=__PIER_PORT__"));
}

#[test]
fn parse_deploy_output_lee_el_contrato_del_script() {
    let salida = parse_deploy_output(
        "ruido\nDEPLOY_STATUS=deployed\nRELEASE_ID=abc123def456\nPREVIOUS_RELEASE=111222333444\nHEALTH=ok\nROLLED_BACK=0\nPORT=21007\nFQDN=blog.ejemplo.test\n",
    );
    assert_eq!(salida.status, "deployed");
    assert_eq!(salida.release_id, "abc123def456");
    assert_eq!(salida.previous_release.as_deref(), Some("111222333444"));
    assert_eq!(salida.health, "ok");
    assert!(!salida.rolled_back);
    assert_eq!(salida.port, Some(21007));
    let fallo = parse_deploy_output(
        "DEPLOY_STATUS=failed\nREASON=healthcheck\nHEALTH=failed\nPREVIOUS_RELEASE=\nROLLED_BACK=1\n",
    );
    assert_eq!(fallo.status, "failed");
    assert_eq!(fallo.reason.as_deref(), Some("healthcheck"));
    assert!(fallo.rolled_back);
    assert_eq!(fallo.previous_release, None);
}

#[test]
fn plan_es_verificable_y_no_filtra_valores_de_entorno() {
    let s = spec();
    let plan = plan_deploy(&s, "default").unwrap();
    assert_eq!(plan.actions.len(), 4);
    assert_eq!(plan.changes, 4);
    assert_eq!(plan.plan_hash.len(), 64);
    assert_eq!(plan.plan_hash, plan_deploy(&s, "default").unwrap().plan_hash);
    let json = plan.to_json_compact().unwrap();
    assert!(!json.contains("clave-db-1"));
    assert!(!json.contains("produccion"));
    assert!(json.contains("compose-release"));
    assert!(json.contains("compose-rollback"));
    assert!(plan.actions.iter().all(|a| a.server.as_deref() == Some("default")));
    let otro = plan_deploy(&s, "respaldo").unwrap();
    assert_ne!(plan.plan_hash, otro.plan_hash);
}
