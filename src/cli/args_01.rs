/* Structs de argumentos de subcomandos clap (extraidos del enum Command). */

use clap::Args;
use std::path::PathBuf;

#[derive(Args)]
pub struct NewArgs {
    /// Nombre unico del sitio (slug)
    #[arg(short, long)]
    pub name: String,

    /// Dominio completo con protocolo (https://...)
    #[arg(short, long)]
    pub domain: String,

    /// Rama del tema Glory
    #[arg(long, default_value = "main")]
    pub glory_branch: String,

    /// Rama de la libreria Glory
    #[arg(long, default_value = "main")]
    pub library_branch: String,

    /// Template de stack (wordpress, kamples, rust, minecraft)
    #[arg(long, default_value = "wordpress")]
    pub template: String,

    /// Target opcional donde desplegar el sitio
    #[arg(long)]
    pub target: Option<String>,

    /// [268A-5] Repositorio git para stacks Rust (default: glory-rs).
    /// Proyectos no-glory (p. ej. ong-agape) pasan su propio repo.
    #[arg(long)]
    pub repo_url: Option<String>,

    /// [268A-5] Binario Rust (Cargo package name) para stacks Rust (default: glory-backend)
    #[arg(long)]
    pub app_bin: Option<String>,

    /// [268A-5] Directorio del frontend dentro del repo para stacks Rust (default: frontend)
    #[arg(long)]
    pub frontend_dir: Option<String>,

    /// [119A-4] Imagen precompilada (registry/owner/app:tag) para stacks Rust:
    /// usa el template rust-image (pull) en vez de compilar en la VPS.
    /// Exige tag fijo; `:latest` se rechaza.
    #[arg(long)]
    pub image: Option<String>,

    /// [01AA-3] Dónde compila deploy-service: laptop (default) o vps (ruta clásica)
    #[arg(long, default_value = "laptop")]
    pub build_mode: String,

    /// Omitir instalacion del tema
    #[arg(long)]
    pub skip_theme: bool,

    /// Omitir configuracion de cache headers
    #[arg(long)]
    pub skip_cache: bool,
}

#[derive(Args)]
pub struct DeployArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Rama del tema Glory
    #[arg(long)]
    pub glory_branch: Option<String>,

    /// Rama de la libreria Glory
    #[arg(long)]
    pub library_branch: Option<String>,

    /// Actualiza en vez de reinstalar
    #[arg(long)]
    pub update: bool,

    /// Omitir compilacion de React
    #[arg(long)]
    pub skip_react: bool,

    /// Fuerza git reset --hard antes de pull
    #[arg(long)]
    pub force: bool,

    /// Omitir backup automatico pre-deploy
    #[arg(long)]
    pub skip_backup: bool,
}

#[derive(Args)]
pub struct DeployServiceArgs {
    /// Nombre del sitio en settings.json
    #[arg(short, long)]
    pub name: String,

    /// Omitir build (asume imagen ya construida)
    #[arg(long)]
    pub skip_build: bool,

    /// Ejecutar seed de datos de prueba post-deploy
    #[arg(long)]
    pub seed: bool,

    /// No sincronizar compose con Coolify API
    #[arg(long)]
    pub skip_compose_sync: bool,

    /// Omitir backup pre-deploy
    #[arg(long)]
    pub skip_backup: bool,

    /// Imagen a desplegar (overridea imageRef de settings, p. ej. cm-local/sitio:sha)
    #[arg(long)]
    pub image: Option<String>,
}

#[derive(Args)]
pub struct BuildLaptopArgs {
    /// Nombre del sitio en settings.json (modo sitio: template rust)
    #[arg(short, long, conflicts_with = "dockerfile")]
    pub name: Option<String>,

    /// Dockerfile suelto a compilar (modo fichero: sin sitio previo; requiere --tag) [309A-1/F3]
    #[arg(long)]
    pub dockerfile: Option<String>,

    /// Target de subida/carga en modo fichero (default: target default) [309A-1/F3]
    #[arg(long)]
    pub target: Option<String>,

    /// Tag fijo (modo sitio default cm-local/<sitio>:<sha12> del BRANCH; modo fichero obligatorio)
    #[arg(long)]
    pub tag: Option<String>,

    /// Conserva el .tgz local tras la subida
    #[arg(long)]
    pub keep_tarball: bool,

    /// Solo build_mode=builder: compila en la VPS de build y deja el .tgz local sin cargarlo en el target (ensayo)
    #[arg(long)]
    pub sin_envio: bool,

