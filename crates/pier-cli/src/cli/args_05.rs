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
pub struct ValidateArgs {
    /// Ruta al manifiesto pier.toml
    #[arg(default_value = "pier.toml")]
    pub ruta: PathBuf,
}

#[derive(Args)]
pub struct ImportSettingsArgs {
    /// Ruta del manifiesto de salida
    #[arg(long, default_value = "pier.toml")]
    pub output: PathBuf,

    /// Sobrescribe el manifiesto de salida si ya existe
    #[arg(long, default_value_t = false)]
    pub force: bool,

    /// Calcula el manifiesto sin escribirlo (dry-run)
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct PlanArgs {
    /// Ruta al manifiesto pier.toml
    #[arg(long, default_value = "pier.toml")]
    pub manifest: PathBuf,

    /// Explicita el modo dry-run (el plan nunca muta estado)
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}
