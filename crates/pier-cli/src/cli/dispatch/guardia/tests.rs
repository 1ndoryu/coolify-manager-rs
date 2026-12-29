/* Tests del guardrail: clasificacion, dry-run, aprobacion y huella de invocacion. */

use super::{clase, es_dry_run, nombre, verificar, Clase};
use crate::cli::{
    ArchivarArgs, Command, DeleteSiteArgs, HealthArgs, ImportSettingsArgs, LightSiteArgs,
    ListArgs, PlanArgs, PurgeDockerHostArgs, RestartArgs,
};
use pier_core::contract::{huella_invocacion, Aprobacion};
use std::path::PathBuf;

fn argv(partes: &[&str]) -> Vec<String> {
    partes.iter().map(|p| p.to_string()).collect()
}

fn restart() -> Command {
    Command::Restart(RestartArgs {
        name: Some("blog".into()),
        all: false,
        only_db: false,
        only_wordpress: false,
    })
}

fn delete_site(dry_run: bool) -> Command {
    Command::DeleteSite(DeleteSiteArgs {
        name: "blog".into(),
        confirm: None,
        dry_run,
    })
}

#[test]
fn clasifica_lectura_mutacion_y_destructivo() {
    assert_eq!(clase(&Command::List(ListArgs { detailed: false })), Clase::Lectura);
    assert_eq!(clase(&Command::GetConfigPath), Clase::Lectura);
    assert_eq!(
        clase(&Command::Health(HealthArgs {
            name: None,
            all: false,
            alert: false,
            repair: false,
        })),
        Clase::Lectura
    );
    assert_eq!(clase(&restart()), Clase::Mutacion);
    assert_eq!(clase(&delete_site(false)), Clase::Destructivo);
    assert_eq!(
        clase(&Command::PurgeDockerHost(PurgeDockerHostArgs {
            target: "default".into(),
            all_data: false,
            confirm: None,
            dry_run: false,
        })),
        Clase::Destructivo
    );
    assert_eq!(
        clase(&Command::LightSite(LightSiteArgs {
            target: "default".into(),
            site: "blog".into(),
            action: "delete".into(),
            fqdn: None,
            access_user: None,
            access_password: None,
            delete_volumes: false,
            confirm: None,
        })),
        Clase::Destructivo
    );
    assert_eq!(
        clase(&Command::Archivar(ArchivarArgs {
            origen: "/data/uploads/blog".into(),
            destino_host: "respaldo.ejemplo.test".into(),
            destino_usuario: "ubuntu".into(),
            destino_ruta: "/home/ubuntu/blog".into(),
            clave_ssh: "/root/.ssh/cm_archivar".into(),
            bwlimit: 51200,
            borrar_origen: true,
            dry_run: false,
            target: None,
            confirm: None,
        })),
        Clase::Destructivo
    );
}

#[test]
fn lectura_pasa_sin_aprobacion() {
    let args = argv(&["list", "--json"]);
    let aprobacion = Aprobacion::nueva(false, None);
    assert!(verificar(Some(&Command::List(ListArgs { detailed: false })), &args, &aprobacion).is_ok());
    assert!(verificar(None, &args, &aprobacion).is_ok());
}

#[test]
fn mutacion_exige_yes_o_plan_hash() {
    let args = argv(&["restart", "--name", "blog"]);
    let huella = huella_invocacion(&args);
    let comando = restart();
    assert!(verificar(Some(&comando), &args, &Aprobacion::nueva(false, None)).is_err());
    assert!(verificar(Some(&comando), &args, &Aprobacion::nueva(true, None)).is_ok());
    assert!(verificar(Some(&comando), &args, &Aprobacion::nueva(false, Some(huella.clone()))).is_ok());
    assert!(verificar(Some(&comando), &args, &Aprobacion::nueva(false, Some("00".repeat(32)))).is_err());
}

#[test]
fn dry_run_pasa_sin_aprobacion_y_el_hash_ignora_flags() {
    let plan = argv(&["delete-site", "--name", "blog", "--dry-run", "--json"]);
    let real = argv(&["delete-site", "--name", "blog", "--yes", "--confirm", "blog", "--json"]);
    assert_eq!(huella_invocacion(&plan), huella_invocacion(&real));
    let comando = delete_site(true);
    assert!(es_dry_run(&comando));
    assert!(verificar(Some(&comando), &plan, &Aprobacion::nueva(false, None)).is_ok());
    assert_eq!(nombre(&comando), "delete-site");
}

#[test]
fn import_settings_es_mutacion_salvo_dry_run() {
    let base = Command::ImportSettings(ImportSettingsArgs {
        output: PathBuf::from("pier.toml"),
        force: false,
        dry_run: false,
    });
    assert_eq!(clase(&base), Clase::Mutacion);
    assert!(!es_dry_run(&base));
    let plan = Command::ImportSettings(ImportSettingsArgs {
        output: PathBuf::from("pier.toml"),
        force: false,
        dry_run: true,
    });
    assert!(es_dry_run(&plan));
    let plan_cmd = Command::Plan(PlanArgs {
        manifest: PathBuf::from("pier.toml"),
        dry_run: false,
    });
    assert_eq!(nombre(&plan_cmd), "plan");
    assert_eq!(clase(&plan_cmd), Clase::Lectura);
}

fn compose_deploy(dry_run: bool, print_script: bool) -> Command {
    Command::ComposeDeploy(crate::cli::ComposeDeployArgs {
        target: "default".into(),
        site: "blog".into(),
        domain: "blog.ejemplo.test".into(),
        image: "app:1.0.0".into(),
        container_port: 8080,
        health_path: "/salud".into(),
        env: vec!["APP_ENV=produccion".into()],
        env_file: None,
        tenant: None,
        dry_run,
        print_script,
    })
}

