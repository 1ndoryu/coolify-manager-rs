/* Structs de argumentos de subcomandos clap (extraidos del enum Command). */

use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct TailscaleArgs {
    /// Target definido en settings.json
    #[arg(long)]
    pub target: Option<String>,

    /// Auth key explicita de Tailscale
    #[arg(long)]
    pub auth_key: Option<String>,

    /// Nombre de variable de entorno de donde leer el auth key
    #[arg(long)]
    pub auth_key_env: Option<String>,

    /// Hostname con el que registrar el VPS en Tailscale
    #[arg(long)]
    pub hostname: Option<String>,

    /// Tags a anunciar en Tailscale
    #[arg(long)]
    pub advertise_tags: Option<String>,

    /// Aceptar DNS de Tailscale en el host
    #[arg(long, default_value_t = false)]
    pub accept_dns: bool,

    /// Vuelve a los valores por defecto antes de aplicar los flags
    /// (`tailscale up --reset`); necesario si el nodo se configuro a mano
    #[arg(long, default_value_t = false)]
    pub reset: bool,

    /// URL HTTP opcional a probar desde el host
    #[arg(long)]
    pub probe_url: Option<String>,

    /// Metodo HTTP del probe opcional
    #[arg(long, default_value = "GET")]
    pub probe_method: String,

    /// Body del probe opcional
    #[arg(long)]
    pub probe_body: Option<String>,
}

#[derive(Args)]
pub struct OptimizeHostArgs {
    /// Target definido en settings.json
    #[arg(long)]
    pub target: Option<String>,

    /// Tamano de swap en GB
    #[arg(long, default_value_t = 4)]
    pub swap_gb: u16,

    /// Valor de vm.swappiness
    #[arg(long, default_value_t = 10)]
    pub swappiness: u8,

    /// Valor de vm.vfs_cache_pressure
    #[arg(long, default_value_t = 50)]
    pub vfs_cache_pressure: u16,

    /// Valor de vm.overcommit_memory
    #[arg(long, default_value_t = 1)]
    pub overcommit_memory: u8,

    /// Desactiva Transparent Huge Pages
    #[arg(long, default_value_t = false)]
    pub disable_thp: bool,

    /// Persiste live-restore en Docker
    #[arg(long, default_value_t = false)]
    pub docker_live_restore: bool,

    /// Solo muestra diagnostico sin aplicar
    #[arg(long)]
    pub dry_run: bool,

    /// Cantidad de muestras para promediar CPU
    #[arg(long, default_value_t = 1)]
    pub samples: u8,

    /// Segundos entre muestras
    #[arg(long, default_value_t = 5)]
    pub interval_seconds: u8,
}

#[derive(Args)]
pub struct MaintainHostArgs {
    /// Target definido en settings.json
    #[arg(long)]
    pub target: Option<String>,

    /// Programa reboot del host
    #[arg(long, default_value_t = false)]
    pub reboot: bool,

    /// Tras el reboot, espera a que el host vuelva y valida kernel y plano de control
    #[arg(long, default_value_t = false, requires = "reboot")]
    pub wait: bool,

    /// Solo muestra que se haria sin aplicar
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Solo lectura: paquetes actualizables, retenidos, reinicio pendiente y servicios fallidos (refresca el indice de apt)
    #[arg(long, default_value_t = false, conflicts_with_all = ["apply", "reboot", "dry_run"])]
    pub check: bool,

    /// Aplica la actualizacion (es el comportamiento por defecto)
    #[arg(long, default_value_t = false, conflicts_with = "check")]
    pub apply: bool,
}

#[derive(Args)]
pub struct CheckMaintenanceWindowArgs {
    /// Target definido en settings.json
    #[arg(long)]
    pub target: Option<String>,

    /// Ejecuta el mantenimiento si la decision no queda bloqueada
    #[arg(long, default_value_t = false)]
    pub apply: bool,

    /// Solo muestra la decision sin aplicar
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Evalua aunque la politica este deshabilitada
    #[arg(long, default_value_t = false)]
    pub force_evaluate: bool,
}

#[derive(Args)]
pub struct ScheduleMaintenanceArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Solo muestra el render de lo que se instalaria
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Elimina timer, service y script remoto
    #[arg(long, default_value_t = false)]
    pub remove: bool,
}

#[derive(Args)]
pub struct RunSqlArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Query SQL a ejecutar inline
    #[arg(long)]
    pub query: Option<String>,

    /// Ruta a un archivo .sql local
    #[arg(long)]
    pub file: Option<PathBuf>,

    /// Envuelve en BEGIN/ROLLBACK
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct DbCheckArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Tablas esperadas separadas por coma
    #[arg(long)]
    pub expected_tables: Option<String>,
}

#[derive(Args)]
pub struct DbMigrateArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Directorio de migraciones
    #[arg(long)]
    pub migrations_dir: Option<PathBuf>,

    /// Aplica un archivo SQL específico
    #[arg(long)]
    pub file: Option<PathBuf>,

    /// Envuelve cada migración en BEGIN/ROLLBACK
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct RestoreClientArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Email del admin para autenticarse
    #[arg(long, default_value = "andoryyu@gmail.com")]
    pub admin_email: String,

    /// Password del admin
    #[arg(long)]
    pub admin_password: String,

    /// Stripe subscription ID a vincular
    #[arg(long)]
    pub stripe_sub_id: Option<String>,

    /// Solo verifica estado, no ejecuta bootstrap
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct IncidentInvestigateArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Output en JSON
    #[arg(long, default_value_t = false)]
    pub json: bool,

    /// Guarda el reporte en un archivo local (sin secretos)
    #[arg(long)]
    pub save: Option<PathBuf>,
}

#[derive(Args)]
pub struct IncidentLogsArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Rango temporal: 24h, 48h, 2d (default: 48h)
    #[arg(long, default_value = "48h")]
    pub since: String,

    /// Hasta este tiempo
    #[arg(long)]
    pub until: Option<String>,

    /// Patrones custom adicionales (separados por coma)
    #[arg(long)]
    pub patterns: Option<String>,

    /// Output en JSON
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct ContainerEventsArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Rango temporal (default: 24h)
    #[arg(long, default_value = "24h")]
    pub since: String,

    /// Hasta este tiempo
    #[arg(long)]
    pub until: Option<String>,

    /// Output en JSON
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct ContainerInspectArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Output en JSON
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct ContainerStatsArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Output en JSON
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct DbStatsArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Umbral de segundos para queries largas (default: 5)
    #[arg(long, default_value_t = 5)]
    pub threshold: u32,

    /// Output en JSON
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct DbCompareArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Ruta al dump (local o VPS). Si se omite y no hay --against, usa el último dump VPS
    #[arg(long)]
    pub dump: Option<String>,

    /// Nombre de otro sitio configurado para comparar en vivo
    #[arg(long)]
    pub against: Option<String>,

    /// Limitar a tablas concretas (separadas por coma)
    #[arg(long)]
    pub tables: Option<String>,

    /// Columnas volátiles a ignorar (separadas por coma)
    #[arg(long)]
    pub ignore_columns: Option<String>,

    /// Máx filas de muestra por tabla (default: 20)
    #[arg(long, default_value_t = 20)]
    pub limit_diff: usize,

    /// Output en JSON
    #[arg(long, default_value_t = false)]
    pub json: bool,

    /// Modo ligero: solo conteos + hashes sin contenedor temporal
    #[arg(long, default_value_t = false)]
    pub no_tmp_container: bool,

    /// Máx filas a extraer por tabla (seguridad, default: todas)
    #[arg(long)]
    pub extract_limit: Option<u64>,
}

