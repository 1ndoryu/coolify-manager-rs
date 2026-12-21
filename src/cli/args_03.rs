/* Structs de argumentos de subcomandos clap (extraidos del enum Command). */

use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct WpSecurityArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Ejecuta auditoría de seguridad
    #[arg(long)]
    pub audit: bool,

    /// Usuario admin cuya password se va a rotar
    #[arg(long)]
    pub user: Option<String>,

    /// Nueva password admin
    #[arg(long)]
    pub password: Option<String>,
}

#[derive(Args)]
pub struct ExecArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Comando bash a ejecutar
    #[arg(long)]
    pub command: Option<String>,

    /// Codigo PHP a ejecutar
    #[arg(long)]
    pub php: Option<String>,

    /// Contenedor objetivo (wordpress, mariadb, postgres)
    #[arg(long, default_value = "wordpress")]
    pub target: String,
}

#[derive(Args)]
pub struct HostExecArgs {
    /// Comando bash a ejecutar en el host
    #[arg(long)]
    pub command: String,

    /// Target del VPS; si se omite usa el principal
    #[arg(long)]
    pub target: Option<String>,
}

#[derive(Args)]
pub struct ArchivarArgs {
    /// Ruta absoluta de origen en el VPS (directorio o fichero)
    #[arg(long)]
    pub origen: String,

    /// Host/IP de la VPS de respaldo destino
    #[arg(long)]
    pub destino_host: String,

    /// Usuario SSH en el destino
    #[arg(long, default_value = "ubuntu")]
    pub destino_usuario: String,

    /// Ruta absoluta destino en la VPS de respaldo
    #[arg(long)]
    pub destino_ruta: String,

    /// Clave SSH en el origen para llegar al destino
    #[arg(long, default_value = "/root/.ssh/cm_archivar")]
    pub clave_ssh: String,

    /// Limite de ancho de banda rsync (KB/s)
    #[arg(long, default_value_t = 51200)]
    pub bwlimit: u64,

    /// Tras verificar la copia en esta misma corrida, borrar el origen
    #[arg(long, default_value_t = false)]
    pub borrar_origen: bool,

    /// No escribir nada: solo comprobaciones y estadisticas rsync
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Target VPS origen; si se omite usa el principal
    #[arg(long)]
    pub target: Option<String>,
}

#[derive(Args)]
pub struct EspacioArgs {
    /// Target del VPS; si se omite usa el principal
    #[arg(long)]
    pub target: Option<String>,
}

#[derive(Args)]
pub struct RegistryLoginArgs {
    /// Host del registry (por defecto ghcr.io)
    #[arg(long, default_value = "ghcr.io")]
    pub host: String,

    /// Usuario del registry
    pub user: String,

    /// Target del VPS; si se omite usa el principal
    #[arg(long)]
    pub target: Option<String>,

    /// Solo muestra lo que haría sin ejecutar nada remoto
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct LogsArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Numero de lineas a mostrar
    #[arg(short, long, default_value = "50")]
    pub lines: u32,

    /// Contenedor objetivo
    #[arg(long, default_value = "wordpress")]
    pub target: String,

    /// Ver debug.log en vez de container logs
    #[arg(long)]
    pub wp_debug: bool,

    /// Filtrar por patron
    #[arg(long)]
    pub filter: Option<String>,

    /// Usar Docker Engine API en vez de SSH
    #[arg(long)]
    pub docker_socket: Option<String>,

    /// [257B-1] Solo mostrar logs desde este tiempo (ej: 2h, 24h, 2d)
    #[arg(long)]
    pub since: Option<String>,

    /// [257B-1] Solo mostrar logs hasta este tiempo
    #[arg(long)]
    pub until: Option<String>,

    /// [257B-1] Filtrar por múltiples patrones (separados por coma)
    #[arg(long)]
    pub pattern: Option<String>,
}

#[derive(Args)]
pub struct DebugArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Habilita WP_DEBUG
    #[arg(long)]
    pub enable: bool,

    /// Deshabilita WP_DEBUG
    #[arg(long)]
    pub disable: bool,

    /// Muestra estado actual
    #[arg(long)]
    pub status: bool,
}

