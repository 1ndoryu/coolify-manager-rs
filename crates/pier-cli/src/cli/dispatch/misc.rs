use crate::cli::Command;

use pier_core::error::CoolifyError;

use std::path::Path;

pub(super) async fn dispatch_misc_commands(
    command: Command,
    config_path: &Path,
) -> std::result::Result<(), CoolifyError> {
    match command {
        Command::List(crate::cli::ListArgs { detailed }) => pier_coolify::commands::list_sites::execute(config_path, detailed).await,
        Command::AuthDrive => pier_coolify::commands::auth_drive::execute(config_path).await,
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
            .await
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
            .await
        }
        Command::Validate(crate::cli::ValidateArgs { ruta }) => validar_manifiesto(&ruta),
        Command::ImportSettings(crate::cli::ImportSettingsArgs { output, force }) => {
            importar_settings(config_path, &output, force)
        }
        Command::GetConfigPath => {
            println!("{}", config_path.display());
            Ok(())
        }
        _ => Err(CoolifyError::Validation(
            "subcomando fuera del grupo misc".to_string(),
        )),
    }
}

/// Valida un manifiesto `pier.toml` y reporta el resultado por stdout.
fn validar_manifiesto(ruta: &Path) -> std::result::Result<(), CoolifyError> {
    let manifest = pier_core::manifest::Manifest::load(ruta)
        .map_err(|error| CoolifyError::Validation(error.to_string()))?;
    println!(
        "OK: {} valido (version {}, {} servidores, {} sitios)",
        ruta.display(),
        manifest.version,
        manifest.servers.len(),
        manifest.sites.len()
    );
    Ok(())
}

/// Importa `settings.json` a un manifiesto portable sin secretos en claro.
fn importar_settings(
    config_path: &Path,
    output: &Path,
    force: bool,
) -> std::result::Result<(), CoolifyError> {
    if output.exists() && !force {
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
    std::fs::write(output, texto)?;
    println!(
        "OK: {} escrito (version {}, {} servidores, {} sitios)",
        output.display(),
        manifest.version,
        manifest.servers.len(),
        manifest.sites.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validar_manifiesto_acepta_minimo_y_rechaza_version_desconocida() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("pier.toml");
        std::fs::write(&ruta, "version = 1\n").unwrap();
        validar_manifiesto(&ruta).unwrap();
        std::fs::write(&ruta, "version = 2\n").unwrap();
        assert!(validar_manifiesto(&ruta).is_err());
    }

    #[test]
    fn importar_settings_escribe_manifiesto_valido_sin_secretos() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("settings.json");
        let json = r#"{"vps":{"ip":"203.0.113.10","user":"root","sshKey":"/home/usuario/.ssh/id_ed25519"},"coolify":{"baseUrl":"http://203.0.113.10:8000","apiToken":"tok-prueba-1","serverUuid":"srv-1","projectUuid":"proj-1"},"wordpress":{"dbUser":"manager","dbPassword":"clave-db-1","defaultAdminEmail":"ops@ejemplo.test"},"glory":{"templateRepo":"https://github.com/ejemplo/plantilla.git","libraryRepo":"https://github.com/ejemplo/libreria.git"},"sitios":[{"nombre":"blog","dominio":"https://blog.ejemplo.test/"}]}"#;
        std::fs::write(&config, json).unwrap();
        let salida = dir.path().join("pier.toml");
        importar_settings(&config, &salida, false).unwrap();
        let texto = std::fs::read_to_string(&salida).unwrap();
        assert!(texto.contains("version = 1"));
        assert!(!texto.contains("tok-prueba-1"));
        assert!(!texto.contains("clave-db-1"));
        assert!(pier_core::manifest::Manifest::load(&salida).is_ok());
        assert!(importar_settings(&config, &salida, false).is_err());
        importar_settings(&config, &salida, true).unwrap();
    }
}
