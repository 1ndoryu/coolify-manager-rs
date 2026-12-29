/* Tests del manifiesto `pier.toml`: esquema, validacion estricta y cero-config. */

use std::collections::BTreeMap;

use super::*;

const MINIMO: &str = "version = 1\n";

fn manifiesto_valido() -> Manifest {
    Manifest {
        version: SCHEMA_VERSION,
        servers: vec![Server {
            name: "principal".to_string(),
            host: "203.0.113.10".to_string(),
            user: "deploy".to_string(),
            port: 22,
            ssh_key: Some(SecretRef::env("PIER_SSH_KEY").unwrap()),
            ssh_password: None,
            coolify: Some(ServerCoolify {
                base_url: "http://203.0.113.10:8000".to_string(),
                api_token: SecretRef::env("COOLIFY_API_TOKEN").unwrap(),
            }),
        }],
        sites: vec![Site {
            name: "blog".to_string(),
            server: "principal".to_string(),
            runtime: Runtime::Coolify,
            domain: "blog.ejemplo.test".to_string(),
            extra_domains: vec!["www.blog.ejemplo.test".to_string()],
            healthcheck: Some(Healthcheck {
                path: "/api/health".to_string(),
                timeout_seconds: 15,
                fatal_patterns: vec!["Fatal error".to_string()],
            }),
            secrets: BTreeMap::from([(
                "DB_PASSWORD".to_string(),
                SecretRef::env("BLOG_DB_PASSWORD").unwrap(),
            )]),
            volumes: vec![Volume {
                source: "uploads".to_string(),
                target: "/var/www/html/wp-content/uploads".to_string(),
                read_only: false,
            }],
            tls: Some(Tls {
                enabled: true,
                provider: Some(TlsProvider::LetsEncrypt),
                email: Some("ops@ejemplo.test".to_string()),
                cert_path: None,
                key_path: None,
            }),
            rollback: Some(Rollback::default()),
            backup: Some(Backup {
                enabled: true,
                daily_keep: 2,
                weekly_keep: 2,
                source_paths: vec!["/var/www/html/wp-content/uploads".to_string()],
            }),
            coolify: Some(SiteCoolify {
                project_uuid: "proj-1".to_string(),
                server_uuid: "srv-1".to_string(),
                environment: Some("production".to_string()),
                stack_uuid: None,
            }),
            compose: None,
            native: None,
        }],
        tenants: Vec::new(),
    }
}

#[test]
fn cero_config_version_uno_es_valido() {
    let manifest = Manifest::parse(MINIMO).unwrap();
    assert_eq!(manifest.version, 1);
    assert!(manifest.servers.is_empty());
    assert!(manifest.sites.is_empty());
    assert!(manifest.required_env_vars().is_empty());
}

#[test]
fn manifiesto_completo_valida_y_sobrevive_ida_y_vuelta() {
    let manifest = manifiesto_valido();
    manifest.validate().unwrap();
    let texto = toml::to_string_pretty(&manifest).unwrap();
    let releido = Manifest::parse(&texto).unwrap();
    assert_eq!(releido, manifest);
}

#[test]
fn version_ausente_o_desconocida_se_rechaza() {
    let error = Manifest::parse("servers = []\n").unwrap_err();
    assert!(error.to_string().contains("version"), "{error}");

    let error = Manifest::parse("version = 2\n").unwrap_err();
    assert!(
        error.to_string().contains("version 2 no soportada"),
        "{error}"
    );
}

#[test]
fn campo_desconocido_se_rechaza() {
    let error = Manifest::parse("version = 1\nruntimes = []\n").unwrap_err();
    assert!(error.to_string().contains("unknown field"), "{error}");
}

#[test]
fn secreto_en_claro_se_rechaza_sin_ecoado() {
    let raw = r#"
version = 1

[[servers]]
name = "principal"
host = "203.0.113.10"
user = "deploy"
ssh_password = "claro-123"
"#;
    let error = Manifest::parse(raw).unwrap_err();
    let texto = error.to_string();
    assert!(texto.contains("env:VAR o file:RUTA"), "{texto}");
    assert!(!texto.contains("claro-123"), "{texto}");
}

#[test]
fn error_de_sintaxis_no_copia_la_linea() {
    let raw = "version = 1\napi_token = \"secreto-que-no-debe-salir\n";
    let error = Manifest::parse(raw).unwrap_err();
    let texto = error.to_string();
    assert!(texto.contains("error de sintaxis TOML"), "{texto}");
    assert!(!texto.contains("secreto-que-no-debe-salir"), "{texto}");
}

