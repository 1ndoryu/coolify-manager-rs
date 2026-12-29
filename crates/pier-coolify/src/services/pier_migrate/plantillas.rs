/* Motor pier-migrate (PR-012): script remoto de la migracion.
 *
 * El script es determinista y envuelve al motor del runtime destino: primero
 * inspecciona el origen y verifica el entorno, copia los datos de forma
 * consistente, ejecuta el deploy destino embebido (blue-green con health y
 * Caddy), comprueba que origen y destino responden en paralelo, corta DNS y
 * detiene el origen. Cualquier fallo despues de arrancar el destino revierte
 * con `revertir_destino` y deja el origen sirviendo.
 */

use super::tipos::{DestinoSpec, MigrateSpec, RuntimeDestino, RuntimeOrigen};
use crate::services::pier_compose::plantillas::sh_quote;
use crate::services::pier_native::build_deploy_script as native_deploy_script;

/// Delimitador del heredoc que embebe el deploy destino en el script.
pub const DELIMITADOR_DEPLOY: &str = "PIER_DEPLOY_FIN";

fn lineas_cabecera(spec: &MigrateSpec, release_id: &str) -> Vec<String> {
    let source = spec.source.clone().unwrap_or_default();
    let dns = spec.dns_ip.clone().unwrap_or_default();
    let claves = spec
        .env()
        .iter()
        .map(|(clave, _)| clave.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let mut lineas = vec![
        "set -euo pipefail".to_string(),
        format!("site={}", sh_quote(spec.site())),
        format!("fqdn={}", sh_quote(spec.fqdn())),
        format!("origen={}", sh_quote(spec.origen.as_str())),
        format!("destino={}", sh_quote(spec.destino.as_str())),
        format!("source_ref={}", sh_quote(&source)),
        format!("release_id={}", sh_quote(release_id)),
        format!("health_path={}", sh_quote(spec.health_path())),
        format!("dns_ip={}", sh_quote(&dns)),
        format!("dest_env_keys={}", sh_quote(&claves)),
        "root=\"${PIER_ROOT:-}\"".to_string(),
        "health_retries=\"${PIER_HEALTH_RETRIES:-30}\"".to_string(),
        "health_interval=\"${PIER_HEALTH_INTERVAL:-1}\"".to_string(),
        "work=\"$root/var/lib/pier/migrate/$site\"".to_string(),
        "emitir() { printf '%s=%s\\n' \"$1\" \"$2\"; }".to_string(),
        "hash_arbol() { ( cd \"$1\" && find . -type f -print0 | sort -z | xargs -0 -r sha256sum | sha256sum | awk '{print $1}' ); }".to_string(),
        "mkdir -p \"$work\"".to_string(),
        "if [ \"$destino\" = \"compose\" ]; then".to_string(),
        "  site_root=\"$root/srv/hosting/$site\"".to_string(),
        "  compose() {".to_string(),
        "    if docker compose version >/dev/null 2>&1; then docker compose \"$@\";".to_string(),
        "    elif command -v docker-compose >/dev/null 2>&1; then docker-compose \"$@\";".to_string(),
        "    else echo \"docker compose no esta disponible\" >&2; exit 1; fi".to_string(),
        "  }".to_string(),
        "else".to_string(),
        "  site_root=\"$root/srv/native/$site\"".to_string(),
        "fi".to_string(),
        "data_dir=\"$site_root/data\"".to_string(),
        "current_link=\"$site_root/current\"".to_string(),
        "dest_release_dir=\"$site_root/releases/$release_id\"".to_string(),
        "caddy_available=\"$root/etc/caddy/sites-available/$site.caddy\"".to_string(),
        "caddy_enabled=\"$root/etc/caddy/sites-enabled/$site.caddy\"".to_string(),
        "caddy_config=\"$root/etc/caddy/Caddyfile\"".to_string(),
    ];
    lineas.extend(lineas_revertir());
    lineas
}

fn lineas_revertir() -> Vec<String> {
    vec![
        "revertir_destino() {".to_string(),
        "  if [ \"$destino\" = \"compose\" ]; then".to_string(),
        "    if [ -f \"$dest_release_dir/compose.yml\" ]; then compose -p \"${site}-${release_id}\" -f \"$dest_release_dir/compose.yml\" down >/dev/null 2>&1 || true; fi".to_string(),
        "  else".to_string(),
        "    systemctl disable \"pier-${site}@${release_id}.service\" >/dev/null 2>&1 || true".to_string(),
        "    systemctl stop \"pier-${site}@${release_id}.service\" >/dev/null 2>&1 || true".to_string(),
        "  fi".to_string(),
        "  if [ -f \"$dest_release_dir/caddy.prev\" ]; then".to_string(),
        "    cp \"$dest_release_dir/caddy.prev\" \"$caddy_available\"".to_string(),
        "    ln -sfn \"$caddy_available\" \"$caddy_enabled\"".to_string(),
        "  else".to_string(),
        "    rm -f \"$caddy_available\" \"$caddy_enabled\"".to_string(),
        "  fi".to_string(),
        "  if [ -n \"$dest_prev\" ] && [ \"$dest_prev\" != \"$release_id\" ]; then".to_string(),
        "    ln -sfn \"$site_root/releases/$dest_prev\" \"$current_link.tmp\"".to_string(),
        "    mv -Tf \"$current_link.tmp\" \"$current_link\"".to_string(),
        "    if [ \"$destino\" = \"compose\" ] && [ -f \"$site_root/releases/$dest_prev/compose.yml\" ]; then".to_string(),
        "      compose -p \"${site}-${dest_prev}\" -f \"$site_root/releases/$dest_prev/compose.yml\" up -d >/dev/null 2>&1 || true".to_string(),
        "    fi".to_string(),
        "    if [ \"$destino\" = \"nativo\" ]; then".to_string(),
        "      systemctl enable \"pier-${site}@${dest_prev}.service\" >/dev/null 2>&1 || true".to_string(),
        "      systemctl start \"pier-${site}@${dest_prev}.service\" >/dev/null 2>&1 || true".to_string(),
        "    fi".to_string(),
        "  else".to_string(),
        "    rm -f \"$current_link\"".to_string(),
        "  fi".to_string(),
        "  ( systemctl reload caddy >/dev/null 2>&1 || caddy reload --config \"$caddy_config\" >/dev/null 2>&1 ) || true".to_string(),
        "}".to_string(),
    ]
}

fn lineas_inspeccion() -> Vec<String> {
    vec![
        "src_running=\"\"".to_string(),
        "src_port=\"\"".to_string(),
        "src_image=\"\"".to_string(),
        "src_data=\"\"".to_string(),
        "src_env_keys=\"\"".to_string(),
        "src_release=\"\"".to_string(),
        "if [ \"$origen\" = \"nativo\" ]; then".to_string(),
        "  native_root=\"$root/srv/native/$site\"".to_string(),
        "  if [ ! -L \"$native_root/current\" ] || [ ! -f \"$native_root/current/release.env\" ]; then".to_string(),
        "    emitir MIGRATE_STATUS failed; emitir REASON source_ausente; emitir ROLLED_BACK 0; exit 0".to_string(),
        "  fi".to_string(),
        "  src_dir=\"$(readlink -f \"$native_root/current\")\"".to_string(),
        "  src_release=\"$(basename \"$src_dir\")\"".to_string(),
        "  src_port=\"$(sed -n 's/^PIER_RELEASE_PORT=//p' \"$src_dir/release.env\" | head -1)\"".to_string(),
        "  src_image=\"$(sed -n 's/^PIER_RELEASE_BINARY=//p' \"$src_dir/release.env\" | head -1)\"".to_string(),
        "  src_env_keys=\"$(sed -n 's/^\\([A-Za-z_][A-Za-z0-9_]*\\)=.*/\\1/p' \"$src_dir/.env\" 2>/dev/null | grep -vx 'PORT' | sort -u | tr '\\n' ' ')\"".to_string(),
        "  src_data=\"$native_root/data\"".to_string(),
        "  src_running=\"true\"".to_string(),
        "  if [ -z \"$src_port\" ] || ! curl -fsS -o /dev/null \"http://127.0.0.1:$src_port$health_path\" >/dev/null 2>&1; then".to_string(),
        "    src_running=\"false\"".to_string(),
        "  fi".to_string(),
        "else".to_string(),
        "  if ! docker inspect -f '{{.State.Running}}' \"$source_ref\" >/dev/null 2>&1; then".to_string(),
        "    emitir MIGRATE_STATUS failed; emitir REASON source_ausente; emitir ROLLED_BACK 0; exit 0".to_string(),
        "  fi".to_string(),
        "  tpl_puertos='{{range $p, $conf := .NetworkSettings.Ports}}{{range $conf}}{{println $p \"|\" .HostPort}}{{end}}{{end}}'".to_string(),
        "  tpl_montajes='{{range .Mounts}}{{println .Type \"|\" .Source \"|\" .Destination}}{{end}}'".to_string(),
        "  src_running=\"$(docker inspect -f '{{.State.Running}}' \"$source_ref\" 2>/dev/null || echo false)\"".to_string(),
        "  src_image=\"$(docker inspect -f '{{.Config.Image}}' \"$source_ref\" 2>/dev/null || true)\"".to_string(),
        "  src_env_keys=\"$(docker inspect -f '{{range .Config.Env}}{{println .}}{{end}}' \"$source_ref\" 2>/dev/null | sed -n 's/^\\([A-Za-z_][A-Za-z0-9_]*\\)=.*/\\1/p' | grep -vx 'PORT' | sort -u | tr '\\n' ' ')\"".to_string(),
        "  src_port=\"$(docker inspect -f \"$tpl_puertos\" \"$source_ref\" 2>/dev/null | awk -F'|' '$1==\"80/tcp\" {print $2; exit}')\"".to_string(),
        "  if [ -z \"$src_port\" ]; then".to_string(),
        "    src_port=\"$(docker inspect -f \"$tpl_puertos\" \"$source_ref\" 2>/dev/null | awk -F'|' 'NF==2 && $2!=\"\" {print $2; exit}')\"".to_string(),
        "  fi".to_string(),
        "  src_data=\"$(docker inspect -f \"$tpl_montajes\" \"$source_ref\" 2>/dev/null | awk -F'|' '$3==\"/data\" {print $2; exit}')\"".to_string(),
        "  if [ -z \"$src_data\" ]; then".to_string(),
        "    src_data=\"$(docker inspect -f \"$tpl_montajes\" \"$source_ref\" 2>/dev/null | awk -F'|' '$1==\"bind\" && $3!=\"\" {print $2; exit}')\"".to_string(),
        "  fi".to_string(),
        "  if [ \"$origen\" = \"coolify\" ]; then".to_string(),
        "    etiqueta=\"$(docker inspect -f '{{index .Config.Labels \"coolify.managed\"}}' \"$source_ref\" 2>/dev/null || true)\"".to_string(),
        "    if [ \"$etiqueta\" != \"true\" ]; then".to_string(),
        "      emitir MIGRATE_STATUS failed; emitir REASON no_coolify; emitir ROLLED_BACK 0; exit 0".to_string(),
        "    fi".to_string(),
        "  fi".to_string(),
        "fi".to_string(),
        "emitir SOURCE_RUNTIME \"$origen\"".to_string(),
        "emitir SOURCE_REFERENCE \"${source_ref:-$src_release}\"".to_string(),
        "emitir SOURCE_IMAGE \"$src_image\"".to_string(),
        "emitir SOURCE_PORT \"$src_port\"".to_string(),
        "emitir SOURCE_ENV_KEYS \"$src_env_keys\"".to_string(),
        "emitir SOURCE_RUNNING \"$src_running\"".to_string(),
    ]
}

fn lineas_env_check() -> Vec<String> {
    vec![
        "faltan=\"\"".to_string(),
        "for clave in $src_env_keys; do".to_string(),
        "  case \"$clave\" in".to_string(),
        "    PATH|HOSTNAME|HOME|PORT|LANG|PWD|TERM|SHLVL|_|TZ|GPG_KEY|*_VERSION|LC_*|NODE_*|NPM_*|YARN_*|PYTHON_*) continue ;;".to_string(),
        "  esac".to_string(),
        "  case \" $dest_env_keys \" in".to_string(),
        "    *\" $clave \"*) ;;".to_string(),
        "    *) faltan=\"$faltan $clave\" ;;".to_string(),
        "  esac".to_string(),
        "done".to_string(),
        "if [ -n \"$faltan\" ]; then".to_string(),
        "  emitir MIGRATE_STATUS failed; emitir REASON env_faltante; emitir FALTAN \"${faltan# }\"; emitir ROLLED_BACK 0; exit 0".to_string(),
        "fi".to_string(),
    ]
}

fn lineas_datos() -> Vec<String> {
    vec![
        "data_estado=\"sin_datos\"".to_string(),
        "data_db=\"archivos\"".to_string(),
        "data_hash=\"\"".to_string(),
        "if [ -n \"$src_data\" ] && [ -d \"$src_data\" ]; then".to_string(),
        "  mkdir -p \"$data_dir\"".to_string(),
        "  if [ \"$(readlink -f \"$src_data\")\" = \"$(readlink -f \"$data_dir\")\" ]; then".to_string(),
        "    data_estado=\"mismo_dir\"".to_string(),
        "    data_hash=\"$(hash_arbol \"$data_dir\")\"".to_string(),
        "  else".to_string(),
        "    tar -C \"$src_data\" --sort=name -cf \"$work/data.tar\" .".to_string(),
        "    tar -C \"$data_dir\" -xf \"$work/data.tar\"".to_string(),
        "    origen_hash=\"$(hash_arbol \"$src_data\")\"".to_string(),
        "    data_hash=\"$(hash_arbol \"$data_dir\")\"".to_string(),
        "    if [ \"$data_hash\" != \"$origen_hash\" ]; then".to_string(),
        "      emitir MIGRATE_STATUS failed; emitir REASON data_copia; emitir ROLLED_BACK 0; exit 0".to_string(),
        "    fi".to_string(),
        "    db_files=\"$(cd \"$src_data\" && ls *.sqlite *.sqlite3 *.db 2>/dev/null || true)\"".to_string(),
        "    if [ -n \"$db_files\" ] && command -v sqlite3 >/dev/null 2>&1; then".to_string(),
        "      for archivo in $db_files; do".to_string(),
        "        if ! sqlite3 \"$src_data/$archivo\" \".backup '$data_dir/$archivo'\" || [ \"$(sqlite3 \"$data_dir/$archivo\" 'PRAGMA integrity_check;' 2>/dev/null | head -1)\" != \"ok\" ]; then".to_string(),
        "          emitir MIGRATE_STATUS failed; emitir REASON data_db; emitir ROLLED_BACK 0; exit 0".to_string(),
        "        fi".to_string(),
        "      done".to_string(),
        "      data_db=\"sqlite\"".to_string(),
        "      data_hash=\"$(hash_arbol \"$data_dir\")\"".to_string(),
        "    fi".to_string(),
        "    data_estado=\"copiado\"".to_string(),
        "  fi".to_string(),
        "fi".to_string(),
        "emitir DATA_ESTADO \"$data_estado\"".to_string(),
        "emitir DATA_DB \"$data_db\"".to_string(),
        "emitir DATA_SHA256 \"$data_hash\"".to_string(),
    ]
}

fn lineas_deploy_destino(spec: &MigrateSpec, release_id: &str) -> Vec<String> {
    let embebido = match &spec.spec {
        DestinoSpec::Compose(compose) => crate::services::pier_compose::build_deploy_script(compose, release_id),
        DestinoSpec::Nativo(native) => native_deploy_script(native, release_id),
    };
    let mut lineas = vec![
        "mkdir -p \"$site_root/releases\" \"$root/etc/caddy/sites-available\" \"$root/etc/caddy/sites-enabled\"".to_string(),
        "dest_prev=\"\"".to_string(),
        "if [ -L \"$current_link\" ]; then dest_prev=\"$(basename \"$(readlink -f \"$current_link\")\")\"; fi".to_string(),
        format!("cat >\"$work/deploy.sh\" <<'{DELIMITADOR_DEPLOY}'"),
    ];
    for linea in embebido.lines() {
        lineas.push(linea.to_string());
    }
    lineas.extend([
        DELIMITADOR_DEPLOY.to_string(),
        "bash \"$work/deploy.sh\" >\"$work/deploy.out\" 2>\"$work/deploy.err\" || true".to_string(),
        "dest_status=\"$(sed -n 's/^DEPLOY_STATUS=//p' \"$work/deploy.out\" | tail -1)\"".to_string(),
        "dest_reason=\"$(sed -n 's/^REASON=//p' \"$work/deploy.out\" | tail -1)\"".to_string(),
        "dest_port=\"$(sed -n 's/^PORT=//p' \"$work/deploy.out\" | tail -1)\"".to_string(),
        "if [ \"$dest_status\" != \"deployed\" ] && [ \"$dest_status\" != \"unchanged\" ]; then".to_string(),
        "  emitir MIGRATE_STATUS failed; emitir REASON \"destino_${dest_reason:-desconocido}\"; emitir RELEASE_ID \"$release_id\"; emitir ROLLED_BACK 1; emitir SOURCE_STOPPED 0; exit 0".to_string(),
        "fi".to_string(),
        "if [ -z \"$dest_port\" ]; then dest_port=\"$(sed -n 's/^PIER_RELEASE_PORT=//p' \"$dest_release_dir/release.env\" 2>/dev/null | head -1)\"; fi".to_string(),
        "ya_migrado=0".to_string(),
        "if [ \"$dest_status\" = \"unchanged\" ]; then".to_string(),
        "  if [ \"$src_running\" != \"true\" ] || { [ \"$origen\" = \"nativo\" ] && [ \"$src_release\" = \"$release_id\" ]; }; then ya_migrado=1; fi".to_string(),
        "fi".to_string(),
        "if [ \"$ya_migrado\" = \"1\" ]; then".to_string(),
        "  emitir MIGRATE_STATUS unchanged; emitir RELEASE_ID \"$release_id\"; emitir PREVIOUS_RELEASE \"$dest_prev\"; emitir PORT \"$dest_port\"; emitir HEALTH ok; emitir PARALLEL_OK 0; emitir SOURCE_STOPPED 1; emitir DNS_CUT 0; emitir DATA_SHA256 \"$data_hash\"; emitir DATA_DB \"$data_db\"; emitir SOURCE_IMAGE \"$src_image\"; emitir SOURCE_ENV_KEYS \"$src_env_keys\"; emitir ROLLED_BACK 0; exit 0".to_string(),
        "fi".to_string(),
    ]);
    lineas
}

fn lineas_paralelo() -> Vec<String> {
    vec![
        "src_ok=\"skip\"".to_string(),
        "if [ \"$src_running\" = \"true\" ] && [ -n \"$src_port\" ] && ! { [ \"$origen\" = \"nativo\" ] && [ \"$destino\" = \"nativo\" ]; }; then".to_string(),
        "  if curl -fsS -o /dev/null \"http://127.0.0.1:$src_port$health_path\" >/dev/null 2>&1; then src_ok=\"ok\"; else src_ok=\"failed\"; fi".to_string(),
        "fi".to_string(),
        "dst_ok=\"failed\"".to_string(),
        "if curl -fsS -o /dev/null \"http://127.0.0.1:$dest_port$health_path\" >/dev/null 2>&1; then dst_ok=\"ok\"; fi".to_string(),
        "emitir PARALLEL_HEALTH \"$src_ok/$dst_ok\"".to_string(),
        "if [ \"$dst_ok\" != \"ok\" ] || [ \"$src_ok\" = \"failed\" ]; then".to_string(),
        "  revertir_destino".to_string(),
        "  emitir MIGRATE_STATUS failed; emitir REASON paralelo; emitir RELEASE_ID \"$release_id\"; emitir PARALLEL_OK 0; emitir ROLLED_BACK 1; emitir SOURCE_STOPPED 0; exit 0".to_string(),
        "fi".to_string(),
        "emitir PARALLEL_OK 1".to_string(),
    ]
}

fn lineas_corte(spec: &MigrateSpec) -> Vec<String> {
    let mut lineas = Vec::new();
    match (spec.origen, spec.destino) {
        (RuntimeOrigen::Nativo, RuntimeDestino::Compose) => lineas.extend([
            "systemctl disable \"pier-${site}@${src_release}.service\" >/dev/null 2>&1 || true".to_string(),
            "if ! systemctl stop \"pier-${site}@${src_release}.service\" >/dev/null 2>&1; then".to_string(),
            "  revertir_destino".to_string(),
            "  emitir MIGRATE_STATUS failed; emitir REASON parar_origen; emitir RELEASE_ID \"$release_id\"; emitir ROLLED_BACK 1; emitir SOURCE_STOPPED 0; exit 0".to_string(),
            "fi".to_string(),
        ]),
        (RuntimeOrigen::Nativo, RuntimeDestino::Nativo) => {
            lineas.push("# nativo -> nativo: el deploy destino ya detuvo la instancia anterior al cerrar el swap".to_string());
        }
        _ => lineas.extend([
            "if ! docker stop \"$source_ref\" >/dev/null 2>&1; then".to_string(),
            "  revertir_destino".to_string(),
            "  emitir MIGRATE_STATUS failed; emitir REASON parar_origen; emitir RELEASE_ID \"$release_id\"; emitir ROLLED_BACK 1; emitir SOURCE_STOPPED 0; exit 0".to_string(),
            "fi".to_string(),
        ]),
    }
    lineas.extend([
        "dns_cut=0".to_string(),
        "if [ -n \"$dns_ip\" ]; then".to_string(),
        "  mkdir -p \"$root/etc/pier/dns\"".to_string(),
        "  dns_file=\"$root/etc/pier/dns/$fqdn.a\"".to_string(),
        "  if [ -f \"$dns_file\" ]; then cp \"$dns_file\" \"$work/dns.prev\"; else rm -f \"$work/dns.prev\"; fi".to_string(),
        "  printf '%s\\n' \"$dns_ip\" > \"$dns_file.tmp\"".to_string(),
        "  mv -f \"$dns_file.tmp\" \"$dns_file\"".to_string(),
        "  dns_cut=1".to_string(),
        "fi".to_string(),
        "if ! curl -fsS -o /dev/null \"http://127.0.0.1:$dest_port$health_path\" >/dev/null 2>&1; then".to_string(),
        "  revertir_destino".to_string(),
    ]);
    if spec.origen == RuntimeOrigen::Nativo {
        lineas.extend([
            "  systemctl enable \"pier-${site}@${src_release}.service\" >/dev/null 2>&1 || true".to_string(),
            "  systemctl start \"pier-${site}@${src_release}.service\" >/dev/null 2>&1 || true".to_string(),
        ]);
    } else {
        lineas.push("  docker start \"$source_ref\" >/dev/null 2>&1 || true".to_string());
    }
    lineas.extend([
        "  if [ -f \"$work/dns.prev\" ]; then cp \"$work/dns.prev\" \"$root/etc/pier/dns/$fqdn.a\"; else rm -f \"$root/etc/pier/dns/$fqdn.a\"; fi".to_string(),
        "  emitir MIGRATE_STATUS failed; emitir REASON postcorte; emitir RELEASE_ID \"$release_id\"; emitir ROLLED_BACK 1; emitir SOURCE_STOPPED 0; exit 0".to_string(),
        "fi".to_string(),
    ]);
    lineas
}

fn lineas_cierre() -> Vec<String> {
    vec![
        "emitir MIGRATE_STATUS migrated".to_string(),
        "emitir FROM \"$origen\"".to_string(),
        "emitir TO \"$destino\"".to_string(),
        "emitir RELEASE_ID \"$release_id\"".to_string(),
        "emitir PREVIOUS_RELEASE \"$dest_prev\"".to_string(),
        "emitir PORT \"$dest_port\"".to_string(),
        "emitir HEALTH ok".to_string(),
        "emitir PARALLEL_OK 1".to_string(),
        "emitir SOURCE_STOPPED 1".to_string(),
        "emitir DNS_CUT \"$dns_cut\"".to_string(),
        "emitir DATA_SHA256 \"$data_hash\"".to_string(),
        "emitir DATA_DB \"$data_db\"".to_string(),
        "emitir SOURCE_IMAGE \"$src_image\"".to_string(),
        "emitir SOURCE_ENV_KEYS \"$src_env_keys\"".to_string(),
        "emitir ROLLED_BACK 0".to_string(),
    ]
}

/// Script bash completo que ejecuta la migracion en el host remoto.
pub fn build_migrate_script(spec: &MigrateSpec, release_id: &str) -> String {
    let mut lineas = lineas_cabecera(spec, release_id);
    lineas.extend(lineas_inspeccion());
    lineas.extend(lineas_env_check());
    lineas.extend(lineas_datos());
    lineas.extend(lineas_deploy_destino(spec, release_id));
    lineas.extend(lineas_paralelo());
    lineas.extend(lineas_corte(spec));
    lineas.extend(lineas_cierre());
    format!("{}\n", lineas.join("\n"))
}
