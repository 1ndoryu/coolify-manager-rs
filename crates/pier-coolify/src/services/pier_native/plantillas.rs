/* Motor pier-native (PR-011): plantillas del release y script remoto.
 *
 * El script remoto es determinista y hace blue-green sobre systemd: mueve el
 * artefacto ya subido al release inmutable, crea el usuario aislado, instala
 * la unidad plantilla endurecida `pier-<site>@.service`, arranca la instancia
 * nueva en un puerto libre, espera el healthcheck HTTP, valida y recarga
 * Caddy, cambia `current` con symlink atomico y recien entonces detiene la
 * instancia anterior. Si el arranque, el healthcheck o Caddy fallan, revierte
 * sin tocar el release activo.
 */

use super::tipos::NativeDeploySpec;
use crate::services::pier_compose::plantillas::{build_caddy_site, sh_quote, MARCA_PUERTO};
use crate::services::pier_compose::validacion::formatear_env_valor;

use base64::Engine;

fn b64(value: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(value)
}

/// `.env` del release: variables del usuario y `PORT` asignado por el motor al final.
pub fn build_env_file(spec: &NativeDeploySpec) -> String {
    let mut lineas: Vec<String> = spec
        .env
        .iter()
        .map(|(clave, valor)| format!("{clave}={}", formatear_env_valor(valor)))
        .collect();
    lineas.push(format!("PORT={MARCA_PUERTO}"));
    format!("{}\n", lineas.join("\n"))
}

/// Metadata del release (puerto real sustituido por el script).
pub fn build_release_env(spec: &NativeDeploySpec, release_id: &str) -> String {
    format!(
        "PIER_RELEASE_ID={release_id}\nPIER_RELEASE_PORT={MARCA_PUERTO}\nPIER_RELEASE_FQDN={fqdn}\nPIER_RELEASE_BINARY={binary}\nPIER_RELEASE_SHA256={sha}\nPIER_RELEASE_HEALTH_PATH={path}\n",
        fqdn = spec.fqdn,
        binary = spec.binary,
        sha = spec.artifact_sha256,
        path = spec.health_path,
    )
}

/// Unidad systemd plantilla `pier-<site>@.service`: una instancia por release, endurecida.
pub fn build_unit_template(spec: &NativeDeploySpec) -> String {
    let site = &spec.site;
    format!(
        "[Unit]\nDescription=Pier native {site} (%i)\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nType=simple\nUser=pier-{site}\nGroup=pier-{site}\nWorkingDirectory=/srv/native/{site}/releases/%i\nEnvironmentFile=/srv/native/{site}/releases/%i/.env\nExecStart=/srv/native/{site}/releases/%i/{binary}\nRestart=on-failure\nRestartSec=2\nNoNewPrivileges=true\nPrivateTmp=true\nPrivateDevices=true\nProtectSystem=strict\nProtectHome=true\nProtectKernelTunables=true\nProtectKernelModules=true\nProtectControlGroups=true\nRestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX\nRestrictNamespaces=true\nLockPersonality=true\nCapabilityBoundingSet=\nAmbientCapabilities=\nSystemCallArchitectures=native\nUMask=0077\nReadWritePaths=/srv/native/{site}/data\nLimitNOFILE=65536\n\n[Install]\nWantedBy=multi-user.target\n",
        binary = spec.binary,
    )
}

