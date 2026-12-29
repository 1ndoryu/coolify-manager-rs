/*
 * guardia — Guardrails de agentes (PR-008).
 *
 * Clasifica cada subcomando frente a la mutacion de estado remoto:
 *   - Lectura: corre directo, sin aprobacion.
 *   - Mutacion: exige `--yes` o `--plan-hash <hex>`; con `--dry-run` imprime
 *     el plan_hash en stderr y deja correr el plan en seco.
 *   - Destructivo: igual que mutacion y ademas el handler exige confirmacion
 *     tipada (`--confirm <objetivo>` exacto).
 * La huella del plan es el SHA-256 del argv normalizado (sin flags de
 * guardrail ni de UI), asi que el hash del dry-run sirve para aplicar.
 */

use crate::cli::Command;
use pier_core::contract::{exigir_aprobacion, huella_invocacion, Aprobacion};
use pier_core::error::CoolifyError;

/// Clase de un subcomando frente a la mutacion de estado remoto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    /// No muta estado remoto: no exige aprobacion.
    Lectura,
    /// Muta estado remoto: exige `--yes` o `--plan-hash`.
    Mutacion,
    /// Muta y puede destruir datos: exige aprobacion y `--confirm` tipado.
    Destructivo,
}

/// Clasifica el subcomando. `None` (modo MCP) no pasa por aqui.
pub fn clase(command: &Command) -> Clase {
    match command {
        Command::List(_)
        | Command::Export(_)
        | Command::Diagnose(_)
        | Command::Audit(_)
        | Command::AuditSecurity(_)
        | Command::AuditRedisLatency(_)
        | Command::InventoryLight(_)
        | Command::Espacio(_)
        | Command::Logs(_)
        | Command::GitStatus(_)
        | Command::DbCheck(_)
        | Command::DbCompare(_)
        | Command::DbStats(_)
        | Command::IncidentInvestigate(_)
        | Command::IncidentLogs(_)
        | Command::ContainerEvents(_)
        | Command::ContainerInspect(_)
        | Command::ContainerStats(_)
        | Command::Validate(_)
        | Command::Plan(_)
        | Command::GetConfigPath => Clase::Lectura,
        Command::Backup(crate::cli::BackupArgs { list, .. }) if *list => Clase::Lectura,
        Command::LightBackup(crate::cli::LightBackupArgs { list, .. }) if *list => Clase::Lectura,
        Command::Health(crate::cli::HealthArgs { repair, .. }) if !*repair => Clase::Lectura,
        Command::AuditControlPlane(crate::cli::AuditControlPlaneArgs { repair, .. })
            if !*repair =>
        {
            Clase::Lectura
        }
        Command::CoolifyControlPlane(crate::cli::CoolifyControlPlaneArgs { action, .. })
            if action == "status" =>
        {
            Clase::Lectura
        }
        Command::HardenSsh(crate::cli::HardenSshArgs { apply, .. }) if !*apply => Clase::Lectura,
        Command::EnforceHostSecurity(crate::cli::EnforceHostSecurityArgs { apply, .. })
            if !*apply =>
        {
            Clase::Lectura
        }
        Command::WpSecurity(crate::cli::WpSecurityArgs { audit, user, .. })
            if *audit || user.is_none() =>
        {
            Clase::Lectura
        }
        Command::Debug(crate::cli::DebugArgs {
            status,
            enable,
            disable,
            ..
        }) if *status && !*enable && !*disable => Clase::Lectura,
        Command::Cache(crate::cli::CacheArgs { action, .. }) if action == "status" => {
            Clase::Lectura
        }
        Command::Smtp(crate::cli::SmtpArgs { status, test, .. }) if *status && !*test => {
            Clase::Lectura
        }
        Command::MaintainHost(crate::cli::MaintainHostArgs { check, reboot, .. })
            if *check && !*reboot =>
        {
            Clase::Lectura
        }
        Command::CheckMaintenanceWindow(crate::cli::CheckMaintenanceWindowArgs { apply, .. })
            if !*apply =>
        {
            Clase::Lectura
        }
        Command::DeleteSite(_)
        | Command::DeleteDns(_)
        | Command::PurgeDockerHost(_)
        | Command::UninstallCoolify(_) => Clase::Destructivo,
        Command::LightSite(crate::cli::LightSiteArgs { action, .. }) if action == "delete" => {
            Clase::Destructivo
        }
        Command::Archivar(crate::cli::ArchivarArgs { borrar_origen, .. }) if *borrar_origen => {
            Clase::Destructivo
        }
        _ => Clase::Mutacion,
    }
}

