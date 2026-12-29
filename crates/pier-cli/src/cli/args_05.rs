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

#[derive(Args)]
pub struct ComposeDeployArgs {
    /// Target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Nombre del sitio (directorio bajo /srv/hosting)
    #[arg(long)]
    pub site: String,

    /// Dominio publico servido por Caddy (TLS automatico)
    #[arg(long)]
    pub domain: String,

    /// Imagen OCI fijada: tag distinto de latest o @sha256:<64 hex>
    #[arg(long)]
    pub image: String,

    /// Puerto HTTP interno del contenedor
    #[arg(long, default_value_t = 80)]
    pub container_port: u16,

    /// Ruta HTTP del healthcheck
    #[arg(long, default_value = "/")]
    pub health_path: String,

    /// Variable de entorno CLAVE=VALOR (repetible; gana sobre --env-file)
    #[arg(long = "env", value_name = "CLAVE=VALOR")]
    pub env: Vec<String>,

    /// Archivo local .env con lineas CLAVE=VALOR
    #[arg(long)]
    pub env_file: Option<PathBuf>,

    /// Tenant dueno del sitio ([[tenants]] de pier.toml): arbol, red y cuotas propias (PR-013)
    #[arg(long)]
    pub tenant: Option<String>,

    /// Calcula el plan verificable sin tocar el host
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Imprime el script remoto determinista (auditoria/sandbox) sin ejecutarlo
    #[arg(long, default_value_t = false)]
    pub print_script: bool,
}

#[derive(Args)]
pub struct NativeDeployArgs {
    /// Target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Nombre del sitio (directorio bajo /srv/native)
    #[arg(long)]
    pub site: String,

    /// Dominio publico servido por Caddy (TLS automatico)
    #[arg(long)]
    pub domain: String,

    /// Ruta local del binario/artefacto a desplegar (se hashea en el release id)
    #[arg(long)]
    pub artifact: PathBuf,

    /// Nombre del binario dentro del release (por defecto, el nombre del archivo)
    #[arg(long)]
    pub binary: Option<String>,

    /// Ruta HTTP del healthcheck
    #[arg(long, default_value = "/")]
    pub health_path: String,

    /// Variable de entorno CLAVE=VALOR (repetible; gana sobre --env-file)
    #[arg(long = "env", value_name = "CLAVE=VALOR")]
    pub env: Vec<String>,

    /// Archivo local .env con lineas CLAVE=VALOR
    #[arg(long)]
    pub env_file: Option<PathBuf>,

    /// Tenant dueno del sitio ([[tenants]] de pier.toml): usuario, slice, arbol y datos propios (PR-013)
    #[arg(long)]
    pub tenant: Option<String>,

    /// Calcula el plan verificable sin tocar el host
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Imprime el script remoto determinista (auditoria/sandbox) sin ejecutarlo
    #[arg(long, default_value_t = false)]
    pub print_script: bool,
}

#[derive(Args)]
pub struct MigrateStackArgs {
    /// Target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Nombre del sitio migrado (directorio bajo /srv/hosting o /srv/native)
    #[arg(long)]
    pub site: String,

    /// Dominio publico servido por Caddy (TLS automatico)
    #[arg(long)]
    pub domain: String,

    /// Runtime del stack origen: coolify, contenedor o nativo
    #[arg(long = "from")]
    pub from: String,

    /// Runtime destino de Pier: compose o nativo
    #[arg(long = "to")]
    pub to: String,

    /// Contenedor origen (por defecto, el nombre del sitio); no aplica al origen nativo
    #[arg(long)]
    pub source: Option<String>,

    /// Imagen OCI fijada para el destino compose
    #[arg(long)]
    pub image: Option<String>,

    /// Ruta local del binario a desplegar (obligatoria para destino nativo)
    #[arg(long)]
    pub artifact: Option<PathBuf>,

    /// Nombre del binario dentro del release nativo (por defecto, el nombre del archivo)
    #[arg(long)]
    pub binary: Option<String>,

    /// Puerto HTTP interno del contenedor destino (compose)
    #[arg(long, default_value_t = 80)]
    pub container_port: u16,

    /// Ruta HTTP del healthcheck
    #[arg(long, default_value = "/")]
    pub health_path: String,

    /// Variable de entorno CLAVE=VALOR del destino (repetible; gana sobre --env-file)
    #[arg(long = "env", value_name = "CLAVE=VALOR")]
    pub env: Vec<String>,

    /// Archivo local .env con lineas CLAVE=VALOR del destino
    #[arg(long)]
    pub env_file: Option<PathBuf>,

    /// IP literal a la que apuntar el corte DNS (sin ella solo se corta el proxy Caddy)
    #[arg(long)]
    pub dns_ip: Option<String>,

    /// Imprime el pier.toml generado (secretos por referencia env:VAR) sin tocar el host
    #[arg(long, default_value_t = false)]
    pub print_manifest: bool,

    /// Calcula el plan verificable sin tocar el host
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Imprime el script remoto determinista (auditoria/sandbox) sin ejecutarlo
    #[arg(long, default_value_t = false)]
    pub print_script: bool,
}

#[derive(Args)]
pub struct TenantProvisionArgs {
    /// Target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Manifiesto pier.toml con [[tenants]] y [[sites]]
    #[arg(long, default_value = "pier.toml")]
    pub manifest: PathBuf,

    /// Id del tenant a aprovisionar (obligatorio si el manifiesto declara varios)
    #[arg(long)]
    pub tenant: Option<String>,

    /// Calcula el plan verificable sin tocar el host
    #[arg(long, default_value_t = false)]
    pub dry_run: bool,

    /// Imprime el script remoto determinista (auditoria/sandbox) sin ejecutarlo
    #[arg(long, default_value_t = false)]
    pub print_script: bool,
}

#[derive(Args)]
pub struct TenantAuditArgs {
    /// Target definido en settings.json
    #[arg(long)]
    pub target: String,

    /// Manifiesto pier.toml con [[tenants]] y [[sites]]
    #[arg(long, default_value = "pier.toml")]
    pub manifest: PathBuf,

    /// Id del tenant a auditar (por defecto, todos los del manifiesto)
    #[arg(long)]
    pub tenant: Option<String>,

    /// Imprime el script remoto de auditoria (auditoria/sandbox) sin ejecutarlo
    #[arg(long, default_value_t = false)]
    pub print_script: bool,
}
