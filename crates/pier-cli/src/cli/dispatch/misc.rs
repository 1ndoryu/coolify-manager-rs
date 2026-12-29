use crate::cli::Command;

use pier_core::contract::{error_json, ok_json, to_json_compact, ErrorBody, ExitCode, Plan};
use pier_core::error::CoolifyError;
use pier_core::manifest::{Manifest, ManifestError, ManifestIssue};

use serde::Serialize;
use std::path::Path;

pub(super) async fn dispatch_misc_commands(
    command: Command,
    config_path: &Path,
    json: bool,
) -> std::result::Result<ExitCode, CoolifyError> {
    match command {
        Command::List(crate::cli::ListArgs { detailed }) => {
            let resultado =
                pier_coolify::commands::list_sites::execute(config_path, detailed, json).await;
            Ok(resultado.map_or_else(|error| reportar("list", &error, json), |()| ExitCode::Ok))
        }
        Command::AuthDrive => {
            pier_coolify::commands::auth_drive::execute(config_path).await?;
            Ok(ExitCode::Ok)
        }
        Command::Failover(crate::cli::FailoverArgs {
            name,
            target,
            backup_id,
            switch_dns,
            skip_provision,
        }) => {
            pier_coolify::commands::failover::execute(
                config_path,
                &name,
                &target,
                backup_id.as_deref(),
                switch_dns,
                skip_provision,
            )
            .await?;
            Ok(ExitCode::Ok)
        }
        Command::SyncEnv(crate::cli::SyncEnvArgs {
            name,
            direction,
            dry_run,
            env_file,
            only,
        }) => {
            pier_coolify::commands::sync_env::execute(
                config_path,
                &name,
                &direction,
                dry_run,
                env_file.as_deref(),
                &only,
            )
            .await?;
            Ok(ExitCode::Ok)
        }
        Command::Validate(crate::cli::ValidateArgs { ruta }) => validar_manifiesto(&ruta, json),
        Command::ImportSettings(crate::cli::ImportSettingsArgs {
            output,
            force,
            dry_run,
        }) => {
            let resultado = importar_settings(config_path, &output, force, dry_run, json);
            Ok(resultado.unwrap_or_else(|error| reportar("import-settings", &error, json)))
        }
        Command::Plan(crate::cli::PlanArgs {
            manifest,
            dry_run: _,
        }) => planificar(&manifest, json),
        Command::GetConfigPath => mostrar_config_path(config_path, json),
        _ => Err(CoolifyError::Validation(
            "subcomando fuera del grupo misc".to_string(),
        )),
    }
}

/// Reporta un error de dominio con el nombre del subcomando y su codigo semantico.
fn reportar(command: &'static str, error: &CoolifyError, json: bool) -> ExitCode {
    if json {
        println!("{}", error_json(command, error));
    } else {
        tracing::error!("{error:#}");
        eprintln!("Error: {error:#}");
    }
    ExitCode::from_error(error)
}

#[derive(Serialize)]
struct ValidateOk {
    version: u32,
    servers: usize,
    sites: usize,
}

#[derive(Serialize)]
struct ValidateError<'a> {
    ok: bool,
    command: &'static str,
    error: ErrorBody,
    issues: &'a [ManifestIssue],
}

#[derive(Serialize)]
struct ImportOk {
    written: bool,
    version: u32,
    servers: usize,
    sites: usize,
    env_vars: usize,
}

#[derive(Serialize)]
struct ConfigPathOk {
    path: String,
}

/// Valida un manifiesto `pier.toml`; invalido devuelve codigo `Usage` (2).
fn validar_manifiesto(ruta: &Path, json: bool) -> std::result::Result<ExitCode, CoolifyError> {
    let manifest = match Manifest::load(ruta) {
        Ok(manifest) => manifest,
        Err(error) => return validacion_fallida(&error, json),
    };
    if json {
        let datos = ValidateOk {
            version: manifest.version,
            servers: manifest.servers.len(),
            sites: manifest.sites.len(),
        };
        println!("{}", ok_json("validate", datos)?);
    } else {
        println!(
            "OK: {} valido (version {}, {} servidores, {} sitios)",
            ruta.display(),
            manifest.version,
            manifest.servers.len(),
            manifest.sites.len()
        );
    }
    Ok(ExitCode::Ok)
}

