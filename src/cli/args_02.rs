/* Structs de argumentos de subcomandos clap (extraidos del enum Command). */

use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct MigrateArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Solo genera y valida el plan sin ejecutar
    #[arg(long)]
    pub dry_run: bool,

    /// Conmuta DNS al target tras health OK
    #[arg(long)]
    pub switch_dns: bool,
}

#[derive(Args)]
pub struct SwitchDnsArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Target definido en settings.json para tomar su IP
    #[arg(long)]
    pub target: Option<String>,

    /// IP explícita destino
    #[arg(long)]
    pub ip: Option<String>,

    /// Solo muestra acciones sin aplicarlas
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct SetupSiteDnsArgs {
    /// Nombre del sitio (de settings.json)
    #[arg(short, long)]
    pub name: String,

    /// IP destino explícita (omite resolución automática)
    #[arg(long)]
    pub ip: Option<String>,

    /// Solo muestra lo que haría sin ejecutar
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Omite verificación HTTP post-configuración
    #[arg(long, default_value_t = false)]
    pub skip_verify: bool,
}

#[derive(Args)]
pub struct DeleteDnsArgs {
    /// Proveedor DNS en settings.json (dnsProviders[].name)
    #[arg(long)]
    pub provider: String,

    /// Zona DNS (p.ej. wandori.us)
    #[arg(long)]
    pub zone: String,

    /// Registro: nombre relativo o FQDN
    #[arg(long)]
    pub name: String,

    /// IP esperada (defecto: VPS principal); solo se borra si apunta aquí
    #[arg(long)]
    pub ip: Option<String>,

    /// Confirmación tipada: FQDN del registro (exigida salvo --dry-run)
    #[arg(long)]
    pub confirm: Option<String>,

    /// Solo muestra lo que haría sin tocar la API
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct AuditArgs {
    /// Target opcional a auditar; si se omite usa la VPS principal
    #[arg(long)]
    pub target: Option<String>,
}

#[derive(Args)]
pub struct AuditControlPlaneArgs {
    /// Target opcional a auditar; si se omite usa la VPS principal
    #[arg(long)]
    pub target: Option<String>,

    /// Ventana de logs reciente para inspeccionar el contenedor coolify
    #[arg(long, default_value = "15m")]
    pub since: String,

    /// Aplica una remediacion conservadora del control-plane antes de reauditar
    #[arg(long, default_value_t = false)]
    pub repair: bool,
}

#[derive(Args)]
pub struct AuditSecurityArgs {
    /// Target opcional a auditar; si se omite usa la VPS principal
    #[arg(long)]
    pub target: Option<String>,
}

#[derive(Args)]
pub struct AuditRedisLatencyArgs {
    /// Target opcional a auditar; si se omite usa la VPS principal
    #[arg(long)]
    pub target: Option<String>,

    /// Numero de entradas de SLOWLOG a recuperar
    #[arg(long, default_value_t = 10)]
    pub slowlog_count: u16,
}

#[derive(Args)]
pub struct HardenSshArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Solo muestra lo que se aplicaria sin tocar el host
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Aplica el endurecimiento remoto y valida reconexion
    #[arg(long, default_value_t = false)]
    pub apply: bool,
}

#[derive(Args)]
pub struct EnforceHostSecurityArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Solo muestra lo que se aplicaria sin tocar el host
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Aplica firewall/fail2ban y valida reconexion
    #[arg(long, default_value_t = false)]
    pub apply: bool,
}

#[derive(Args)]
pub struct CoolifyControlPlaneArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Accion: stop, start, status
    #[arg(long, default_value = "status")]
    pub action: String,

    /// Incluir tambien el proxy de Coolify en la accion
    #[arg(long, default_value_t = false)]
    pub include_proxy: bool,
}

#[derive(Args)]
pub struct InstallCoolifyArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,
}

#[derive(Args)]
pub struct BootstrapTargetLightArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Solo muestra lo que se haria sin tocar el host
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct ProvisionStaticArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Identificador del sitio o deployment
    #[arg(long)]
    pub site: String,

    /// Dominio inicial del sitio
    #[arg(long)]
    pub fqdn: Option<String>,

    /// Usuario SFTP a usar
    #[arg(long)]
    pub access_user: Option<String>,

    /// Password SFTP a usar
    #[arg(long)]
    pub access_password: Option<String>,

    /// Emite JSON estable para automatizaciones
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct InventoryLightArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Emite JSON estable para automatizaciones
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct LightBackupArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Identificador del sitio o deployment
    #[arg(long)]
    pub site: String,

    /// Tier remoto del backup: daily, weekly, manual
    #[arg(long, default_value = "manual")]
    pub tier: String,

    /// Etiqueta opcional para el backup
    #[arg(long)]
    pub label: Option<String>,

    /// Lista backups existentes en vez de crear uno nuevo
    #[arg(long, default_value_t = false)]
    pub list: bool,

    /// Emite JSON estable para automatizaciones
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct LightRestoreArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Identificador del sitio o deployment
    #[arg(long)]
    pub site: String,

    /// Identificador del backup remoto
    #[arg(long)]
    pub backup_id: String,

    /// Password SFTP opcional
    #[arg(long)]
    pub access_password: Option<String>,

    /// Omite el snapshot de seguridad previo
    #[arg(long, default_value_t = false)]
    pub skip_safety_snapshot: bool,

    /// Emite JSON estable para automatizaciones
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct LightSiteArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Identificador del sitio o deployment
    #[arg(long)]
    pub site: String,

    /// Accion: start, stop, restart, reconfigure, delete
    #[arg(long)]
    pub action: String,

    /// Dominio final del sitio al reconfigurar
    #[arg(long)]
    pub fqdn: Option<String>,

    /// Usuario SFTP esperado al reconfigurar
    #[arg(long)]
    pub access_user: Option<String>,

    /// Password SFTP nueva al reconfigurar
    #[arg(long)]
    pub access_password: Option<String>,

    /// En delete: elimina tambien el directorio del sitio
    #[arg(long, default_value_t = false)]
    pub delete_volumes: bool,

    /// Emite JSON estable para automatizaciones
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct UninstallCoolifyArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Elimina tambien /data/coolify y los volumenes persistentes
    #[arg(long, default_value_t = false)]
    pub purge_data: bool,

    /// Solo muestra lo que se haria sin tocar el host
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct PurgeDockerHostArgs {
    /// Nombre del target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Limpia tambien volumenes, redes custom, imagenes y builder cache
    #[arg(long, default_value_t = false)]
    pub all_data: bool,

    /// Solo muestra lo que se haria sin tocar el host
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,
}

