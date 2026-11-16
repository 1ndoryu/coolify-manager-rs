/*
 * ThemeManager — instalacion y actualizacion del tema Glory.
 * Equivale a WordPress/ThemeManager.psm1.
 */

use crate::config::GloryConfig;
use crate::domain::{PhpConfig, SmtpConfig};
use crate::infra::docker;
use crate::infra::ssh_client::SshClient;

async fn obtener_hash_archivo_remoto(
    ssh: &SshClient,
    container_id: &str,
    ruta: &str,
) -> Option<String> {
    let comando = format!("if [ -f {ruta} ]; then sha256sum {ruta} | awk '{{print $1}}'; fi");

    match docker::docker_exec(ssh, container_id, &comando).await {
        Ok(resultado) if resultado.success() => {
            let hash = resultado.stdout.trim();
            if hash.is_empty() {
                None
            } else {
                Some(hash.to_string())
            }
        }
        _ => None,
    }
}
/// Instala el tema Glory completo dentro del contenedor WordPress.
/* [119A-3] Contexto de `update_glory_theme`: agrupa los 12 parámetros + rutas
 * derivadas para que cada fase reciba solo `&CtxActualizacionTema`.
 * (Antes era una sola función de ~350 líneas; ahora es un orquestador fino.) */
struct CtxActualizacionTema<'a> {
    ssh: &'a SshClient,
    container_id: &'a str,
    stack_uuid: &'a str,
    glory_config: &'a GloryConfig,
    glory_branch: &'a str,
    library_branch: &'a str,
    theme_name: &'a str,
    skip_react: bool,
    force: bool,
    php_config: Option<&'a PhpConfig>,
    smtp_config: Option<&'a SmtpConfig>,
    disable_wp_cron: bool,
    theme_dir: String,
    glory_dir: String,
    react_dir: String,
    composer_lock: String,
    npm_lock: String,
}

impl<'a> CtxActualizacionTema<'a> {
    /* Recibe los params agrupados (119A-6) en vez de 12 sueltos.
     * `theme_name` es ya el tema ACTIVO resuelto (ver `resolver_tema_activo`). */
    async fn nuevo(p: &ParamsActualizacionTema<'a>, theme_name: &'a str) -> Self {
        let ParamsActualizacionTema {
            ssh,
            container_id,
            stack_uuid,
            glory_config,
            glory_branch,
            library_branch,
            theme_name: _,
            skip_react,
            force,
            php_config,
            smtp_config,
            disable_wp_cron,
        } = *p;
        let theme_dir = format!("/var/www/html/wp-content/themes/{theme_name}");
        let glory_dir = format!("{theme_dir}/Glory");
        /* [CM-DEPLOY-TEMA-ACTIVO] El build de React no siempre vive en la raiz
         * del tema: en glorytemplate la raiz no tiene `package.json` (esta en
         * `.gitignore`) y el proyecto Vite esta en `Glory/assets/react`. Se
         * detecta cual existe en vez de asumir la raiz. */
        let react_dir = resolver_directorio_react(ssh, container_id, &theme_dir).await;
        Self {
            ssh,
            container_id,
            stack_uuid,
            glory_config,
            glory_branch,
            library_branch,
            theme_name,
            skip_react,
            force,
            php_config,
            smtp_config,
            disable_wp_cron,
            composer_lock: format!("{theme_dir}/composer.lock"),
            npm_lock: format!("{react_dir}/package-lock.json"),
            theme_dir,
            glory_dir,
            react_dir,
        }
    }
}

/// Directorio con el `package.json` que compila el front (raiz del tema o `Glory/assets/react`).
async fn resolver_directorio_react(ssh: &SshClient, container_id: &str, theme_dir: &str) -> String {
    let comando = format!(
        "if [ -f {theme_dir}/package.json ]; then echo raiz; \
         elif [ -f {theme_dir}/Glory/assets/react/package.json ]; then echo glory; \
         else echo raiz; fi"
    );
    match docker::docker_exec(ssh, container_id, &comando).await {
        Ok(r) if r.stdout.trim() == "glory" => format!("{theme_dir}/Glory/assets/react"),
        _ => theme_dir.to_string(),
    }
}

/// Nombre del tema que WordPress esta sirviendo de verdad.
/* [CM-DEPLOY-TEMA-ACTIVO] `themeName` de settings.json es una suposicion: en
 * guillermo apuntaba a `glorytemplate` (directorio vacio que WP no carga)
 * mientras el tema activo era `glory`. Desplegar a ciegas dejaba el sitio sin
 * el cambio y el build fallaba por partida doble. La opcion `stylesheet` de
 * WordPress es la unica fuente de verdad; si no se puede leer (WP sin
 * instalar, PHP caido) se cae al nombre configurado. */
pub async fn resolver_tema_activo(
    ssh: &SshClient,
    container_id: &str,
    configurado: &str,
) -> String {
    let option =
        match crate::services::site_manager::get_wordpress_option(ssh, container_id, "stylesheet")
            .await
        {
            Ok(nombre) => nombre,
            Err(e) => {
                tracing::warn!(
                    "No se pudo leer el tema activo de WordPress ({e}); se usa '{configurado}'"
                );
                return configurado.to_string();
            }
        };
    if option.is_empty() {
        return configurado.to_string();
    }
    /* Solo se acepta si el directorio existe: un `stylesheet` colgando de un
     * tema borrado dejaria el pull y el build sin destino. */
    let existe = docker::docker_exec(
        ssh,
        container_id,
        &format!("test -d /var/www/html/wp-content/themes/{option} && echo ok"),
    )
    .await
    .map(|r| r.stdout.trim() == "ok")
    .unwrap_or(false);
    if !existe {
        tracing::warn!(
            "WordPress declara el tema '{option}', pero su directorio no existe; se usa '{configurado}'"
        );
        return configurado.to_string();
    }
    if option != configurado {
        tracing::warn!(
            "El tema activo en WordPress es '{option}', no '{configurado}' (settings.json); se despliega al activo"
        );
    }
    option
}

/* [119A-6] Entrada pública de `update_glory_theme`: agrupa sus 12 parámetros.
 * Todos los campos son Copy, así que el ctx interno los copia sin mover. */
pub struct ParamsActualizacionTema<'a> {
    pub ssh: &'a SshClient,
    pub container_id: &'a str,
    pub stack_uuid: &'a str,
    pub glory_config: &'a GloryConfig,
    pub glory_branch: &'a str,
    pub library_branch: &'a str,
    pub theme_name: &'a str,
    pub skip_react: bool,
    pub force: bool,
    pub php_config: Option<&'a PhpConfig>,
    pub smtp_config: Option<&'a SmtpConfig>,
    pub disable_wp_cron: bool,
}

pub use update::update_glory_theme;
/// Codifica un string en base64 (sin dependencia externa — usa solo std).
fn base64_encode(input: &str) -> String {
    use std::fmt::Write;
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        let n = (b0 << 16) | (b1 << 8) | b2;
        let _ = write!(
            out,
            "{}{}{}{}",
            TABLE[(n >> 18) & 0x3F] as char,
            TABLE[(n >> 12) & 0x3F] as char,
            if chunk.len() > 1 {
                TABLE[(n >> 6) & 0x3F] as char
            } else {
                '='
            },
            if chunk.len() > 2 {
                TABLE[n & 0x3F] as char
            } else {
                '='
            },
        );
    }
    out
}

mod fases;
mod install;
mod update;

pub use install::install_glory_theme;