#[test]
fn runtime_coolify_exige_bloque_y_servidor_coolify() {
    let mut manifest = manifiesto_valido();
    manifest.sites[0].coolify = None;
    let error = manifest.validate().unwrap_err();
    assert!(error
        .issues
        .iter()
        .any(|i| i.path == "sites[0].coolify" && i.message.contains("requiere")));

    let mut manifest = manifiesto_valido();
    manifest.servers[0].coolify = None;
    let error = manifest.validate().unwrap_err();
    assert!(error
        .issues
        .iter()
        .any(|i| i.path == "sites[0].server" && i.message.contains("[servers.coolify]")));
}

#[test]
fn runtime_compose_exige_compose_y_rechaza_bloques_ajenos() {
    let mut manifest = manifiesto_valido();
    manifest.sites[0].runtime = Runtime::Compose;
    let error = manifest.validate().unwrap_err();
    assert!(error.issues.iter().any(|i| i.path == "sites[0].compose"));
    assert!(error.issues.iter().any(|i| i.path == "sites[0].coolify"));

    let mut manifest = manifiesto_valido();
    manifest.sites[0].runtime = Runtime::Compose;
    manifest.sites[0].coolify = None;
    manifest.sites[0].compose = Some(SiteCompose {
        compose_file: Some("deploy/compose.yml".to_string()),
        image: None,
        service: Some("web".to_string()),
    });
    manifest.validate().unwrap();

    manifest.sites[0].compose = Some(SiteCompose {
        compose_file: Some("/etc/pier/compose.yml".to_string()),
        image: None,
        service: None,
    });
    let error = manifest.validate().unwrap_err();
    assert!(error
        .issues
        .iter()
        .any(|i| i.path == "sites[0].compose.compose_file"));
}

#[test]
fn runtime_native_exige_bloque_y_valida_rutas() {
    let mut manifest = manifiesto_valido();
    manifest.sites[0].runtime = Runtime::Native;
    manifest.sites[0].coolify = None;
    manifest.sites[0].native = Some(SiteNative {
        service_name: "blog.service".to_string(),
        release_dir: "/srv/blog/releases".to_string(),
        binary: "blog".to_string(),
        user: Some("blog".to_string()),
    });
    manifest.validate().unwrap();

    manifest.sites[0].native = Some(SiteNative {
        service_name: "blog.service".to_string(),
        release_dir: "srv/blog".to_string(),
        binary: "bin/blog".to_string(),
        user: None,
    });
    let error = manifest.validate().unwrap_err();
    assert!(error
        .issues
        .iter()
        .any(|i| i.path == "sites[0].native.release_dir"));
    assert!(error
        .issues
        .iter()
        .any(|i| i.path == "sites[0].native.binary"));
}

#[test]
fn servidor_y_sitio_deben_ser_unicos_y_referenciados() {
    let mut manifest = manifiesto_valido();
    manifest.servers.push(manifest.servers[0].clone());
    manifest.sites[0].server = "fantasma".to_string();
    manifest.sites.push(manifest.sites[0].clone());
    let error = manifest.validate().unwrap_err();
    let rutas: Vec<&str> = error.issues.iter().map(|i| i.path.as_str()).collect();
    assert!(rutas.contains(&"servers[1].name"));
    assert!(rutas.contains(&"sites[0].server"));
    assert!(rutas.contains(&"sites[1].name"));
}

#[test]
fn dominios_invalidos_y_duplicados_se_rechazan() {
    let mut manifest = manifiesto_valido();
    manifest.sites[0].domain = "https://Blog.Ejemplo.test/".to_string();
    manifest.sites[0].extra_domains = vec![
        "www.blog.ejemplo.test".to_string(),
        "www.blog.ejemplo.test".to_string(),
    ];
    let error = manifest.validate().unwrap_err();
    let rutas: Vec<&str> = error.issues.iter().map(|i| i.path.as_str()).collect();
    assert!(rutas.contains(&"sites[0].domain"));
    assert!(rutas.contains(&"sites[0].extra_domains[1]"));

    let mut manifest = manifiesto_valido();
    let mut otro = manifest.sites[0].clone();
    otro.name = "tienda".to_string();
    otro.domain = "www.blog.ejemplo.test".to_string();
    otro.extra_domains = Vec::new();
    manifest.sites.push(otro);
    let error = manifest.validate().unwrap_err();
    assert!(error
        .issues
        .iter()
        .any(|i| i.path == "sites[1].domain" && i.message.contains("ya usado")));
}