/// True si la invocacion es un plan en seco que no muta estado remoto.
pub fn es_dry_run(command: &Command) -> bool {
    match command {
        Command::SetCompose(crate::cli::SetComposeArgs { dry_run, .. })
        | Command::OfficialDeploy(crate::cli::OfficialDeployArgs { dry_run, .. })
        | Command::DeleteSite(crate::cli::DeleteSiteArgs { dry_run, .. })
        | Command::Migrate(crate::cli::MigrateArgs { dry_run, .. })
        | Command::SwitchDns(crate::cli::SwitchDnsArgs { dry_run, .. })
        | Command::SetupSiteDns(crate::cli::SetupSiteDnsArgs { dry_run, .. })
        | Command::DeleteDns(crate::cli::DeleteDnsArgs { dry_run, .. })
        | Command::BootstrapTargetLight(crate::cli::BootstrapTargetLightArgs { dry_run, .. })
        | Command::UninstallCoolify(crate::cli::UninstallCoolifyArgs { dry_run, .. })
        | Command::PurgeDockerHost(crate::cli::PurgeDockerHostArgs { dry_run, .. })
        | Command::Archivar(crate::cli::ArchivarArgs { dry_run, .. })
        | Command::RegistryLogin(crate::cli::RegistryLoginArgs { dry_run, .. })
        | Command::FixDbAuth(crate::cli::FixDbAuthArgs { dry_run, .. })
        | Command::InstallBackups(crate::cli::InstallBackupsArgs { dry_run, .. })
        | Command::SyncEnv(crate::cli::SyncEnvArgs { dry_run, .. })
        | Command::OptimizeHost(crate::cli::OptimizeHostArgs { dry_run, .. })
        | Command::ScheduleMaintenance(crate::cli::ScheduleMaintenanceArgs { dry_run, .. })
        | Command::RunSql(crate::cli::RunSqlArgs { dry_run, .. })
        | Command::DbMigrate(crate::cli::DbMigrateArgs { dry_run, .. })
        | Command::EnvToggle(crate::cli::EnvToggleArgs { dry_run, .. })
        | Command::ImportSettings(crate::cli::ImportSettingsArgs { dry_run, .. })
        | Command::Plan(crate::cli::PlanArgs { dry_run, .. }) => *dry_run,
        Command::HardenSsh(crate::cli::HardenSshArgs { dry_run, apply, .. })
        | Command::EnforceHostSecurity(crate::cli::EnforceHostSecurityArgs {
            dry_run, apply, ..
        }) => *dry_run || !*apply,
        Command::MaintainHost(crate::cli::MaintainHostArgs { dry_run, check, .. }) => {
            *dry_run || *check
        }
        Command::CheckMaintenanceWindow(crate::cli::CheckMaintenanceWindowArgs {
            dry_run,
            apply,
            ..
        }) => *dry_run || !*apply,
        Command::ComposeDeploy(crate::cli::ComposeDeployArgs {
            dry_run,
            print_script,
            ..
        })
        | Command::NativeDeploy(crate::cli::NativeDeployArgs {
            dry_run,
            print_script,
            ..
        }) => *dry_run || *print_script,
        _ => false,
    }
}