fn lineas_cabecera(spec: &NativeDeploySpec, release_id: &str) -> Vec<String> {
    vec![
        "set -euo pipefail".to_string(),
        format!("site={}", sh_quote(&spec.site)),
        format!("fqdn={}", sh_quote(&spec.fqdn)),
        format!("release_id={}", sh_quote(release_id)),
        format!("binary={}", sh_quote(&spec.binary)),
        format!("artifact_sha256={}", sh_quote(&spec.artifact_sha256)),
        format!("health_path={}", sh_quote(&spec.health_path)),
        "root=\"${PIER_ROOT:-}\"".to_string(),
        "health_retries=\"${PIER_HEALTH_RETRIES:-30}\"".to_string(),
        "health_interval=\"${PIER_HEALTH_INTERVAL:-1}\"".to_string(),
        "site_root=\"$root/srv/native/$site\"".to_string(),
        "release_dir=\"$site_root/releases/$release_id\"".to_string(),
        "current_link=\"$site_root/current\"".to_string(),
        "data_dir=\"$site_root/data\"".to_string(),
        "incoming=\"$site_root/incoming/$release_id\"".to_string(),
        "user=\"pier-$site\"".to_string(),
        "instance=\"pier-${site}@${release_id}.service\"".to_string(),
        "unit_dir=\"$root/etc/systemd/system\"".to_string(),
        "unit_file=\"$unit_dir/pier-${site}@.service\"".to_string(),
        "caddy_available=\"$root/etc/caddy/sites-available/$site.caddy\"".to_string(),
        "caddy_enabled=\"$root/etc/caddy/sites-enabled/$site.caddy\"".to_string(),
        "caddy_config=\"$root/etc/caddy/Caddyfile\"".to_string(),
        "emitir() { printf '%s=%s\\n' \"$1\" \"$2\"; }".to_string(),
        "mkdir -p \"$release_dir\" \"$site_root/incoming\" \"$data_dir\" \"$unit_dir\" \"$root/etc/caddy/sites-available\" \"$root/etc/caddy/sites-enabled\"".to_string(),
    ]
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

fn lineas_preparacion(spec: &NativeDeploySpec, release_id: &str) -> Vec<String> {
    let env = build_env_file(spec);
    let release_env = build_release_env(spec, release_id);
    let unit = build_unit_template(spec);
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
        "if [ ! -f \"$incoming\" ]; then".to_string(),
        "  emitir DEPLOY_STATUS failed".to_string(),
        "  emitir REASON artifact_missing".to_string(),
        "  emitir RELEASE_ID \"$release_id\"".to_string(),
        "  emitir ROLLED_BACK 1".to_string(),
        "  exit 0".to_string(),
        "fi".to_string(),
        "if ! id \"$user\" >/dev/null 2>&1; then".to_string(),
        "  if ! useradd --system --no-create-home --home-dir \"$site_root\" --shell /usr/sbin/nologin \"$user\" >/dev/null 2>&1; then".to_string(),
        "    emitir DEPLOY_STATUS failed".to_string(),
        "    emitir REASON useradd".to_string(),
        "    emitir RELEASE_ID \"$release_id\"".to_string(),
        "    emitir ROLLED_BACK 1".to_string(),
        "    exit 0".to_string(),
        "  fi".to_string(),
        "fi".to_string(),
        "if ! chown \"$user:$user\" \"$data_dir\" >/dev/null 2>&1; then".to_string(),
        "  emitir DEPLOY_STATUS failed".to_string(),
        "  emitir REASON chown".to_string(),
        "  emitir RELEASE_ID \"$release_id\"".to_string(),
        "  emitir ROLLED_BACK 1".to_string(),
        "  exit 0".to_string(),
        "fi".to_string(),
        "mv -f \"$incoming\" \"$release_dir/$binary\"".to_string(),
        "chmod 755 \"$release_dir/$binary\"".to_string(),
        format!(
            "printf '%s' {} | base64 -d | sed \"s/{MARCA_PUERTO}/$port/g\" > \"$release_dir/.env\"",
            sh_quote(&b64(&env))
        ),
        "chmod 600 \"$release_dir/.env\"".to_string(),
        format!(
            "printf '%s' {} | base64 -d | sed \"s/{MARCA_PUERTO}/$port/g\" > \"$release_dir/release.env\"",
            sh_quote(&b64(&release_env))
        ),
        "chmod 600 \"$release_dir/release.env\"".to_string(),
        format!(
            "printf '%s' {} | base64 -d | sed \"s#/srv/native/#$root/srv/native/#g\" > \"$unit_file\"",
            sh_quote(&b64(&unit))
        ),
        "chmod 644 \"$unit_file\"".to_string(),
        format!(
            "printf '%s' {} | base64 -d | sed \"s/{MARCA_PUERTO}/$port/g\" > \"$caddy_available.new\"",
            sh_quote(&b64(&caddy))
        ),
        "systemctl daemon-reload >/dev/null 2>&1 || true".to_string(),
    ]
}

