/* Tests del motor pier-native: validacion, plantillas, plan y script. */

use super::plantillas::{build_env_file, build_release_env, build_unit_template};
use super::tipos::NativeDeploySpec;
use super::validacion::{hash_artifact, release_id, validar_binary};
use super::{build_deploy_script, plan_deploy};

use std::path::Path;

fn escribir_artefacto(dir: &Path, nombre: &str, contenido: &str) -> std::path::PathBuf {
    let ruta = dir.join(nombre);
    std::fs::write(&ruta, contenido).unwrap();
    ruta
}

fn spec() -> NativeDeploySpec {
    let dir = tempfile::tempdir().unwrap();
    let artefacto = escribir_artefacto(dir.path(), "app", "hola");
    NativeDeploySpec::build(
        "blog",
        "blog.ejemplo.test",
        None,
        &artefacto,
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
fn binario_sin_rutas_ni_puntos_dobles() {
    assert_eq!(validar_binary("app").unwrap(), "app");
    assert_eq!(validar_binary("app-v1.js").unwrap(), "app-v1.js");
    assert_eq!(validar_binary("api_2.bin").unwrap(), "api_2.bin");
    assert!(validar_binary("").is_err());
    assert!(validar_binary("../app").is_err());
    assert!(validar_binary("bin/app").is_err());
    assert!(validar_binary(".oculto").is_err());
    assert!(validar_binary("-app").is_err());
    assert!(validar_binary("app con espacio").is_err());
    assert!(validar_binary(&"a".repeat(65)).is_err());
}

#[test]
fn artefacto_se_hashea_y_release_id_es_determinista() {
    let dir = tempfile::tempdir().unwrap();
    let ruta = escribir_artefacto(dir.path(), "app", "hola");
    let (sha, tamano) = hash_artifact(&ruta).unwrap();
    assert_eq!(
        sha,
        "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79"
    );
    assert_eq!(tamano, 4);
    let primero = spec();
    let segundo = spec();
    assert_eq!(primero.artifact_sha256, sha);
    assert_eq!(primero.artifact_size, 4);
    assert_eq!(primero.binary, "app");
    assert_eq!(release_id(&primero), release_id(&segundo));
    assert_eq!(release_id(&primero).len(), 12);
    assert!(release_id(&primero)
        .bytes()
        .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()));
    let otro = escribir_artefacto(dir.path(), "app", "mundo");
    let distinto = NativeDeploySpec::build(
        "blog",
        "blog.ejemplo.test",
        None,
        &otro,
        "/salud",
        &[
            "APP_ENV=produccion".to_string(),
            "DB_PASS=clave-db-1".to_string(),
        ],
        None,
    )
    .unwrap();
    assert_ne!(release_id(&primero), release_id(&distinto));
}

#[test]
fn spec_rechaza_port_y_artefacto_invalido() {
    let dir = tempfile::tempdir().unwrap();
    let ruta = escribir_artefacto(dir.path(), "app", "hola");
    let vacio = escribir_artefacto(dir.path(), "vacio", "");
    let con_port = NativeDeploySpec::build(
        "blog",
        "blog.ejemplo.test",
        None,
        &ruta,
        "/",
        &["PORT=3000".to_string()],
        None,
    );
    assert!(con_port.is_err());
    let sin_artefacto = NativeDeploySpec::build(
        "blog",
        "blog.ejemplo.test",
        None,
        &dir.path().join("no-existe"),
        "/",
        &[],
        None,
    );
    assert!(sin_artefacto.is_err());
    let artefacto_vacio = NativeDeploySpec::build(
        "blog",
        "blog.ejemplo.test",
        None,
        &vacio,
        "/",
        &[],
        None,
    );
    assert!(artefacto_vacio.is_err());
    let sitio_malo = NativeDeploySpec::build(
        "Blog",
        "blog.ejemplo.test",
        None,
        &ruta,
        "/",
        &[],
        None,
    );
    assert!(sitio_malo.is_err());
    let binario_explicito = NativeDeploySpec::build(
        "blog",
        "blog.ejemplo.test",
        Some("api-server"),
        &ruta,
        "/",
        &[],
        None,
    )
    .unwrap();
    assert_eq!(binario_explicito.binary, "api-server");
}

#[test]
fn unidad_systemd_endurecida() {
    let spec = spec();
    let unit = build_unit_template(&spec);
    for esperado in [
        "User=pier-blog",
        "Group=pier-blog",
        "WorkingDirectory=/srv/native/blog/releases/%i",
        "EnvironmentFile=/srv/native/blog/releases/%i/.env",
        "ExecStart=/srv/native/blog/releases/%i/app",
        "Restart=on-failure",
        "NoNewPrivileges=true",
        "PrivateTmp=true",
        "PrivateDevices=true",
        "ProtectSystem=strict",
        "ProtectHome=true",
        "ProtectKernelTunables=true",
        "ProtectKernelModules=true",
        "ProtectControlGroups=true",
        "RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX",
        "RestrictNamespaces=true",
        "LockPersonality=true",
        "CapabilityBoundingSet=\n",
        "AmbientCapabilities=\n",
        "SystemCallArchitectures=native",
        "UMask=0077",
        "ReadWritePaths=/srv/native/blog/data",
        "LimitNOFILE=65536",
        "WantedBy=multi-user.target",
    ] {
        assert!(unit.contains(esperado), "falta en la unidad: {esperado}");
    }
    assert!(!unit.contains("app-v1"));
}

#[test]
fn env_y_release_env_incluyen_puerto_marcado() {
    let spec = spec();
    let env = build_env_file(&spec);
    assert_eq!(
        env,
        "APP_ENV=produccion\nDB_PASS=clave-db-1\nPORT=__PIER_PORT__\n"
    );
    let release = build_release_env(&spec, "abc123def456");
    assert!(release.contains("PIER_RELEASE_ID=abc123def456"));
    assert!(release.contains("PIER_RELEASE_PORT=__PIER_PORT__"));
    assert!(release.contains("PIER_RELEASE_FQDN=blog.ejemplo.test"));
    assert!(release.contains("PIER_RELEASE_BINARY=app"));
    assert!(release.contains(&format!("PIER_RELEASE_SHA256={}", spec.artifact_sha256)));
    assert!(release.contains("PIER_RELEASE_HEALTH_PATH=/salud"));
}

#[test]
fn script_blue_green_y_rollback() {
    let spec = spec();
    let release = release_id(&spec);
    let script = build_deploy_script(&spec, &release);
    for esperado in [
        "set -euo pipefail",
        "root=\"${PIER_ROOT:-}\"",
        "health_retries=\"${PIER_HEALTH_RETRIES:-30}\"",
        "user=\"pier-$site\"",
        "instance=\"pier-${site}@${release_id}.service\"",
        "useradd --system --no-create-home",
        "chown \"$user:$user\" \"$data_dir\"",
        "chmod 755 \"$release_dir/$binary\"",
        "chmod 600 \"$release_dir/.env\"",
        "chmod 600 \"$release_dir/release.env\"",
        "systemctl daemon-reload",
        "systemctl start \"$instance\"",
        "systemctl stop \"$instance\"",
        "systemctl enable \"$instance\"",
        "systemctl disable \"$previous_instance\"",
        "systemctl stop \"$previous_instance\"",
        "caddy validate --config \"$caddy_config\"",
        "systemctl reload caddy",
        "ln -sfn \"$release_dir\" \"$current_link.tmp\"",
        "mv -Tf \"$current_link.tmp\" \"$current_link\"",
        "emitir DEPLOY_STATUS deployed",
        "emitir REASON healthcheck",
        "emitir REASON caddy_reload",
        "emitir ROLLED_BACK 1",
    ] {
        assert!(script.contains(esperado), "falta en el script: {esperado}");
    }
    assert!(script.contains(&format!("release_id='{release}'")));
    assert!(script.contains("base64 -d"));
    assert!(!script.contains("clave-db-1"));
}

#[test]
fn plan_tiene_cuatro_acciones_sin_filtrar_entorno() {
    let spec = spec();
    let plan = plan_deploy(&spec, "default").unwrap();
    assert_eq!(plan.actions.len(), 4);
    assert_eq!(plan.changes, 4);
    assert_eq!(plan.plan_hash.len(), 64);
    let kinds: Vec<&str> = plan.actions.iter().map(|a| a.kind.as_str()).collect();
    assert_eq!(
        kinds,
        vec!["native-deploy", "native-proxy", "native-release", "native-rollback"]
    );
    assert!(plan.actions.iter().all(|a| a.mutates));
    assert!(plan.actions.iter().all(|a| a.runtime.as_deref() == Some("native")));
    let json = plan.to_json_compact().unwrap();
    assert!(!json.contains("clave-db-1"));
    assert!(json.contains(&release_id(&spec)));
}

#[test]
fn tenant_usa_usuario_slice_y_arbol_del_tenant() {
    let base = spec();
    let con_tenant = base.clone().con_tenant(Some("acme")).unwrap();
    assert_ne!(release_id(&base), release_id(&con_tenant));
    let unit = build_unit_template(&con_tenant);
    for esperado in [
        "User=pier-t-acme",
        "Group=pier-t-acme",
        "Slice=pier-t-acme.slice",
        "WorkingDirectory=/srv/tenants/acme/sites/blog/releases/%i",
        "EnvironmentFile=/srv/tenants/acme/sites/blog/releases/%i/.env",
        "ExecStart=/srv/tenants/acme/sites/blog/releases/%i/app",
        "ReadWritePaths=/srv/tenants/acme/data/blog",
    ] {
        assert!(unit.contains(esperado), "falta en la unidad: {esperado}");
    }
    assert!(!unit.contains("User=pier-blog"));
    assert!(!build_unit_template(&base).contains("Slice="));
    let release = release_id(&con_tenant);
    let script = build_deploy_script(&con_tenant, &release);
    for esperado in [
        "tenant='acme'",
        "tenant_root=\"$root/srv/tenants/$tenant\"",
        "site_root=\"$tenant_root/sites/$site\"",
        "data_dir=\"$tenant_root/data/$site\"",
        "user=\"pier-t-$tenant\"",
        "user_home=\"$tenant_root\"",
        "useradd --system --no-create-home --home-dir \"$user_home\"",
        "s#/srv/#$root/srv/#g",
        "chown \"$user:$user\" \"$data_dir\"",
    ] {
        assert!(script.contains(esperado), "falta en el script: {esperado}");
    }
    let sin_tenant = build_deploy_script(&base, &release_id(&base));
    assert!(sin_tenant.contains("user=\"pier-$site\""));
    assert!(sin_tenant.contains("user_home=\"$site_root\""));
    assert!(!sin_tenant.contains("tenant_root="));
    assert!(base.clone().con_tenant(Some("acme-")).is_err());
    let plan = plan_deploy(&con_tenant, "default").unwrap();
    let json = plan.to_json_compact().unwrap();
    assert!(json.contains("pier-t-acme.slice"));
    assert!(!json.contains("clave-db-1"));
}
