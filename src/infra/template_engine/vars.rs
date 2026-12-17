/* Bloque extraido a modulo propio. */
use super::*;

pub struct VarsTema<'a> {
    pub domain: &'a str,
    pub db_password: &'a str,
    pub root_password: &'a str,
    pub theme_repo: &'a str,
    pub library_repo: &'a str,
    pub glory_branch: &'a str,
    pub library_branch: &'a str,
    pub theme_name: &'a str,
}

/* Kamples = base WordPress + password de Postgres. */
pub struct VarsKamples<'a> {
    pub base: VarsTema<'a>,
    pub pg_password: &'a str,
}

pub fn wordpress_vars(v: &VarsTema<'_>) -> HashMap<String, String> {
    let VarsTema {
        domain,
        db_password,
        root_password,
        theme_repo,
        library_repo,
        glory_branch,
        library_branch,
        theme_name,
    } = v;
    let mut vars = HashMap::new();
    vars.insert("DOMAIN".to_string(), domain.to_string());
    vars.insert("DB_PASSWORD".to_string(), db_password.to_string());
    vars.insert("ROOT_PASSWORD".to_string(), root_password.to_string());
    /* [F5] Variables para labels Traefik explícitos */
    let domain_clean = domain
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    vars.insert("DOMAIN_CLEAN".to_string(), domain_clean.to_string());
    let domain_slug = domain_clean.replace('.', "-");
    vars.insert("DOMAIN_SLUG".to_string(), domain_slug);
    vars.insert("GLORY_THEME_REPO".to_string(), theme_repo.to_string());
    vars.insert("GLORY_LIBRARY_REPO".to_string(), library_repo.to_string());
    vars.insert("GLORY_BRANCH".to_string(), glory_branch.to_string());
    vars.insert(
        "GLORY_LIBRARY_BRANCH".to_string(),
        library_branch.to_string(),
    );
    vars.insert("GLORY_THEME_NAME".to_string(), theme_name.to_string());
    vars
}

pub fn kamples_vars(v: &VarsKamples<'_>) -> HashMap<String, String> {
    let VarsKamples { base, pg_password } = v;
    let mut vars = wordpress_vars(base);
    vars.insert("PG_PASSWORD".to_string(), pg_password.to_string());

    /* WebSocket service — secrets y dominios derivados */
    let ws_internal_secret = generate_password(32);
    let ws_ticket_secret = generate_password(32);
    vars.insert("WS_INTERNAL_SECRET".to_string(), ws_internal_secret);
    vars.insert("WS_TICKET_SECRET".to_string(), ws_ticket_secret);

    let domain_clean = base
        .domain
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    vars.insert(
        "WS_DOMAIN".to_string(),
        format!("https://ws.{domain_clean}"),
    );
    vars.insert(
        "WS_PUBLIC_URL".to_string(),
        format!("wss://ws.{domain_clean}"),
    );
    vars.insert("GLORY_BRANCH".to_string(), base.glory_branch.to_string());

    vars
}

/// Genera las variables para un stack de Minecraft.
pub fn minecraft_vars(server_name: &str) -> HashMap<String, String> {
    let mut vars = HashMap::new();
    vars.insert("SERVER_NAME".to_string(), server_name.to_string());
    vars
}

/// Genera las variables para un stack de Rust (Axum/Actix + PostgreSQL).
/// Contraseñas se delegan a Coolify ($SERVICE_PASSWORD_*).
pub fn rust_vars(
    domain: &str,
    glory_branch: &str,
    repo_url: &str,
    site_name: &str,
) -> HashMap<String, String> {
    rust_vars_full(
        domain,
        glory_branch,
        repo_url,
        site_name,
        &[],
        "glory-backend",
        "frontend",
    )
}

/// Genera las variables para un stack Rust con dominios adicionales.
pub fn rust_vars_with_extra_domains(
    domain: &str,
    glory_branch: &str,
    repo_url: &str,
    site_name: &str,
    extra_domains: &[String],
) -> HashMap<String, String> {
    rust_vars_full(
        domain,
        glory_branch,
        repo_url,
        site_name,
        extra_domains,
        "glory-backend",
        "frontend",
    )
}

/// [268A-4] Variante completa: permite fijar el binario Rust y el directorio del
/// frontend (proyectos no-glory como ong-agape). Retrocompatible por defaults.
pub fn rust_vars_full(
    domain: &str,
    glory_branch: &str,
    repo_url: &str,
    site_name: &str,
    extra_domains: &[String],
    app_bin: &str,
    frontend_dir: &str,
) -> HashMap<String, String> {
    let mut vars = HashMap::new();
    vars.insert("DOMAIN".to_string(), domain.to_string());
    /* DOMAIN_CLEAN: sin protocolo, para SERVICE_FQDN */
    let domain_clean = clean_domain(domain);
    vars.insert("DOMAIN_CLEAN".to_string(), domain_clean.to_string());
    /* DOMAIN_SLUG: sin protocolo, puntos reemplazados por guiones (para Traefik labels) */
    let primary_domain_slug = domain_slug(&domain_clean);
    vars.insert("DOMAIN_SLUG".to_string(), primary_domain_slug.clone());
    vars.insert(
        "EXTRA_DOMAIN_LABELS".to_string(),
        rust_extra_domain_labels(extra_domains, &primary_domain_slug),
    );
    vars.insert("GLORY_BRANCH".to_string(), glory_branch.to_string());
    vars.insert("REPO_URL".to_string(), repo_url.to_string());
    /* Nombre del binario Rust principal (Cargo package name) */
    vars.insert("APP_BIN".to_string(), app_bin.to_string());
    /* [268A-4] Directorio del frontend dentro del repo (proyectos no-glory) */
    vars.insert("FRONTEND_DIR".to_string(), frontend_dir.to_string());
    /* [114A-6] Nombre del sitio para bind mount persistente de uploads */
    vars.insert("SITE_NAME".to_string(), site_name.to_string());
    /* [25A-DB-AUTH] Placeholder: se reemplaza en new_site::execute() con el UUID real del stack
     * tras create_stack(), para que container_name y DATABASE_URL usen postgres-{uuid} */
    vars.insert(
        "STACK_UUID".to_string(),
        "STACK_UUID_PLACEHOLDER".to_string(),
    );
    /* [268A-5] HEALTH_PATH: el template rust-stack.yaml usa {{HEALTH_PATH}} en el
     * healthcheck del contenedor. Antes este placeholder quedaba literal en el render
     * (el manager nunca lo proveía) y el healthcheck ejecutaba una URL rota. */
    vars.insert("HEALTH_PATH".to_string(), "/api/health".to_string());
    vars
}

/// [119A-4] Añade IMAGE_REF sobre unas vars Rust ya generadas, para el template
/// `rust-image-stack.yaml` (pull desde registry, sin build en la VPS).
/// El tag `:latest` se rechaza en validación, no aquí.
pub fn with_image_ref(
    mut vars: HashMap<String, String>,
    image_ref: &str,
) -> HashMap<String, String> {
    vars.insert("IMAGE_REF".to_string(), image_ref.to_string());
    vars
}

/// Genera un password aleatorio seguro.
pub fn generate_password(length: usize) -> String {
    use rand::Rng;
    let charset = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::thread_rng();
    (0..length)
        .map(|_| {
            let idx = rng.gen_range(0..charset.len());
            charset[idx] as char
        })
        .collect()
}

