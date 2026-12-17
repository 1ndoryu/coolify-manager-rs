// Arranque asíncrono del binario (CLI y servidor MCP), separado del `main` síncrono.
use clap::Parser;
use cli::Cli;
use coolify_manager::{config, env_loader, logging, mcp};

use crate::cli;

pub async fn async_main() -> i32 {
    let cli = Cli::parse();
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
