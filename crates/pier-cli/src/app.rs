// Arranque asíncrono del binario (CLI y servidor MCP), separado del `main` síncrono.
use clap::{CommandFactory, FromArgMatches};
use crate::cli::Cli;
use pier_core::contract::{error_json, ExitCode};
use pier_core::error::CoolifyError;
use pier_core::{config, env_loader, logging};
use pier_mcp as mcp;

use crate::cli;

pub async fn async_main() -> i32 {
    let cli = parse_cli();
    let config_path = config::Settings::resolve_config_path(cli.config.as_deref());
    let json = cli.json;

    if let Err(error) = env_loader::load_for_config(&config_path) {
        return fallar(&error, json);
    }

    let is_mcp = cli.mode_is_mcp();
    /* Con --json los logs van a stderr/archivo para dejar stdout solo con JSON */
    if let Err(e) = logging::init_with_mode(&cli.log_level, cli.log_dir.as_deref(), is_mcp || json) {
        eprintln!("Error inicializando logging: {e}");
        return ExitCode::Error.as_i32();
    }

    let result = match is_mcp {
        true => mcp::server::run(&config_path).await.map(|()| ExitCode::Ok),
        false => {
            /* [PR-008] argv crudo (sin argv[0]) para la huella del plan. */
            let argv: Vec<String> = std::env::args().skip(1).collect();
            cli::run(cli, argv).await
        }
    };

    match result {
        Ok(code) => code.as_i32(),
        Err(error) => fallar(&error, json),
    }
}

/// Reporta un error de dominio: sobre JSON compacto con `--json`, texto si no.
fn fallar(error: &CoolifyError, json: bool) -> i32 {
    if json {
        println!("{}", error_json("pier", error));
    } else {
        tracing::error!("{error:#}");
        eprintln!("Error: {error:#}");
    }
    ExitCode::from_error(error).as_i32()
}

/// Toma el nombre del binario invocado (pier o coolify-manager) para --help/--version.
fn parse_cli() -> Cli {
    let bin = std::env::args_os()
        .next()
        .and_then(|arg| {
            std::path::Path::new(&arg)
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .filter(|name| name == "pier" || name == "coolify-manager")
        .unwrap_or_else(|| "pier".to_string());
    let matches = Cli::command().name(bin).get_matches();
    match Cli::from_arg_matches(&matches) {
        Ok(cli) => cli,
        Err(error) => error.exit(),
    }
}