#[test]
fn volumenes_tls_rollback_y_backup_se_validan() {
    let mut manifest = manifiesto_valido();
    manifest.sites[0].volumes = vec![
        Volume {
            source: "/ruta/absoluta".to_string(),
            target: "relativo".to_string(),
            read_only: false,
        },
        Volume {
            source: "datos".to_string(),
            target: "/var/www/html/uploads".to_string(),
            read_only: true,
        },
        Volume {
            source: "datos-2".to_string(),
            target: "/var/www/html/uploads".to_string(),
            read_only: false,
        },
    ];
    manifest.sites[0].tls = Some(Tls {
        enabled: true,
        provider: Some(TlsProvider::Custom),
        email: None,
        cert_path: None,
        key_path: Some("relativa.pem".to_string()),
    });
    manifest.sites[0].rollback = Some(Rollback {
        enabled: true,
        keep_releases: 0,
        auto_rollback_on_failure: true,
    });
    manifest.sites[0].backup = Some(Backup {
        enabled: true,
        daily_keep: 2,
        weekly_keep: 2,
        source_paths: vec!["relativa".to_string()],
    });
    let error = manifest.validate().unwrap_err();
    let rutas: Vec<&str> = error.issues.iter().map(|i| i.path.as_str()).collect();
    assert!(rutas.contains(&"sites[0].volumes[0].source"));
    assert!(rutas.contains(&"sites[0].volumes[0].target"));
    assert!(rutas.contains(&"sites[0].volumes[2].target"));
    assert!(rutas.contains(&"sites[0].tls.cert_path"));
    assert!(rutas.contains(&"sites[0].tls.key_path"));
    assert!(rutas.contains(&"sites[0].rollback.keep_releases"));
    assert!(rutas.contains(&"sites[0].backup.source_paths[0]"));
}

#[test]
fn tls_deshabilitado_no_admite_proveedor_activo() {
    let mut manifest = manifiesto_valido();
    manifest.sites[0].tls = Some(Tls {
        enabled: false,
        provider: Some(TlsProvider::LetsEncrypt),
        email: None,
        cert_path: None,
        key_path: None,
    });
    let error = manifest.validate().unwrap_err();
    assert!(error.issues.iter().any(|i| i.path == "sites[0].tls.provider"));

    manifest.sites[0].tls = Some(Tls {
        enabled: false,
        provider: Some(TlsProvider::None),
        email: None,
        cert_path: None,
        key_path: None,
    });
    manifest.validate().unwrap();
}

#[test]
fn healthcheck_y_secretos_se_validan() {
    let mut manifest = manifiesto_valido();
    manifest.sites[0].healthcheck = Some(Healthcheck {
        path: "sin-barra".to_string(),
        timeout_seconds: 0,
        fatal_patterns: vec![" ".to_string()],
    });
    manifest.sites[0]
        .secrets
        .insert("clave-mala".to_string(), SecretRef::env("OK").unwrap());
    let error = manifest.validate().unwrap_err();
    let rutas: Vec<&str> = error.issues.iter().map(|i| i.path.as_str()).collect();
    assert!(rutas.contains(&"sites[0].healthcheck.path"));
    assert!(rutas.contains(&"sites[0].healthcheck.timeout_seconds"));
    assert!(rutas.contains(&"sites[0].healthcheck.fatal_patterns[0]"));
    assert!(rutas.contains(&"sites[0].secrets.clave-mala"));
}

#[test]
fn required_env_vars_ordena_y_deduplica() {
    let manifest = manifiesto_valido();
    assert_eq!(
        manifest.required_env_vars(),
        vec![
            "BLOG_DB_PASSWORD".to_string(),
            "COOLIFY_API_TOKEN".to_string(),
            "PIER_SSH_KEY".to_string(),
        ]
    );
}

#[test]
fn load_lee_archivo_y_reporta_inexistente() {
    let dir = tempfile::tempdir().unwrap();
    let ruta = dir.path().join("pier.toml");
    std::fs::write(&ruta, MINIMO).unwrap();
    let manifest = Manifest::load(&ruta).unwrap();
    assert_eq!(manifest.version, 1);

    let error = Manifest::load(&dir.path().join("no-existe.toml")).unwrap_err();
    assert!(error.to_string().contains("no se pudo leer"));
}

#[test]
fn rutas_portables_rechazan_unidad_windows_y_punto_doble() {
    use super::reglas::{es_ruta_absoluta, es_ruta_relativa};
    assert!(es_ruta_relativa("deploy/compose.yml"));
    assert!(!es_ruta_relativa("C:\\deploy\\compose.yml"));
    assert!(!es_ruta_relativa("C:/deploy/compose.yml"));
    assert!(!es_ruta_relativa("../fuera/compose.yml"));
    assert!(!es_ruta_relativa("/etc/compose.yml"));
    assert!(es_ruta_absoluta("/srv/blog/releases"));
    assert!(!es_ruta_absoluta("/srv/../etc"));
    assert!(!es_ruta_absoluta("srv/blog"));
}

const BASE_TENANTS: &str = r#"
version = 1

[[servers]]
name = "principal"
host = "203.0.113.10"
user = "deploy"

[[sites]]
name = "blog"
server = "principal"
runtime = "native"
domain = "blog.ejemplo.test"

