/* Tests del importador `settings.json` -> `pier.toml` (PR-006). */

use super::*;
use crate::config::{
    BackupStorageConfig, CoolifyConfig, DeploymentTargetConfig, GloryConfig, SmtpGlobalConfig,
    VpsConfig, WordPressConfig,
};
use crate::domain::{BackupPolicy, HealthCheckConfig, SmtpConfig, StackTemplate};

fn settings_base() -> Settings {
    Settings {
        vps: VpsConfig {
            ip: "203.0.113.10".to_string(),
            user: "root".to_string(),
            ssh_key: Some("/home/usuario/.ssh/id_ed25519".to_string()),
            ssh_password: None,
        },
        coolify: CoolifyConfig {
            base_url: "http://203.0.113.10:8000/".to_string(),
            api_token: "tok-prueba-1".to_string(),
            server_uuid: "srv-1".to_string(),
            project_uuid: "proj-1".to_string(),
            environment_name: "production".to_string(),
        },
        wordpress: WordPressConfig {
            db_user: "manager".to_string(),
            db_password: "clave-db-1".to_string(),
            default_admin_email: "ops@ejemplo.test".to_string(),
        },
        glory: GloryConfig {
            template_repo: "https://github.com/ejemplo/plantilla.git".to_string(),
            library_repo: "https://github.com/ejemplo/libreria.git".to_string(),
            default_branch: "main".to_string(),
        },
        backup_storage: BackupStorageConfig::default(),
        dns_providers: Vec::new(),
        smtp: None,
        targets: Vec::new(),
        sitios: Vec::new(),
        build_host: None,
        build_transfer: Default::default(),
    }
}

fn sitio(nombre: &str, dominio: &str) -> SiteConfig {
    SiteConfig {
        nombre: nombre.to_string(),
        dominio: dominio.to_string(),
        extra_domains: Vec::new(),
        target: None,
        stack_uuid: None,
        glory_branch: "main".to_string(),
        library_branch: "main".to_string(),
        theme_name: "glory".to_string(),
        skip_react: false,
        template: StackTemplate::Wordpress,
        php_config: None,
        smtp_config: None,
        disable_wp_cron: false,
        repo_url: None,
        repo_local: None,
        app_bin: "glory-backend".to_string(),
        frontend_dir: "frontend".to_string(),
        image_ref: None,
        build_mode: Default::default(),
        backup_policy: BackupPolicy::default(),
        health_check: HealthCheckConfig::default(),
        dns_config: None,
    }
}

#[test]
fn importa_vps_base_sin_secretos_en_claro() {
    let manifest = from_settings(&settings_base());
    manifest.validate().unwrap();
    assert_eq!(manifest.servers.len(), 1);
    let server = &manifest.servers[0];
    assert_eq!(server.name, "principal");
    assert_eq!(server.host, "203.0.113.10");
    assert_eq!(
        server.ssh_key.as_ref().map(SecretRef::as_str),
        Some("env:PIER_SSH_KEY")
    );
    let coolify = server.coolify.as_ref().unwrap();
    assert_eq!(coolify.base_url, "http://203.0.113.10:8000");
    assert_eq!(coolify.api_token.as_str(), "env:COOLIFY_API_TOKEN");

    let texto = to_toml(&manifest).unwrap();
    assert!(!texto.contains("tok-prueba-1"));
    assert!(!texto.contains("clave-db-1"));
    assert!(!texto.contains("/home/usuario"));
    assert!(texto.contains("COOLIFY_API_TOKEN"));
    assert!(texto.contains("PIER_SSH_KEY"));
}

#[test]
fn importa_sitios_con_dominio_normalizado_y_coolify() {
    let mut settings = settings_base();
    let mut blog = sitio("Blog", "https://Blog.Ejemplo.test/");
    blog.extra_domains = vec!["http://www.ejemplo.test:8080/".to_string()];
    blog.stack_uuid = Some("stack-9".to_string());
    blog.health_check = HealthCheckConfig {
        http_path: "/api/health".to_string(),
        timeout_seconds: 12,
        fatal_patterns: vec!["Fatal error".to_string()],
    };
    blog.backup_policy = BackupPolicy {
        enabled: true,
        daily_keep: 3,
        weekly_keep: 1,
        source_paths: vec!["/app/uploads".to_string()],
    };
    settings.sitios.push(blog);

    let manifest = from_settings(&settings);
    manifest.validate().unwrap();
    let site = &manifest.sites[0];
    assert_eq!(site.name, "blog");
    assert_eq!(site.server, "principal");
    assert_eq!(site.runtime, Runtime::Coolify);
    assert_eq!(site.domain, "blog.ejemplo.test");
    assert_eq!(site.extra_domains, vec!["www.ejemplo.test".to_string()]);
    let coolify = site.coolify.as_ref().unwrap();
    assert_eq!(coolify.project_uuid, "proj-1");
    assert_eq!(coolify.server_uuid, "srv-1");
    assert_eq!(coolify.environment.as_deref(), Some("production"));
    assert_eq!(coolify.stack_uuid.as_deref(), Some("stack-9"));
    assert_eq!(site.healthcheck.as_ref().unwrap().path, "/api/health");
    assert_eq!(site.backup.as_ref().unwrap().daily_keep, 3);
    assert_eq!(
        site.backup.as_ref().unwrap().source_paths,
        vec!["/app/uploads".to_string()]
    );
}