    /// Binario docker local (default "docker")
    #[arg(long, default_value = "docker")]
    pub docker_bin: String,
}

#[derive(Args)]
pub struct SetComposeArgs {
    /// Nombre del sitio en settings.json (única forma de identificar el objetivo)
    #[arg(short, long)]
    pub name: String,

    /// Fichero con el compose a fijar (excluyente con --stdin)
    #[arg(long, conflicts_with = "stdin")]
    pub compose_file: Option<String>,

    /// Lee el compose desde stdin (heredoc del operador)
    #[arg(long)]
    pub stdin: bool,

    /// Solo muestra lo que se haría sin tocar la API
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct OfficialDeployArgs {
    /// Nombre del sitio en settings.json (única forma de identificar el objetivo)
    #[arg(short, long)]
    pub name: String,

    /// Solo muestra lo que se haría sin tocar host ni API
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct DeleteSiteArgs {
    /// Nombre del sitio en settings.json (única forma de identificar el objetivo)
    #[arg(short, long)]
    pub name: String,

    /// Confirmación tipada: debe ser idéntica a --name
    #[arg(long)]
    pub confirm: String,

    /// Solo muestra lo que se haría sin tocar host ni API
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Args)]
pub struct ListArgs {
    /// Muestra informacion adicional
    #[arg(long)]
    pub detailed: bool,
}

#[derive(Args)]
pub struct RestartArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: Option<String>,

    /// Reinicia todos los sitios
    #[arg(long)]
    pub all: bool,

    /// Solo reinicia contenedor de BD
    #[arg(long)]
    pub only_db: bool,

    /// Solo reinicia contenedor WordPress
    #[arg(long)]
    pub only_wordpress: bool,
}

#[derive(Args)]
pub struct StopArgs {
    /// Nombre del sitio en settings.json
    #[arg(short, long)]
    pub name: String,
}

#[derive(Args)]
pub struct SetBuildModeArgs {
    /// Nombre del sitio en settings.json
    #[arg(short, long)]
    pub name: String,

    /// Modo nuevo: laptop (compila aquí) o vps (ruta clásica)
    #[arg(long)]
    pub mode: String,
}

#[derive(Args)]
pub struct ImportArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Ruta local al archivo .sql
    #[arg(short, long)]
    pub file: PathBuf,

    /// Corregir URLs al dominio configurado tras importar
    #[arg(long)]
    pub fix_urls: bool,
}

#[derive(Args)]
pub struct ExportArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Ruta local de salida
    #[arg(short, long)]
    pub output: Option<PathBuf>,
}

#[derive(Args)]
pub struct BackupArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Tier de backup: daily, weekly, manual
    #[arg(long, default_value = "manual")]
    pub tier: String,

    /// Etiqueta opcional para el backup
    #[arg(long)]
    pub label: Option<String>,

    /// Lista backups existentes en vez de crear uno nuevo
    #[arg(long)]
    pub list: bool,
}

#[derive(Args)]
pub struct RestoreArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Identificador del backup
    #[arg(long)]
    pub backup_id: String,

    /// Omite snapshot de seguridad previo
    #[arg(long)]
    pub skip_safety_snapshot: bool,
}

#[derive(Args)]
pub struct RestorePgDataArgs {
    /// Nombre del sitio
    #[arg(short, long)]
    pub name: String,

    /// Ruta al tarball del data directory (local o remoto en el VPS)
    #[arg(short, long)]
    pub file: PathBuf,

    /// Nombre de la base de datos (default: rust_db)
    #[arg(long)]
    pub database: Option<String>,

    /// Omite el safety snapshot previo
    #[arg(long)]
    pub skip_safety_snapshot: bool,
}

#[derive(Args)]
pub struct DiagnoseArgs {
    /// Nombre del sitio en settings.json
    #[arg(short, long)]
    pub name: String,

    /// Output en JSON en vez de texto formateado
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Args)]
pub struct HealthArgs {
    /// Nombre del sitio (opcional con --all)
    #[arg(short, long, required_unless_present = "all")]
    pub name: Option<String>,
    /// Verificar todos los sitios
    #[arg(long, default_value_t = false)]
    pub all: bool,
    /// Enviar alerta por email si un sitio esta caido
    #[arg(long, default_value_t = false)]
    pub alert: bool,
    /// Reparar fallos recuperables de red en servicios Rust
    #[arg(long, default_value_t = false)]
    pub repair: bool,
}