/// Reporta un manifiesto invalido con sobre JSON (incluye `issues`) o texto.
fn validacion_fallida(
    error: &ManifestError,
    json: bool,
) -> std::result::Result<ExitCode, CoolifyError> {
    if json {
        let cuerpo = ValidateError {
            ok: false,
            command: "validate",
            error: ErrorBody::new("validation", ExitCode::Usage, error.to_string()),
            issues: &error.issues,
        };
        println!("{}", to_json_compact(&cuerpo)?);
    } else {
        eprintln!("Error: {error}");
    }
    Ok(ExitCode::Usage)
}

/// Importa `settings.json` a un manifiesto portable sin secretos en claro.
fn importar_settings(
    config_path: &Path,
    output: &Path,
    force: bool,
    dry_run: bool,
    json: bool,
) -> std::result::Result<ExitCode, CoolifyError> {
    if !dry_run && output.exists() && !force {
        return Err(CoolifyError::Validation(format!(
            "{} ya existe; usa --force para sobrescribirlo",
            output.display()
        )));
    }
    let settings = pier_core::config::Settings::load(config_path)?;
    let manifest = pier_core::manifest::from_settings(&settings);
    manifest
        .validate()
        .map_err(|error| CoolifyError::Validation(error.to_string()))?;
    let texto = pier_core::manifest::to_toml(&manifest)
        .map_err(|error| CoolifyError::Validation(error.to_string()))?;
    let escrito = if dry_run {
        false
    } else {
        std::fs::write(output, texto)?;
        true
    };
    if json {
        let datos = ImportOk {
            written: escrito,
            version: manifest.version,
            servers: manifest.servers.len(),
            sites: manifest.sites.len(),
            env_vars: manifest.required_env_vars().len(),
        };
        println!("{}", ok_json("import-settings", datos)?);
    } else if escrito {
        println!(
            "OK: {} escrito (version {}, {} servidores, {} sitios)",
            output.display(),
            manifest.version,
            manifest.servers.len(),
            manifest.sites.len()
        );
    } else {
        println!(
            "OK: {} valido (dry-run, sin escribir; version {}, {} servidores, {} sitios)",
            output.display(),
            manifest.version,
            manifest.servers.len(),
            manifest.sites.len()
        );
    }
    Ok(ExitCode::Ok)
}

/// Deriva el plan del manifiesto; sin archivo el plan es vacio (cero-config).
fn construir_plan(manifest_path: &Path) -> std::result::Result<Plan, CoolifyError> {
    if !manifest_path.exists() {
        return Ok(Plan::empty(None));
    }
    let manifest = Manifest::load(manifest_path)
        .map_err(|error| CoolifyError::Validation(error.to_string()))?;
    let nombre = manifest_path
        .file_name()
        .map(|nombre| nombre.to_string_lossy().into_owned())
        .unwrap_or_else(|| "pier.toml".to_string());
    Ok(Plan::from_manifest(&manifest, &nombre))
}

/// Imprime el plan y devuelve `Drift` (3) si hay cambios pendientes.
fn planificar(manifest_path: &Path, json: bool) -> std::result::Result<ExitCode, CoolifyError> {
    let plan = match construir_plan(manifest_path) {
        Ok(plan) => plan,
        Err(error) => return Ok(reportar("plan", &error, json)),
    };
    if json {
        println!("{}", plan.to_json_compact()?);
    } else {
        imprimir_plan(&plan);
    }
    Ok(plan.exit_code())
}

fn imprimir_plan(plan: &Plan) {
    let origen = plan.manifest.as_deref().unwrap_or("(sin manifiesto)");
    println!(
        "Plan dry-run: {} ({} cambios, hash {})",
        origen, plan.changes, plan.plan_hash
    );
    for action in &plan.actions {
        println!("  - {}: {}", action.id, action.description);
    }
}

