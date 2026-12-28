// Arranque asíncrono del binario (CLI y servidor MCP), separado del `main` síncrono.
use clap::{CommandFactory, FromArgMatches};
use crate::cli::Cli;
use pier_core::{config, env_loader, logging};
use pier_mcp as mcp;

use crate::cli;

pub async fn async_main() -> i32 {
    let cli = parse_cli();
    let config_path = config::Settings::resolve_config_path(cli.config.as_deref());

    if let Err(error) = env_loader::load_for_config(&config_path) {
        eprintln!("Error cargando .env: {error}");
        return 1;
    }

    let is_mcp = cli.mode_is_mcp();
    if let Err(e) = logging::init_with_mode(&cli.log_level, cli.log_dir.as_deref(), is_mcp) {
        eprintln!("Error inicializando logging: {e}");
        return 1;
    }

    let result = match is_mcp {
        true => mcp::server::run(&config_path).await,
        false => cli::run(cli).await,
    };

    if let Err(e) = result {
        tracing::error!("{e:#}");
        eprintln!("Error: {e:#}");
        return 1;
    }

    0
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
