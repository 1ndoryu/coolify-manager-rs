/* Structs de argumentos de subcomandos clap (extraidos del enum Command). */

use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct EnvToggleArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Nombre de la variable
    #[arg(long)]
    pub key: String,

    /// Nuevo valor
    #[arg(long)]
    pub value: String,

    /// Reiniciar el servicio después del cambio
    #[arg(long, default_value_t = false)]
    pub restart: bool,

    /// Solo muestra qué haría sin aplicar
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct GuiApiArgs {
    /// Direccion local de escucha
    #[arg(long, default_value = "127.0.0.1:8787")]
    pub bind: std::net::SocketAddr,
}