#[test]
fn compose_deploy_es_mutacion_salvo_dry_run_o_print_script() {
    let real = compose_deploy(false, false);
    assert_eq!(clase(&real), Clase::Mutacion);
    assert_eq!(nombre(&real), "compose-deploy");
    assert!(!es_dry_run(&real));
    assert!(es_dry_run(&compose_deploy(true, false)));
    assert!(es_dry_run(&compose_deploy(false, true)));
    let args = argv(&[
        "compose-deploy",
        "--target",
        "default",
        "--site",
        "blog",
        "--domain",
        "blog.ejemplo.test",
        "--image",
        "app:1.0.0",
        "--dry-run",
    ]);
    assert!(verificar(Some(&compose_deploy(true, false)), &args, &Aprobacion::nueva(false, None)).is_ok());
    assert!(verificar(Some(&real), &args, &Aprobacion::nueva(false, None)).is_err());
}

fn native_deploy(dry_run: bool, print_script: bool) -> Command {
    Command::NativeDeploy(crate::cli::NativeDeployArgs {
        target: "default".into(),
        site: "blog".into(),
        domain: "blog.ejemplo.test".into(),
        artifact: PathBuf::from("app"),
        binary: None,
        health_path: "/salud".into(),
        env: vec!["APP_ENV=produccion".into()],
        env_file: None,
        tenant: None,
        dry_run,
        print_script,
    })
}

#[test]
fn native_deploy_es_mutacion_salvo_dry_run_o_print_script() {
    let real = native_deploy(false, false);
    assert_eq!(clase(&real), Clase::Mutacion);
    assert_eq!(nombre(&real), "native-deploy");
    assert!(!es_dry_run(&real));
    assert!(es_dry_run(&native_deploy(true, false)));
    assert!(es_dry_run(&native_deploy(false, true)));
    let args = argv(&[
        "native-deploy",
        "--target",
        "default",
        "--site",
        "blog",
        "--domain",
        "blog.ejemplo.test",
        "--artifact",
        "app",
        "--dry-run",
    ]);
    assert!(verificar(Some(&native_deploy(true, false)), &args, &Aprobacion::nueva(false, None)).is_ok());
    assert!(verificar(Some(&real), &args, &Aprobacion::nueva(false, None)).is_err());
}

fn migrate_stack(dry_run: bool, print_script: bool, print_manifest: bool) -> Command {
    Command::MigrateStack(crate::cli::MigrateStackArgs {
        target: "default".into(),
        site: "blog".into(),
        domain: "blog.ejemplo.test".into(),
        from: "contenedor".into(),
        to: "nativo".into(),
        source: Some("blog".into()),
        image: None,
        artifact: Some(PathBuf::from("app")),
        binary: None,
        container_port: 80,
        health_path: "/salud".into(),
        env: vec!["APP_ENV=produccion".into()],
        env_file: None,
        dns_ip: None,
        print_manifest,
        dry_run,
        print_script,
    })
}

#[test]
fn migrate_stack_es_mutacion_salvo_dry_run_o_print() {
    let real = migrate_stack(false, false, false);
    assert_eq!(clase(&real), Clase::Mutacion);
    assert_eq!(nombre(&real), "migrate-stack");
    assert!(!es_dry_run(&real));
    assert!(es_dry_run(&migrate_stack(true, false, false)));
    assert!(es_dry_run(&migrate_stack(false, true, false)));
    assert!(es_dry_run(&migrate_stack(false, false, true)));
    let args = argv(&[
        "migrate-stack",
        "--target",
        "default",
        "--site",
        "blog",
        "--domain",
        "blog.ejemplo.test",
        "--from",
        "contenedor",
        "--to",
        "nativo",
        "--artifact",
        "app",
        "--dry-run",
    ]);
    assert!(verificar(Some(&migrate_stack(true, false, false)), &args, &Aprobacion::nueva(false, None)).is_ok());
    assert!(verificar(Some(&real), &args, &Aprobacion::nueva(false, None)).is_err());
}

fn tenant_provision(dry_run: bool, print_script: bool) -> Command {
    Command::TenantProvision(crate::cli::TenantProvisionArgs {
        target: "default".into(),
        manifest: PathBuf::from("pier.toml"),
        tenant: Some("acme".into()),
        dry_run,
        print_script,
    })
}

#[test]
fn tenant_provision_es_mutacion_salvo_dry_run_o_print_script() {
    let real = tenant_provision(false, false);
    assert_eq!(clase(&real), Clase::Mutacion);
    assert_eq!(nombre(&real), "tenant-provision");
    assert!(!es_dry_run(&real));
    assert!(es_dry_run(&tenant_provision(true, false)));
    assert!(es_dry_run(&tenant_provision(false, true)));
    let args = argv(&[
        "tenant-provision",
        "--target",
        "default",
        "--manifest",
        "pier.toml",
        "--tenant",
        "acme",
    ]);
    assert!(verificar(Some(&real), &args, &Aprobacion::nueva(false, None)).is_err());
    assert!(verificar(Some(&tenant_provision(true, false)), &args, &Aprobacion::nueva(false, None)).is_ok());
}

#[test]
fn tenant_audit_es_lectura_y_no_exige_aprobacion() {
    let audit = Command::TenantAudit(crate::cli::TenantAuditArgs {
        target: "default".into(),
        manifest: PathBuf::from("pier.toml"),
        tenant: None,
        print_script: false,
    });
    assert_eq!(clase(&audit), Clase::Lectura);
    assert_eq!(nombre(&audit), "tenant-audit");
    let args = argv(&["tenant-audit", "--target", "default", "--manifest", "pier.toml"]);
    assert!(verificar(Some(&audit), &args, &Aprobacion::nueva(false, None)).is_ok());
}
