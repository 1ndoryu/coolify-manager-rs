/* Motor pier-compose (PR-010): plantillas del release y script remoto.
 *
 * El script remoto es determinista y hace blue-green: levanta el release nuevo
 * en un puerto libre, espera el healthcheck HTTP, valida y recarga Caddy,
 * cambia `current` con symlink atomico y recien entonces detiene el release
 * anterior. Si el healthcheck o Caddy fallan, revierte sin tocar el activo.
 */

use super::tipos::{ComposeDeployOutput, ComposeDeploySpec};
use super::validacion::formatear_env_valor;

use base64::Engine;

/// Marca que el script sustituye por el puerto azul/verde asignado.
pub const MARCA_PUERTO: &str = "__PIER_PORT__";

/// Escapa un dato para incrustarlo como literal en bash.
pub fn sh_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn b64(value: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(value)
}

/// Compose del release: imagen fijada, env_file 0600, puerto local y healthcheck.
pub fn build_compose_yaml(spec: &ComposeDeploySpec, release_id: &str) -> String {
    let volumenes = match &spec.data_mount {
        Some(mount) => format!(
            "    volumes:\n      - {}:{mount}\n",
            super::validacion::data_dir(spec)
        ),
        None => String::new(),
    };
    let etiqueta_tenant = match &spec.tenant {
        Some(tenant) => format!("      pier.tenant: \"{tenant}\"\n"),
        None => String::new(),
    };
    let redes = match &spec.tenant {
        Some(tenant) => format!(
            "networks:\n  default:\n    name: pier-t-{tenant}\n    external: true\n"
        ),
        None => String::new(),
    };
    format!(
        "services:\n  app:\n    image: {image}\n    restart: unless-stopped\n    env_file:\n      - .env\n    ports:\n      - '127.0.0.1:{MARCA_PUERTO}:{port}'\n{volumenes}    healthcheck:\n      test: [\"CMD-SHELL\", \"wget -q -O /dev/null http://127.0.0.1:{port}{path} || curl -fsS -o /dev/null http://127.0.0.1:{port}{path} || exit 1\"]\n      interval: 5s\n      timeout: 3s\n      retries: 5\n      start_period: 5s\n    labels:\n      pier.site: \"{site}\"\n      pier.release: \"{release}\"\n{etiqueta_tenant}{redes}",
        image = spec.image,
        port = spec.container_port,
        path = spec.health_path,
        site = spec.site,
        release = release_id,
    )
}

/// Contenido de `.env` (se escribe con modo 0600 en el host).
pub fn build_env_file(spec: &ComposeDeploySpec) -> String {
    let lineas: Vec<String> = spec
        .env
        .iter()
        .map(|(clave, valor)| format!("{clave}={}", formatear_env_valor(valor)))
        .collect();
    if lineas.is_empty() {
        String::new()
    } else {
        format!("{}\n", lineas.join("\n"))
    }
}

/// Metadata del release (puerto real sustituido por el script).
pub fn build_release_env(spec: &ComposeDeploySpec, release_id: &str) -> String {
    format!(
        "PIER_RELEASE_ID={release_id}\nPIER_RELEASE_PORT={MARCA_PUERTO}\nPIER_RELEASE_IMAGE={image}\nPIER_RELEASE_FQDN={fqdn}\nPIER_RELEASE_CONTAINER_PORT={port}\nPIER_RELEASE_HEALTH_PATH={path}\n",
        image = spec.image,
        fqdn = spec.fqdn,
        port = spec.container_port,
        path = spec.health_path,
    )
}

/// Bloque de Caddy para el dominio (TLS automatico via ACME de Caddy).
pub fn build_caddy_site(fqdn: &str) -> String {
    format!(
        "{fqdn} {{\n    encode zstd gzip\n    reverse_proxy 127.0.0.1:{MARCA_PUERTO}\n    header {{\n        X-Content-Type-Options nosniff\n        X-Frame-Options SAMEORIGIN\n        Referrer-Policy strict-origin-when-cross-origin\n    }}\n}}\n"
    )
}

