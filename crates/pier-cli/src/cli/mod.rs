/*
 * CLI — definicion de comandos con clap.
 * Cada subcomando mapea a un handler en commands/.
 * [257B-1] Agregados comandos de investigación de incidentes.
 */

mod dispatch;

#[path = "args_01.rs"]
mod args_01;
pub use args_01::*;
#[path = "args_02.rs"]
mod args_02;
pub use args_02::*;
#[path = "args_03.rs"]
mod args_03;
pub use args_03::*;
#[path = "args_04.rs"]
mod args_04;
pub use args_04::*;
#[path = "args_05.rs"]
mod args_05;
pub use args_05::*;

use clap::{Parser, Subcommand};
use std::path::PathBuf;

pub use dispatch::run;

#[derive(Parser)]
#[command(
    name = "coolify-manager",
    version,
    about = "Gestor de despliegues WordPress en Coolify"
)]
pub struct Cli {
    /// Nivel de logging (trace, debug, info, warn, error)
    #[arg(long, default_value = "info", global = true)]
    pub log_level: String,

    /// Directorio para archivos de log
    #[arg(long, global = true)]
    pub log_dir: Option<String>,

    /// Ruta al archivo de configuracion (settings.json)
    #[arg(long, short = 'c', global = true)]
    pub config: Option<PathBuf>,

    /// Inicia en modo MCP (Model Context Protocol) servidor stdio
    #[arg(long, global = true)]
    pub mcp: bool,

    /// Emite salida JSON compacta y determinista (contrato para agentes)
    #[arg(long, global = true)]
    pub json: bool,

    /// Aprueba explicitamente un comando mutante o destructivo (guardrail PR-008)
    #[arg(long, global = true)]
    pub yes: bool,

    /// Aprueba un comando mutante solo si el plan coincide con este hash (el que imprime --dry-run)
    #[arg(long = "plan-hash", global = true)]
    pub plan_hash: Option<String>,

    #[command(subcommand)]
    pub command: Option<Command>,
}

impl Cli {
    /// Detecta si se invoca en modo MCP (flag explícito o sin subcomando).
    pub fn mode_is_mcp(&self) -> bool {
        self.mcp || self.command.is_none()
    }
}

#[derive(Subcommand)]
pub enum Command {
    /// Crea un nuevo sitio WordPress con tema Glory en Coolify
    New(NewArgs),

    /// Despliega o actualiza el tema Glory en un sitio existente
    Deploy(DeployArgs),

    /// Deploy zero-downtime para servicios Docker Compose (Rust, etc.)
    DeployService(DeployServiceArgs),

    /// Compila la imagen en el laptop, la transfiere y la carga en el VPS (sin build en VPS) [309A-1]
    BuildLaptop(BuildLaptopArgs),

    /// Fija el docker-compose de un stack existente sin pasar por deploy-service [299A-2]
    SetCompose(SetComposeArgs),

    /// Dispara el deploy oficial de Coolify (materializa el raw) y espera Up [06AA-5]
    OfficialDeploy(OfficialDeployArgs),

    /// Borrado seguro y completo de un stack desechable (verificación + confirmación tipada)
    DeleteSite(DeleteSiteArgs),

    /// Lista todos los sitios configurados
    List(ListArgs),

    /// Reinicia los servicios de un sitio
    Restart(RestartArgs),

    /// Detiene los servicios de UN sitio (sin borrar nada; sin --all a propósito)
    Stop(StopArgs),

    /// Cambia dónde compila deploy-service para un sitio: laptop | vps [01AA-3]
    SetBuildMode(SetBuildModeArgs),

    /// Importa un archivo SQL en la base de datos del sitio
    Import(ImportArgs),

    /// Exporta la base de datos del sitio a un archivo SQL
    Export(ExportArgs),

    /// Crea o lista copias de seguridad externas del sitio
    Backup(BackupArgs),

    /// Restaura un backup especifico en un sitio
    Restore(RestoreArgs),

    /// Restaura un data directory raw de PostgreSQL (tarball) en un sitio existente
    RestorePgData(RestorePgDataArgs),

    /// Diagnostico completo de un sitio: contenedores, discos, BD, logs y archivos.
    Diagnose(DiagnoseArgs),