#[test]
fn importa_targets_como_servidores_y_enlaza_sitios() {
    let mut settings = settings_base();
    settings.targets.push(DeploymentTargetConfig {
        name: "respaldo".to_string(),
        vps: VpsConfig {
            ip: "198.51.100.20".to_string(),
            user: "deploy".to_string(),
            ssh_key: None,
            ssh_password: Some("clave-ssh-1".to_string()),
        },
        coolify: CoolifyConfig {
            base_url: "https://coolify.ejemplo.test".to_string(),
            api_token: "tok-target-1".to_string(),
            server_uuid: "srv-2".to_string(),
            project_uuid: "proj-2".to_string(),
            environment_name: "staging".to_string(),
        },
        maintenance_policy: None,
        security_policy: None,
        host_profile: None,
    });
    let mut tienda = sitio("tienda", "tienda.ejemplo.test");
    tienda.target = Some("respaldo".to_string());
    settings.sitios.push(tienda);

    let manifest = from_settings(&settings);
    manifest.validate().unwrap();
    assert_eq!(manifest.servers.len(), 2);
    let respaldo = &manifest.servers[1];
    assert_eq!(respaldo.name, "respaldo");
    assert_eq!(respaldo.host, "198.51.100.20");
    assert_eq!(
        respaldo.ssh_password.as_ref().map(SecretRef::as_str),
        Some("env:PIER_SSH_PASSWORD_RESPALDO")
    );
    assert_eq!(
        respaldo.coolify.as_ref().map(|c| c.api_token.as_str()),
        Some("env:COOLIFY_API_TOKEN_RESPALDO")
    );
    let site = &manifest.sites[0];
    assert_eq!(site.server, "respaldo");
    assert_eq!(
        site.coolify.as_ref().unwrap().environment.as_deref(),
        Some("staging")
    );
    assert_eq!(
        manifest.required_env_vars(),
        vec![
            "COOLIFY_API_TOKEN".to_string(),
            "COOLIFY_API_TOKEN_RESPALDO".to_string(),
            "PIER_SSH_KEY".to_string(),
            "PIER_SSH_PASSWORD_RESPALDO".to_string(),
        ]
    );
}

#[test]
fn importa_smtp_como_referencia_env() {
    let mut settings = settings_base();
    settings.smtp = Some(SmtpGlobalConfig {
        host: "smtp.ejemplo.test".to_string(),
        port: 587,
        user: "correo@ejemplo.test".to_string(),
        password: "clave-smtp-1".to_string(),
        from_name: "Ejemplo".to_string(),
        secure: "tls".to_string(),
    });
    let mut blog = sitio("blog", "blog.ejemplo.test");
    blog.smtp_config = Some(SmtpConfig {
        host: "smtp.ejemplo.test".to_string(),
        port: 587,
        user: "correo@ejemplo.test".to_string(),
        password: "clave-smtp-blog".to_string(),
        from_email: "correo@ejemplo.test".to_string(),
        from_name: "Blog".to_string(),
        secure: "tls".to_string(),
    });
    settings.sitios.push(blog);
    settings.sitios.push(sitio("tienda", "tienda.ejemplo.test"));

    let manifest = from_settings(&settings);
    manifest.validate().unwrap();
    assert_eq!(
        manifest.sites[0]
            .secrets
            .get("SMTP_PASSWORD")
            .map(SecretRef::as_str),
        Some("env:SMTP_PASSWORD_BLOG")
    );
    assert_eq!(
        manifest.sites[1]
            .secrets
            .get("SMTP_PASSWORD")
            .map(SecretRef::as_str),
        Some("env:SMTP_PASSWORD")
    );
    let texto = to_toml(&manifest).unwrap();
    assert!(!texto.contains("clave-smtp"));
}

#[test]
fn nombres_duplicados_se_desambiguan() {
    let mut settings = settings_base();
    settings.targets.push(DeploymentTargetConfig {
        name: "principal".to_string(),
        vps: VpsConfig {
            ip: "198.51.100.30".to_string(),
            user: "root".to_string(),
            ssh_key: None,
            ssh_password: None,
        },
        coolify: CoolifyConfig {
            base_url: "http://198.51.100.30:8000".to_string(),
            api_token: "tok-otro-1".to_string(),
            server_uuid: "srv-3".to_string(),
            project_uuid: "proj-3".to_string(),
            environment_name: "production".to_string(),
        },
        maintenance_policy: None,
        security_policy: None,
        host_profile: None,
    });
    settings.sitios.push(sitio("blog", "blog.ejemplo.test"));
    settings.sitios.push(sitio("blog", "otro.ejemplo.test"));

    let manifest = from_settings(&settings);
    manifest.validate().unwrap();
    let nombres: Vec<&str> = manifest.servers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(nombres, vec!["principal", "principal-2"]);
    let sitios: Vec<&str> = manifest.sites.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(sitios, vec!["blog", "blog-2"]);
}

#[test]
fn sitio_con_target_inexistente_falla_validacion() {
    let mut settings = settings_base();
    let mut blog = sitio("blog", "blog.ejemplo.test");
    blog.target = Some("fantasma".to_string());
    settings.sitios.push(blog);
    let manifest = from_settings(&settings);
    let error = manifest.validate().unwrap_err();
    assert!(error
        .issues
        .iter()
        .any(|i| i.path == "sites[0].server" && i.message.contains("fantasma")));
}

#[test]
fn normaliza_dominios_y_slugs() {
    assert_eq!(
        normalizar_dominio(" HTTPS://Blog.Ejemplo.test:8443/ruta/ "),
        "blog.ejemplo.test"
    );
    assert_eq!(normalizar_dominio("blog.ejemplo.test."), "blog.ejemplo.test");
    assert_eq!(slugify("Mi Sitio Web", "sitio"), "mi-sitio-web");
    assert_eq!(slugify("  ", "sitio"), "sitio");
    assert_eq!(slugify("blog_2", "sitio"), "blog_2");
}