fn lineas_cabecera(spec: &ComposeDeploySpec, release_id: &str) -> Vec<String> {
    let mut lineas = vec![
        "set -euo pipefail".to_string(),
        format!("site={}", sh_quote(&spec.site)),
        format!("fqdn={}", sh_quote(&spec.fqdn)),
        format!("release_id={}", sh_quote(release_id)),
        format!("image={}", sh_quote(&spec.image)),
        format!(
            "container_port={}",
            sh_quote(&spec.container_port.to_string())
        ),
        format!("health_path={}", sh_quote(&spec.health_path)),
        "root=\"${PIER_ROOT:-}\"".to_string(),
        "health_retries=\"${PIER_HEALTH_RETRIES:-30}\"".to_string(),
        "health_interval=\"${PIER_HEALTH_INTERVAL:-1}\"".to_string(),
    ];
    match &spec.tenant {
        Some(tenant) => lineas.extend([
            format!("tenant={}", sh_quote(tenant)),
            "umask 027".to_string(),
            "tenant_root=\"$root/srv/tenants/$tenant\"".to_string(),
            "site_root=\"$tenant_root/sites/$site\"".to_string(),
            "data_dir=\"$tenant_root/data/$site\"".to_string(),
        ]),
        None => lineas.extend([
            "site_root=\"$root/srv/hosting/$site\"".to_string(),
            "data_dir=\"$site_root/data\"".to_string(),
        ]),
    }
    lineas.extend([
        "release_dir=\"$site_root/releases/$release_id\"".to_string(),
        "current_link=\"$site_root/current\"".to_string(),
        "caddy_available=\"$root/etc/caddy/sites-available/$site.caddy\"".to_string(),
        "caddy_enabled=\"$root/etc/caddy/sites-enabled/$site.caddy\"".to_string(),
        "caddy_config=\"$root/etc/caddy/Caddyfile\"".to_string(),
        "compose() {".to_string(),
        "  if docker compose version >/dev/null 2>&1; then".to_string(),
        "    docker compose \"$@\"".to_string(),
        "  elif command -v docker-compose >/dev/null 2>&1; then".to_string(),
        "    docker-compose \"$@\"".to_string(),
        "  else".to_string(),
        "    echo \"docker compose no esta disponible\" >&2".to_string(),
        "    exit 1".to_string(),
        "  fi".to_string(),
        "}".to_string(),
        "emitir() { printf '%s=%s\\n' \"$1\" \"$2\"; }".to_string(),
        "mkdir -p \"$release_dir\" \"$data_dir\" \"$root/etc/caddy/sites-available\" \"$root/etc/caddy/sites-enabled\"".to_string(),
    ]);
    lineas
}

fn lineas_idempotencia() -> Vec<String> {
    vec![
        "if [ -L \"$current_link\" ] && [ -f \"$release_dir/release.env\" ]; then".to_string(),
        "  current_dir=\"$(readlink -f \"$current_link\")\"".to_string(),
        "  if [ \"$current_dir\" = \"$(readlink -f \"$release_dir\")\" ]; then".to_string(),
        "    current_port=\"$(sed -n 's/^PIER_RELEASE_PORT=//p' \"$release_dir/release.env\" | head -1)\"".to_string(),
        "    if [ -n \"$current_port\" ] && curl -fsS -o /dev/null \"http://127.0.0.1:$current_port$health_path\" >/dev/null 2>&1; then".to_string(),
        "      emitir DEPLOY_STATUS unchanged".to_string(),
        "      emitir RELEASE_ID \"$release_id\"".to_string(),
        "      emitir HEALTH ok".to_string(),
        "      emitir ROLLED_BACK 0".to_string(),
        "      emitir PORT \"$current_port\"".to_string(),
        "      exit 0".to_string(),
        "    fi".to_string(),
        "  fi".to_string(),
        "fi".to_string(),
    ]
}

fn lineas_puerto() -> Vec<String> {
    vec![
        "port=\"\"".to_string(),
        "for candidate in $(seq 21000 23999); do".to_string(),
        "  if ! ss -ltn 2>/dev/null | awk '{print $4}' | grep -E \"(^|:)${candidate}$\" >/dev/null 2>&1; then".to_string(),
        "    port=\"$candidate\"".to_string(),
        "    break".to_string(),
        "  fi".to_string(),
        "done".to_string(),
        "if [ -z \"$port\" ]; then".to_string(),
        "  emitir DEPLOY_STATUS failed".to_string(),
        "  emitir REASON sin_puerto".to_string(),
        "  emitir RELEASE_ID \"$release_id\"".to_string(),
        "  emitir ROLLED_BACK 1".to_string(),
        "  exit 0".to_string(),
        "fi".to_string(),
    ]
}