    /// Ejecuta health checks remotos y HTTP del sitio
    Health(HealthArgs),

    /// Migra un sitio completo a otro target configurado
    Migrate(MigrateArgs),

    /// Conmuta los registros DNS del sitio hacia una IP o target
    SwitchDns(SwitchDnsArgs),

    /// [156A-1] Configura DNS completo de un sitio (registros + verificación HTTPS)
    SetupSiteDns(SetupSiteDnsArgs),

    /// [B4-4] Elimina un registro DNS huérfano (sin sitio en settings)
    DeleteDns(DeleteDnsArgs),

    /// Audita rendimiento y seguridad de la VPS
    Audit(AuditArgs),

    /// Audita el plano de control de Coolify (contenedores core, procesos y logs)
    AuditControlPlane(AuditControlPlaneArgs),

    /// Audita postura de seguridad del host: SSH, firewall, fail2ban y puertos expuestos
    AuditSecurity(AuditSecurityArgs),

    /// Audita Redis/THP/overcommit para distinguir latencia propia vs host ruidoso
    AuditRedisLatency(AuditRedisLatencyArgs),

    /// Endurece SSH segun la politica declarada del target y valida rollback seguro
    HardenSsh(HardenSshArgs),

    /// Aplica firewall host-level y fail2ban segun la politica declarada del target
    EnforceHostSecurity(EnforceHostSecurityArgs),

    /// Gestiona el plano de control de Coolify en un target sin tocar los sitios alojados
    CoolifyControlPlane(CoolifyControlPlaneArgs),

    /// Instala Coolify en un target remoto usando SSH
    InstallCoolify(InstallCoolifyArgs),

    /// Prepara un target remoto como runtime ligero de hosting
    BootstrapTargetLight(BootstrapTargetLightArgs),

    /// Provisiona un hosting normal sobre el runtime ligero
    ProvisionStatic(ProvisionStaticArgs),

    /// Lista los sitios detectados en el runtime ligero de un target
    InventoryLight(InventoryLightArgs),

    /// Crea o lista backups remotos de un sitio lightweight
    LightBackup(LightBackupArgs),

    /// Restaura un backup remoto sobre un sitio lightweight
    LightRestore(LightRestoreArgs),

    /// Ejecuta una accion sobre un sitio del runtime ligero
    LightSite(LightSiteArgs),

    /// Deploy seguro en Docker Compose puro: blue-green, Caddy TLS, healthcheck y rollback (PR-010)
    ComposeDeploy(ComposeDeployArgs),

    /// Deploy seguro fuera de contenedor: systemd endurecido, releases inmutables, proxy TLS y rollback (PR-011)
    NativeDeploy(NativeDeployArgs),

    /// Migracion transaccional entre runtimes: Coolify/Contenedor/Nativo -> Compose o Nativo con corte y rollback (PR-012)
    MigrateStack(MigrateStackArgs),

    /// Aprovisiona un tenant multi-cliente: usuario, arbol aislado, slice con cuotas y red Docker (PR-013)
    TenantProvision(TenantProvisionArgs),

    /// Audita el aislamiento de los tenants y cuenta accesos cruzados (S4, PR-013)
    TenantAudit(TenantAuditArgs),

    /// Desinstala Coolify de un target remoto
    UninstallCoolify(UninstallCoolifyArgs),

    /// Purga workloads Docker remanentes del target
    PurgeDockerHost(PurgeDockerHostArgs),

    /// Audita seguridad WordPress o rota password admin
    WpSecurity(WpSecurityArgs),

    /// Ejecuta un comando en el contenedor del sitio
    Exec(ExecArgs),

    /// Ejecuta un comando directamente en el host del VPS via SSH
    HostExec(HostExecArgs),

    /// Copia verificada de un origen a una VPS de respaldo (rsync + manifiesto)
    Archivar(ArchivarArgs),

    /// Inventario de solo lectura de disco, backups y trabajos del VPS
    Espacio(EspacioArgs),

    /// [119A-4] Autentica el Docker de la VPS contra un registry privado
    /// (token via $CM_REGISTRY_TOKEN, nunca en argv ni logs)
    RegistryLogin(RegistryLoginArgs),