fn lineas_arranque() -> Vec<String> {
    vec![
        "if ! systemctl start \"$instance\" >/dev/null 2>&1; then".to_string(),
        "  emitir DEPLOY_STATUS failed".to_string(),
        "  emitir REASON systemd_start".to_string(),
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
        "  systemctl stop \"$instance\" >/dev/null 2>&1 || true".to_string(),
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

fn lineas_caddy() -> Vec<String> {
    vec![
        "mv -f \"$caddy_available.new\" \"$caddy_available\"".to_string(),
        "ln -sfn \"$caddy_available\" \"$caddy_enabled\"".to_string(),
        "if ! caddy validate --config \"$caddy_config\" >/dev/null 2>&1; then".to_string(),
        "  if [ -f \"$caddy_backup\" ]; then cp \"$caddy_backup\" \"$caddy_available\"; else rm -f \"$caddy_available\" \"$caddy_enabled\"; fi".to_string(),
        "  systemctl stop \"$instance\" >/dev/null 2>&1 || true".to_string(),
        "  emitir DEPLOY_STATUS failed".to_string(),
        "  emitir REASON caddy_validate".to_string(),
        "  emitir RELEASE_ID \"$release_id\"".to_string(),
        "  emitir PREVIOUS_RELEASE \"$previous\"".to_string(),
        "  emitir ROLLED_BACK 1".to_string(),
        "  exit 0".to_string(),
        "fi".to_string(),
        "if ! (systemctl reload caddy >/dev/null 2>&1 || caddy reload --config \"$caddy_config\" >/dev/null 2>&1); then".to_string(),
        "  if [ -f \"$caddy_backup\" ]; then cp \"$caddy_backup\" \"$caddy_available\"; else rm -f \"$caddy_available\" \"$caddy_enabled\"; fi".to_string(),
        "  systemctl stop \"$instance\" >/dev/null 2>&1 || true".to_string(),
        "  emitir DEPLOY_STATUS failed".to_string(),
        "  emitir REASON caddy_reload".to_string(),
        "  emitir RELEASE_ID \"$release_id\"".to_string(),
        "  emitir PREVIOUS_RELEASE \"$previous\"".to_string(),
        "  emitir ROLLED_BACK 1".to_string(),
        "  exit 0".to_string(),
        "fi".to_string(),
    ]
}

fn lineas_cierre() -> Vec<String> {
    vec![
        "ln -sfn \"$release_dir\" \"$current_link.tmp\"".to_string(),
        "mv -Tf \"$current_link.tmp\" \"$current_link\"".to_string(),
        "systemctl enable \"$instance\" >/dev/null 2>&1 || true".to_string(),
        "if [ -n \"$previous\" ] && [ \"$previous\" != \"$release_id\" ]; then".to_string(),
        "  previous_instance=\"pier-${site}@${previous}.service\"".to_string(),
        "  systemctl disable \"$previous_instance\" >/dev/null 2>&1 || true".to_string(),
        "  systemctl stop \"$previous_instance\" >/dev/null 2>&1 || true".to_string(),
        "fi".to_string(),
        "emitir DEPLOY_STATUS deployed".to_string(),
        "emitir RELEASE_ID \"$release_id\"".to_string(),
        "emitir PREVIOUS_RELEASE \"$previous\"".to_string(),
        "emitir HEALTH ok".to_string(),
        "emitir ROLLED_BACK 0".to_string(),
        "emitir PORT \"$port\"".to_string(),
        "emitir FQDN \"$fqdn\"".to_string(),
        "emitir BINARY \"$binary\"".to_string(),
        "emitir SHA256 \"$artifact_sha256\"".to_string(),
    ]
}

/// Script bash completo que ejecuta el deploy blue-green nativo en el host remoto.
pub fn build_deploy_script(spec: &NativeDeploySpec, release_id: &str) -> String {
    let mut lineas = lineas_cabecera(spec, release_id);
    lineas.extend(lineas_idempotencia());
    lineas.extend(lineas_puerto());
    lineas.extend(lineas_preparacion(spec, release_id));
    lineas.extend(lineas_arranque());
    lineas.extend(lineas_caddy());
    lineas.extend(lineas_cierre());
    format!("{}\n", lineas.join("\n"))
}