fn lineas_escritura(spec: &ComposeDeploySpec, release_id: &str) -> Vec<String> {
    let compose = build_compose_yaml(spec, release_id);
    let env = build_env_file(spec);
    let release_env = build_release_env(spec, release_id);
    let caddy = build_caddy_site(&spec.fqdn);
    vec![
        "previous=\"\"".to_string(),
        "if [ -L \"$current_link\" ]; then".to_string(),
        "  previous=\"$(basename \"$(readlink -f \"$current_link\")\")\"".to_string(),
        "fi".to_string(),
        "caddy_backup=\"$release_dir/caddy.prev\"".to_string(),
        "if [ -f \"$caddy_available\" ]; then".to_string(),
        "  cp \"$caddy_available\" \"$caddy_backup\"".to_string(),
        "else".to_string(),
        "  rm -f \"$caddy_backup\"".to_string(),
        "fi".to_string(),
        format!(
            "printf '%s' {} | base64 -d | sed \"s/{MARCA_PUERTO}/$port/g; s#/srv/#$root/srv/#g\" > \"$release_dir/compose.yml\"",
            sh_quote(&b64(&compose))
        ),
        format!(
            "printf '%s' {} | base64 -d > \"$release_dir/.env\"",
            sh_quote(&b64(&env))
        ),
        "chmod 600 \"$release_dir/.env\"".to_string(),
        format!(
            "printf '%s' {} | base64 -d | sed \"s/{MARCA_PUERTO}/$port/g\" > \"$release_dir/release.env\"",
            sh_quote(&b64(&release_env))
        ),
        "chmod 600 \"$release_dir/release.env\"".to_string(),
        format!(
            "printf '%s' {} | base64 -d | sed \"s/{MARCA_PUERTO}/$port/g\" > \"$caddy_available.new\"",
            sh_quote(&b64(&caddy))
        ),
    ]
}

/// Lineas de arranque + healthcheck HTTP con reintentos (`arrancar`/`detener` son del runtime).
pub(crate) fn lineas_arranque_http(
    arrancar: &str,
    reason_arranque: &str,
    detener: &str,
) -> Vec<String> {
    vec![
        format!("if ! {arrancar} >/dev/null 2>&1; then"),
        "  emitir DEPLOY_STATUS failed".to_string(),
        format!("  emitir REASON {reason_arranque}"),
        "  emitir RELEASE_ID \"$release_id\"".to_string(),
        "  emitir PREVIOUS_RELEASE \"$previous\"".to_string(),
        "  emitir ROLLED_BACK 1".to_string(),
        "  exit 0".to_string(),
        "fi".to_string(),
        "healthy=0".to_string(),
        "for attempt in $(seq 1 \"$health_retries\"); do".to_string(),
        "  if curl -fsS -o /dev/null \"http://127.0.0.1:$port$health_path\" >/dev/null 2>&1; then".to_string(),
        "    healthy=1".to_string(),
        "    break".to_string(),
        "  fi".to_string(),
        "  sleep \"$health_interval\"".to_string(),
        "done".to_string(),
        "if [ \"$healthy\" != \"1\" ]; then".to_string(),
        format!("  {detener} >/dev/null 2>&1 || true"),
        "  emitir DEPLOY_STATUS failed".to_string(),
        "  emitir REASON healthcheck".to_string(),
        "  emitir HEALTH failed".to_string(),
        "  emitir RELEASE_ID \"$release_id\"".to_string(),
        "  emitir PREVIOUS_RELEASE \"$previous\"".to_string(),
        "  emitir ROLLED_BACK 1".to_string(),
        "  exit 0".to_string(),
        "fi".to_string(),
    ]
}