/// Nombre del subcomando tal como lo invoca el operador (kebab-case de clap).
pub fn nombre(command: &Command) -> &'static str {
    match command {
        Command::New(_) => "new",
        Command::Deploy(_) => "deploy",
        Command::DeployService(_) => "deploy-service",
        Command::BuildLaptop(_) => "build-laptop",
        Command::SetCompose(_) => "set-compose",
        Command::OfficialDeploy(_) => "official-deploy",
        Command::DeleteSite(_) => "delete-site",
        Command::List(_) => "list",
        Command::Restart(_) => "restart",
        Command::Stop(_) => "stop",
        Command::SetBuildMode(_) => "set-build-mode",
        Command::Import(_) => "import",
        Command::Export(_) => "export",
        Command::Backup(_) => "backup",
        Command::Restore(_) => "restore",
        Command::RestorePgData(_) => "restore-pg-data",
        Command::Diagnose(_) => "diagnose",
        Command::Health(_) => "health",
        Command::Migrate(_) => "migrate",
        Command::SwitchDns(_) => "switch-dns",
        Command::SetupSiteDns(_) => "setup-site-dns",
        Command::DeleteDns(_) => "delete-dns",
        Command::Audit(_) => "audit",
        Command::AuditControlPlane(_) => "audit-control-plane",
        Command::AuditSecurity(_) => "audit-security",
        Command::AuditRedisLatency(_) => "audit-redis-latency",
        Command::HardenSsh(_) => "harden-ssh",
        Command::EnforceHostSecurity(_) => "enforce-host-security",
        Command::CoolifyControlPlane(_) => "coolify-control-plane",
        Command::InstallCoolify(_) => "install-coolify",
        Command::BootstrapTargetLight(_) => "bootstrap-target-light",
        Command::ProvisionStatic(_) => "provision-static",
        Command::InventoryLight(_) => "inventory-light",
        Command::LightBackup(_) => "light-backup",
        Command::LightRestore(_) => "light-restore",
        Command::LightSite(_) => "light-site",
        Command::ComposeDeploy(_) => "compose-deploy",
        Command::NativeDeploy(_) => "native-deploy",
        Command::UninstallCoolify(_) => "uninstall-coolify",
        Command::PurgeDockerHost(_) => "purge-docker-host",
        Command::WpSecurity(_) => "wp-security",
        Command::Exec(_) => "exec",
        Command::HostExec(_) => "host-exec",
        Command::Archivar(_) => "archivar",
        Command::Espacio(_) => "espacio",
        Command::RegistryLogin(_) => "registry-login",
        Command::Logs(_) => "logs",
        Command::Debug(_) => "debug",
        Command::Cache(_) => "cache",
        Command::GitStatus(_) => "git-status",
        Command::SetDomain(_) => "set-domain",
        Command::Redeploy(_) => "redeploy",
        Command::FixDbAuth(_) => "fix-db-auth",
        Command::DeployWebsocket(_) => "deploy-websocket",
        Command::RunScript(_) => "run-script",
        Command::Smtp(_) => "smtp",
        Command::AuthDrive => "auth-drive",
        Command::InstallBackups(_) => "install-backups",
        Command::Failover(_) => "failover",
        Command::SyncEnv(_) => "sync-env",
        Command::Tailscale(_) => "tailscale",
        Command::OptimizeHost(_) => "optimize-host",
        Command::MaintainHost(_) => "maintain-host",
        Command::CheckMaintenanceWindow(_) => "check-maintenance-window",
        Command::ScheduleMaintenance(_) => "schedule-maintenance",
        Command::RunSql(_) => "run-sql",
        Command::DbCheck(_) => "db-check",
        Command::DbMigrate(_) => "db-migrate",
        Command::IncidentInvestigate(_) => "incident-investigate",
        Command::IncidentLogs(_) => "incident-logs",
        Command::ContainerEvents(_) => "container-events",
        Command::ContainerInspect(_) => "container-inspect",
        Command::ContainerStats(_) => "container-stats",
        Command::DbStats(_) => "db-stats",
        Command::DbCompare(_) => "db-compare",
        Command::EnvToggle(_) => "env-toggle",
        Command::Validate(_) => "validate",
        Command::ImportSettings(_) => "import-settings",
        Command::Plan(_) => "plan",
        Command::GetConfigPath => "get-config-path",
    }
}

/// Aplica el guardrail antes de despachar: lectura pasa; mutacion/destructivo
/// exige aprobacion, o imprime el plan_hash si es un dry-run.
pub fn verificar(
    command: Option<&Command>,
    argv: &[String],
    aprobacion: &Aprobacion,
) -> Result<(), CoolifyError> {
    let Some(command) = command else {
        return Ok(());
    };
    if clase(command) == Clase::Lectura {
        return Ok(());
    }
    let huella = huella_invocacion(argv);
    if es_dry_run(command) {
        eprintln!("plan_hash: {huella}");
        return Ok(());
    }
    exigir_aprobacion(nombre(command), &huella, aprobacion)
}

#[cfg(test)]
mod tests {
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
}