fn mostrar_config_path(
    config_path: &Path,
    json: bool,
) -> std::result::Result<ExitCode, CoolifyError> {
    if json {
        let datos = ConfigPathOk {
            path: config_path.display().to_string(),
        };
        println!("{}", ok_json("get-config-path", datos)?);
    } else {
        println!("{}", config_path.display());
    }
    Ok(ExitCode::Ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTINGS_PRUEBA: &str = r#"{"vps":{"ip":"203.0.113.10","user":"root","sshKey":"/home/usuario/.ssh/id_ed25519"},"coolify":{"baseUrl":"http://203.0.113.10:8000","apiToken":"tok-prueba-1","serverUuid":"srv-1","projectUuid":"proj-1"},"wordpress":{"dbUser":"manager","dbPassword":"clave-db-1","defaultAdminEmail":"ops@ejemplo.test"},"glory":{"templateRepo":"https://github.com/ejemplo/plantilla.git","libraryRepo":"https://github.com/ejemplo/libreria.git"},"sitios":[{"nombre":"blog","dominio":"https://blog.ejemplo.test/"}]}"#;

    #[test]
    fn validar_manifiesto_acepta_minimo_y_rechaza_version_desconocida() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("pier.toml");
        std::fs::write(&ruta, "version = 1\n").unwrap();
        assert_eq!(validar_manifiesto(&ruta, true).unwrap(), ExitCode::Ok);
        std::fs::write(&ruta, "version = 2\n").unwrap();
        assert_eq!(validar_manifiesto(&ruta, false).unwrap(), ExitCode::Usage);
    }

    #[test]
    fn importar_settings_escribe_manifiesto_valido_sin_secretos() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("settings.json");
        std::fs::write(&config, SETTINGS_PRUEBA).unwrap();
        let salida = dir.path().join("pier.toml");
        assert_eq!(
            importar_settings(&config, &salida, false, false, true).unwrap(),
            ExitCode::Ok
        );
        let texto = std::fs::read_to_string(&salida).unwrap();
        assert!(texto.contains("version = 1"));
        assert!(!texto.contains("tok-prueba-1"));
        assert!(!texto.contains("clave-db-1"));
        assert!(pier_core::manifest::Manifest::load(&salida).is_ok());
        assert!(importar_settings(&config, &salida, false, false, false).is_err());
        importar_settings(&config, &salida, true, false, false).unwrap();
    }

    #[test]
    fn importar_settings_dry_run_no_escribe_el_archivo() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("settings.json");
        std::fs::write(&config, SETTINGS_PRUEBA).unwrap();
        let salida = dir.path().join("pier.toml");
        assert_eq!(
            importar_settings(&config, &salida, false, true, true).unwrap(),
            ExitCode::Ok
        );
        assert!(!salida.exists());
    }

    #[test]
    fn plan_sin_manifiesto_es_vacio_y_con_sitios_es_drift() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("pier.toml");
        assert_eq!(planificar(&ruta, true).unwrap(), ExitCode::Ok);
        let manifiesto = "version = 1\n\n[[servers]]\nname = \"principal\"\nhost = \"203.0.113.10\"\nuser = \"deploy\"\nssh_key = \"env:PIER_SSH_KEY\"\n\n[servers.coolify]\nbase_url = \"http://203.0.113.10:8000\"\napi_token = \"env:COOLIFY_API_TOKEN\"\n\n[[sites]]\nname = \"blog\"\nserver = \"principal\"\nruntime = \"coolify\"\ndomain = \"blog.ejemplo.test\"\n\n[sites.coolify]\nproject_uuid = \"proj-1\"\nserver_uuid = \"srv-1\"\n";
        std::fs::write(&ruta, manifiesto).unwrap();
        assert_eq!(planificar(&ruta, false).unwrap(), ExitCode::Drift);
        let plan = construir_plan(&ruta).unwrap();
        assert_eq!(plan.changes, 1);
        assert_eq!(plan.manifest.as_deref(), Some("pier.toml"));
    }

    #[test]
    fn plan_con_manifiesto_invalido_devuelve_usage() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("pier.toml");
        std::fs::write(&ruta, "version = 9\n").unwrap();
        assert_eq!(planificar(&ruta, true).unwrap(), ExitCode::Usage);
    }
}