#[derive(Args)]
pub struct CacheArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: Option<String>,

    /// Accion: status, enable, disable
    #[arg(short, long)]
    pub action: String,

    /// Aplica a todos los sitios
    #[arg(long)]
    pub all: bool,
}

#[derive(Args)]
pub struct GitStatusArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,
}

#[derive(Args)]
pub struct SetDomainArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Nuevo dominio con protocolo
    #[arg(short, long)]
    pub domain: String,
}

#[derive(Args)]
pub struct RedeployArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Omitir backup pre-redeploy
    #[arg(long)]
    pub skip_backup: bool,
}

#[derive(Args)]
pub struct FixDbAuthArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Solo muestra qué se haría sin aplicar cambios
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct DeployWebsocketArgs {
    /// Nombre del sitio Kamples
    #[arg(short, long)]
    pub name: String,
}

#[derive(Args)]
pub struct RunScriptArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Ruta al script local
    #[arg(short, long)]
    pub file: PathBuf,

    /// Interprete (php, bash, python3)
    #[arg(short, long)]
    pub interpreter: Option<String>,

    /// Contenedor objetivo (wordpress, mariadb)
    #[arg(long, default_value = "wordpress")]
    pub target: String,

    /// Argumentos adicionales para el script
    #[arg(long)]
    pub args: Option<String>,
}

#[derive(Args)]
pub struct SmtpArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: Option<String>,

    /// Configura SMTP en todos los sitios
    #[arg(long)]
    pub all: bool,

    /// Envia correo de prueba
    #[arg(long)]
    pub test: bool,

    /// Email destino para prueba
    #[arg(long)]
    pub test_email: Option<String>,

    /// Muestra estado actual
    #[arg(long)]
    pub status: bool,
}

#[derive(Args)]
pub struct MinecraftArgs {
    /// Accion: new, logs, console, restart, status, remove
    #[arg(short, long)]
    pub action: String,

    /// Nombre del servidor
    #[arg(short = 's', long)]
    pub server_name: String,

    /// RAM asignada
    #[arg(long, default_value = "2G")]
    pub memory: String,

    /// Max jugadores
    #[arg(long, default_value = "20")]
    pub max_players: u32,

    /// Dificultad
    #[arg(long, default_value = "normal")]
    pub difficulty: String,

    /// Version de Minecraft
    #[arg(long, default_value = "LATEST")]
    pub version: String,

    /// Puerto externo
    #[arg(long, default_value = "25565")]
    pub port: u16,

    /// Comando MC (solo con action=console)
    #[arg(long)]
    pub console_command: Option<String>,

    /// Lineas de log
    #[arg(long, default_value = "100")]
    pub lines: u32,
}

#[derive(Args)]
pub struct ScheduleBackupArgs {
    /// Nombre del sitio
    #[arg(long, short = 'n')]
    pub name: Option<String>,
    /// Eliminar las tareas programadas
    #[arg(long)]
    pub remove: bool,
}

#[derive(Args)]
pub struct InstallBackupsArgs {
    /// Target donde instalar
    #[arg(long)]
    pub target: Option<String>,

    /// Solo muestra que se haria sin instalar
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Desinstala script y crontab del VPS
    #[arg(long, default_value_t = false)]
    pub uninstall: bool,
}

#[derive(Args)]
pub struct FailoverArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Nombre del target destino
    #[arg(long)]
    pub target: String,

    /// ID de backup especifico
    #[arg(long)]
    pub backup_id: Option<String>,

    /// Conmuta DNS al target tras health OK
    #[arg(long)]
    pub switch_dns: bool,

    /// Omite provisionar stack nuevo
    #[arg(long)]
    pub skip_provision: bool,
}

#[derive(Args)]
pub struct SyncEnvArgs {
    /// Nombre del sitio en settings.json
    #[arg(short, long)]
    pub name: String,

    /// Direccion: diff, push, pull
    #[arg(long, default_value = "diff")]
    pub direction: String,

    /// Solo muestra diferencias sin aplicar cambios
    #[arg(long)]
    pub dry_run: bool,

    /// Ruta al archivo .env local
    #[arg(long)]
    pub env_file: Option<PathBuf>,

    /// Limita diff/push a una o varias claves concretas
    #[arg(long, value_delimiter = ',')]
    pub only: Vec<String>,
}