    /// Ver logs del contenedor o debug.log de WordPress
    Logs(LogsArgs),

    /// Activa o desactiva WP_DEBUG
    Debug(DebugArgs),

    /// Gestiona cache headers HTTP del sitio
    Cache(CacheArgs),

    /// Muestra estado de Git en el tema Glory remoto
    GitStatus(GitStatusArgs),

    /// Cambia el dominio de un sitio WordPress
    SetDomain(SetDomainArgs),

    /// Redeploy seguro del servicio
    Redeploy(RedeployArgs),

    /// Detecta y corrige mismatch de contraseña entre DATABASE_URL y PostgreSQL
    FixDbAuth(FixDbAuthArgs),

    /// Agrega servicio WebSocket (Bun) a un stack Kamples existente
    DeployWebsocket(DeployWebsocketArgs),

    /// Sube un script local al contenedor y lo ejecuta
    RunScript(RunScriptArgs),

    /// Configura SMTP relay en el sitio WordPress
    Smtp(SmtpArgs),

    /// Autoriza Google Drive con tu cuenta personal (OAuth)
    AuthDrive,

    /// Instala backup-server.sh + crontab en el VPS
    InstallBackups(InstallBackupsArgs),

    /// Failover: restaura un sitio en un VPS alternativo usando backup de Drive
    Failover(FailoverArgs),

    /// Sincroniza variables de entorno entre el .env local y el servicio en Coolify
    SyncEnv(SyncEnvArgs),

    /// Prepara Tailscale en el host VPS
    Tailscale(TailscaleArgs),

    /// Aplica optimizaciones host-level repetibles (swap + sysctl)
    OptimizeHost(OptimizeHostArgs),

    /// Actualiza paquetes del host remoto
    MaintainHost(MaintainHostArgs),

    /// Evalua la ventana de mantenimiento de un target
    CheckMaintenanceWindow(CheckMaintenanceWindowArgs),

    /// Instala o retira el timer remoto de mantenimiento en un target
    ScheduleMaintenance(ScheduleMaintenanceArgs),

    /// Ejecuta SQL arbitrario contra el contenedor PostgreSQL de un sitio
    RunSql(RunSqlArgs),

    /// Diagnostica la salud de la BD: tablas, migraciones, columnas
    DbCheck(DbCheckArgs),

    /// Aplica migraciones SQL pendientes contra la BD del sitio
    DbMigrate(DbMigrateArgs),

    // ──────────────────────────────────────────────────────────────
    // [257B-1] Comandos de investigación de incidentes
    // ──────────────────────────────────────────────────────────────
    /// Investigación completa de incidente: recolecta commit, container, events, logs, health, DB
    IncidentInvestigate(IncidentInvestigateArgs),

    /// Busca logs con patrones predefinidos de incidente (FREEZE, panic, OOM, etc.)
    IncidentLogs(IncidentLogsArgs),

    /// Historial de eventos de ciclo de vida del contenedor (create, start, die, destroy, oom)
    ContainerEvents(ContainerEventsArgs),

    /// Inspecciona estado detallado del contenedor: restart count, OOM, recursos
    ContainerInspect(ContainerInspectArgs),

    /// Métricas de recursos del contenedor: CPU, memoria, red, disco
    ContainerStats(ContainerStatsArgs),

    /// Métricas rápidas de PostgreSQL: conexiones, queries lentas, locks, tablas
    DbStats(DbStatsArgs),

    /// Compara la BD de un sitio contra un dump o contra otro sitio (E12)
    DbCompare(DbCompareArgs),

    /// Cambia rápidamente una variable de entorno en Coolify (para mitigación de incidentes)
    EnvToggle(EnvToggleArgs),

    /// Valida un manifiesto pier.toml con esquema estricto (sin secretos en claro)
    Validate(ValidateArgs),

    /// Importa settings.json a un manifiesto pier.toml portable (secretos como env:VAR)
    ImportSettings(ImportSettingsArgs),

    /// Deriva un plan verificable (dry-run) del manifiesto pier.toml sin mutar nada
    Plan(PlanArgs),

    /// Muestra la ruta de settings.json resuelta por el binario actual
    GetConfigPath,
}