/// Lineas del proxy Caddy: swap + validate + reload con rollback (`detener` revierte el release).
pub(crate) fn lineas_caddy_con(detener: &str) -> Vec<String> {
    vec![
        "mv -f \"$caddy_available.new\" \"$caddy_available\"".to_string(),
        "ln -sfn \"$caddy_available\" \"$caddy_enabled\"".to_string(),
        "if ! caddy validate --config \"$caddy_config\" >/dev/null 2>&1; then".to_string(),
        "  if [ -f \"$caddy_backup\" ]; then cp \"$caddy_backup\" \"$caddy_available\"; else rm -f \"$caddy_available\" \"$caddy_enabled\"; fi".to_string(),
        format!("  {detener} >/dev/null 2>&1 || true"),
        "  emitir DEPLOY_STATUS failed".to_string(),
        "  emitir REASON caddy_validate".to_string(),
        "  emitir RELEASE_ID \"$release_id\"".to_string(),
        "  emitir PREVIOUS_RELEASE \"$previous\"".to_string(),
        "  emitir ROLLED_BACK 1".to_string(),
        "  exit 0".to_string(),
        "fi".to_string(),
        "if ! (systemctl reload caddy >/dev/null 2>&1 || caddy reload --config \"$caddy_config\" >/dev/null 2>&1); then".to_string(),
        "  if [ -f \"$caddy_backup\" ]; then cp \"$caddy_backup\" \"$caddy_available\"; else rm -f \"$caddy_available\" \"$caddy_enabled\"; fi".to_string(),
        format!("  {detener} >/dev/null 2>&1 || true"),
        "  emitir DEPLOY_STATUS failed".to_string(),
        "  emitir REASON caddy_reload".to_string(),
        "  emitir RELEASE_ID \"$release_id\"".to_string(),
        "  emitir PREVIOUS_RELEASE \"$previous\"".to_string(),
        "  emitir ROLLED_BACK 1".to_string(),
        "  exit 0".to_string(),
        "fi".to_string(),
    ]
}

fn lineas_arranque() -> Vec<String> {
    lineas_arranque_http(
        "compose -p \"${site}-${release_id}\" -f \"$release_dir/compose.yml\" up -d",
        "compose_up",
        "compose -p \"${site}-${release_id}\" -f \"$release_dir/compose.yml\" down",
    )
}

fn lineas_caddy() -> Vec<String> {
    lineas_caddy_con("compose -p \"${site}-${release_id}\" -f \"$release_dir/compose.yml\" down")
}

fn lineas_cierre() -> Vec<String> {
    vec![
        "ln -sfn \"$release_dir\" \"$current_link.tmp\"".to_string(),
        "mv -Tf \"$current_link.tmp\" \"$current_link\"".to_string(),
        "if [ -n \"$previous\" ] && [ \"$previous\" != \"$release_id\" ]; then".to_string(),
        "  previous_dir=\"$site_root/releases/$previous\"".to_string(),
        "  if [ -f \"$previous_dir/compose.yml\" ]; then".to_string(),
        "    compose -p \"${site}-${previous}\" -f \"$previous_dir/compose.yml\" down >/dev/null 2>&1 || true".to_string(),
        "  fi".to_string(),
        "fi".to_string(),
        "emitir DEPLOY_STATUS deployed".to_string(),
        "emitir RELEASE_ID \"$release_id\"".to_string(),
        "emitir PREVIOUS_RELEASE \"$previous\"".to_string(),
        "emitir HEALTH ok".to_string(),
        "emitir ROLLED_BACK 0".to_string(),
        "emitir PORT \"$port\"".to_string(),
        "emitir FQDN \"$fqdn\"".to_string(),
        "emitir IMAGE \"$image\"".to_string(),
    ]
}

/// Script bash completo que ejecuta el deploy blue-green en el host remoto.
pub fn build_deploy_script(spec: &ComposeDeploySpec, release_id: &str) -> String {
    let mut lineas = lineas_cabecera(spec, release_id);
    lineas.extend(lineas_idempotencia());
    lineas.extend(lineas_puerto());
    lineas.extend(lineas_escritura(spec, release_id));
    lineas.extend(lineas_arranque());
    lineas.extend(lineas_caddy());
    lineas.extend(lineas_cierre());
    format!("{}\n", lineas.join("\n"))
}

/// Parsea las lineas `CLAVE=valor` que emite el script remoto.
pub fn parse_deploy_output(raw: &str) -> ComposeDeployOutput {
    let mut salida = ComposeDeployOutput::default();
    for linea in raw.lines() {
        let Some((clave, valor)) = linea.trim().split_once('=') else {
            continue;
        };
        let valor = valor.trim();
        match clave {
            "DEPLOY_STATUS" => salida.status = valor.to_string(),
            "RELEASE_ID" => salida.release_id = valor.to_string(),
            "PREVIOUS_RELEASE" => {
                salida.previous_release = (!valor.is_empty()).then(|| valor.to_string());
            }
            "HEALTH" => salida.health = valor.to_string(),
            "ROLLED_BACK" => salida.rolled_back = valor == "1",
            "PORT" => salida.port = valor.parse::<u16>().ok(),
            "REASON" => salida.reason = (!valor.is_empty()).then(|| valor.to_string()),
            _ => {}
        }
    }
    salida
}