[sites.native]
service_name = "pier-blog@.service"
release_dir = "/srv/native/blog"
binary = "app"

[[sites]]
name = "tienda"
server = "principal"
runtime = "compose"
domain = "tienda.ejemplo.test"

[sites.compose]
image = "ghcr.io/acme/tienda:1.0.0"
service = "app"
"#;

#[test]
fn tenants_validos_se_parsean_y_sobreviven_ida_y_vuelta() {
    let raw = format!(
        "{BASE_TENANTS}\n[[tenants]]\nid = \"acme\"\nname = \"Acme\"\ncpu_pct = 150\nmemory_mb = 512\ntasks_max = 128\ndisk_mb = 2048\nsites = [\"blog\"]\n\n[[tenants]]\nid = \"globex-2\"\nsites = [\"tienda\"]\n"
    );
    let manifest = Manifest::parse(&raw).unwrap();
    assert_eq!(manifest.tenants.len(), 2);
    let acme = &manifest.tenants[0];
    assert_eq!(acme.id, "acme");
    assert_eq!(acme.name.as_deref(), Some("Acme"));
    assert_eq!(acme.cpu_pct, 150);
    assert_eq!(acme.memory_mb, 512);
    assert_eq!(acme.tasks_max, 128);
    assert_eq!(acme.disk_mb, 2048);
    assert_eq!(acme.sites, vec!["blog".to_string()]);
    let globex = &manifest.tenants[1];
    assert_eq!(globex.name, None);
    assert_eq!(globex.cpu_pct, 100);
    assert_eq!(globex.memory_mb, 512);
    assert_eq!(globex.tasks_max, 128);
    assert_eq!(globex.disk_mb, 1024);
    let toml = to_toml(&manifest).unwrap();
    let vuelta = Manifest::parse(&toml).unwrap();
    assert_eq!(vuelta.tenants, manifest.tenants);
}

#[test]
fn tenants_invalidos_se_rechazan_sin_eco() {
    let casos = [
        ("id = \"Acme\"\nsites = [\"blog\"]", "id invalido"),
        ("id = \"acme-\"\nsites = [\"blog\"]", "id invalido"),
        ("id = \"acme\"\nsites = []", "al menos un sitio"),
        ("id = \"acme\"\nsites = [\"blog\", \"blog\"]", "repetido"),
        ("id = \"acme\"\nsites = [\"fantasma\"]", "no existe"),
        ("id = \"acme\"\ncpu_pct = 900\nsites = [\"blog\"]", "cpu_pct"),
        ("id = \"acme\"\nmemory_mb = 8\nsites = [\"blog\"]", "memory_mb"),
        ("id = \"acme\"\ntasks_max = 1\nsites = [\"blog\"]", "tasks_max"),
        ("id = \"acme\"\ndisk_mb = 0\nsites = [\"blog\"]", "disk_mb"),
        ("id = \"acme\"\nname = \" \"\nsites = [\"blog\"]", "name"),
    ];
    for (bloque, esperado) in casos {
        let raw = format!("{BASE_TENANTS}\n[[tenants]]\n{bloque}\n");
        let error = Manifest::parse(&raw).unwrap_err();
        let texto = error.to_string();
        assert!(texto.contains(esperado), "esperaba '{esperado}' en: {texto}");
    }
}

#[test]
fn tenants_rechazan_duplicados_cruces_y_coolify() {
    let raw = format!(
        "{BASE_TENANTS}\n[[tenants]]\nid = \"acme\"\nsites = [\"blog\"]\n\n[[tenants]]\nid = \"acme\"\nsites = [\"tienda\"]\n"
    );
    let error = Manifest::parse(&raw).unwrap_err();
    assert!(error.to_string().contains("duplicado"));

    let raw = format!(
        "{BASE_TENANTS}\n[[tenants]]\nid = \"acme\"\nsites = [\"blog\"]\n\n[[tenants]]\nid = \"globex\"\nsites = [\"blog\"]\n"
    );
    let error = Manifest::parse(&raw).unwrap_err();
    assert!(error.to_string().contains("asignado a los tenants"));

    let coolify = r#"
version = 1

[[servers]]
name = "principal"
host = "203.0.113.10"
user = "deploy"

[servers.coolify]
base_url = "http://203.0.113.10:8000"
api_token = "env:TOK"

[[sites]]
name = "blog"
server = "principal"
runtime = "coolify"
domain = "blog.ejemplo.test"

[sites.coolify]
project_uuid = "proj-1"
server_uuid = "srv-1"

[[tenants]]
id = "acme"
sites = ["blog"]
"#;
    let error = Manifest::parse(coolify).unwrap_err();
    assert!(error.to_string().contains("runtime = \"coolify\""));
}
