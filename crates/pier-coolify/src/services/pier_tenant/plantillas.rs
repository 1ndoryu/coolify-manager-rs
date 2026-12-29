/* Motor pier-tenant (PR-013): plantillas deterministas de slice, aprovisionamiento y auditoria.
 *
 * - `build_slice`: slice systemd con cuotas cgroups v2 (CPUQuota, MemoryMax, TasksMax).
 * - `build_provision_script`: script bash idempotente (marca `.pier-tenant` con la
 *   huella de la spec) que crea grupo/usuario nologin, arbol 0750/0700 con
 *   `data/<site>`, `backups/<site>` y `sites/<site>`, slice y red Docker aislada.
 * - `build_audit_script`: script bash de auditoria por tenant (usuario, permisos,
 *   propiedad, cuotas, red, unidad nativa y disco) y sondas de acceso cruzado
 *   con `su`: cada acceso concedido o frontera abierta emite `CROSSING`.
 */

use super::tipos::TenantSpec;
use crate::services::pier_compose::plantillas::sh_quote;

use base64::Engine;

fn b64(value: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(value)
}

/// Slice systemd del tenant con cuotas cgroups v2 (CPU, memoria y tareas).
pub fn build_slice(spec: &TenantSpec) -> String {
    format!(
        "[Unit]\nDescription=Pier tenant {id}\nBefore=slices.target\n\n[Slice]\nCPUQuota={cpu}%\nMemoryMax={mem}M\nTasksMax={tasks}\n",
        id = spec.id,
        cpu = spec.cpu_pct,
        mem = spec.memory_mb,
        tasks = spec.tasks_max,
    )
}

fn lineas_cierre(spec: &TenantSpec) -> Vec<String> {
    vec![
        "emitir TENANT \"$tenant\"".to_string(),
        "emitir USER \"$user\"".to_string(),
        "emitir SLICE \"$slice\"".to_string(),
        "emitir NETWORK \"$network\"".to_string(),
        "emitir ROOT \"$root/srv/tenants/$tenant\"".to_string(),
        format!("emitir SITES {}", spec.sites.len()),
    ]
}

fn lineas_dirs(spec: &TenantSpec) -> Vec<String> {
    let mut lineas = vec![
        "mkdir -p \"$tenant_root/data\" \"$tenant_root/backups\" \"$tenant_root/sites\""
            .to_string(),
        "chmod 750 \"$tenant_root\" \"$tenant_root/data\" \"$tenant_root/sites\"".to_string(),
        "chmod 700 \"$tenant_root/backups\"".to_string(),
        "chown \"$user:$user\" \"$tenant_root\" \"$tenant_root/data\" \"$tenant_root/backups\" \"$tenant_root/sites\"".to_string(),
    ];
    for site in &spec.sites {
        lineas.push(format!(
            "mkdir -p \"$tenant_root/data/{site}\" \"$tenant_root/backups/{site}\" \"$tenant_root/sites/{site}\""
        ));
        lineas.push(format!("chmod 750 \"$tenant_root/data/{site}\""));
        lineas.push(format!("chmod 700 \"$tenant_root/backups/{site}\""));
        lineas.push(format!("chmod 755 \"$tenant_root/sites/{site}\""));
        lineas.push(format!(
            "chown \"$user:$user\" \"$tenant_root/data/{site}\" \"$tenant_root/backups/{site}\""
        ));
    }
    lineas
}

/// Script bash idempotente que aprovisiona el aislamiento del tenant en el host.
pub fn build_provision_script(spec: &TenantSpec) -> String {
    let slice = build_slice(spec);
    let mut lineas = vec![
        "set -euo pipefail".to_string(),
        format!("tenant={}", sh_quote(&spec.id)),
        format!("user={}", sh_quote(&spec.linux_user())),
        format!("slice={}", sh_quote(&spec.slice())),
        format!("network={}", sh_quote(&spec.network())),
        "root=\"${PIER_ROOT:-}\"".to_string(),
        "tenant_root=\"$root/srv/tenants/$tenant\"".to_string(),
        "unit_dir=\"$root/etc/systemd/system\"".to_string(),
        "unit_file=\"$unit_dir/$slice\"".to_string(),
        format!("huella={}", sh_quote(&spec.huella())),
        "emitir() { printf '%s=%s\\n' \"$1\" \"$2\"; }".to_string(),
        "mkdir -p \"$tenant_root\" \"$unit_dir\"".to_string(),
        "need=0".to_string(),
        "[ \"$(cat \"$tenant_root/.pier-tenant\" 2>/dev/null || true)\" = \"$huella\" ] || need=1"
            .to_string(),
        "id \"$user\" >/dev/null 2>&1 || need=1".to_string(),
        "[ -f \"$unit_file\" ] || need=1".to_string(),
        "docker network inspect \"$network\" >/dev/null 2>&1 || need=1".to_string(),
        "[ -d \"$tenant_root/data\" ] && [ -d \"$tenant_root/backups\" ] && [ -d \"$tenant_root/sites\" ] || need=1"
            .to_string(),
        "if [ \"$need\" = \"0\" ]; then".to_string(),
        "  emitir TENANT_STATUS unchanged".to_string(),
    ];
    lineas.extend(lineas_cierre(spec).into_iter().map(|l| format!("  {l}")));
    lineas.extend([
        "  exit 0".to_string(),
        "fi".to_string(),
        "if ! getent group \"$user\" >/dev/null 2>&1; then".to_string(),
        "  groupadd --system \"$user\"".to_string(),
        "fi".to_string(),
        "if ! id \"$user\" >/dev/null 2>&1; then".to_string(),
        "  useradd --system --gid \"$user\" --no-create-home --home-dir \"$tenant_root\" --shell /usr/sbin/nologin \"$user\"".to_string(),
        "fi".to_string(),
    ]);
    lineas.extend(lineas_dirs(spec));
    lineas.extend([
        format!(
            "printf '%s' {} | base64 -d > \"$unit_file\"",
            sh_quote(&b64(&slice))
        ),
        "chmod 644 \"$unit_file\"".to_string(),
        "systemctl daemon-reload >/dev/null 2>&1 || true".to_string(),
        "if ! docker network inspect \"$network\" >/dev/null 2>&1; then".to_string(),
        "  docker network create --driver bridge --label \"pier.tenant=$tenant\" \"$network\" >/dev/null".to_string(),
        "fi".to_string(),
        "printf '%s\\n' \"$huella\" > \"$tenant_root/.pier-tenant\"".to_string(),
        "emitir TENANT_STATUS provisioned".to_string(),
    ]);
    lineas.extend(lineas_cierre(spec));
    format!("{}\n", lineas.join("\n"))
}

/// Sonda de acceso: `su` como el usuario del tenant intenta listar una ruta del host.
const PROBAR: &str = "probar() { su -s /bin/sh \"$1\" -c \"ls '$2'\" >/dev/null 2>&1; }";

const INSPECT_RED: &str = "docker network inspect -f '{{range .Containers}}{{.Name}} {{end}}'";
const INSPECT_ETIQUETA: &str = "docker inspect -f '{{index .Config.Labels \"pier.tenant\"}}'";

fn lineas_cabecera_auditoria() -> Vec<String> {
    vec![
        "set -euo pipefail".to_string(),
        "root=\"${PIER_ROOT:-}\"".to_string(),
        "emitir() { printf '%s\\n' \"$*\"; }".to_string(),
        PROBAR.to_string(),
        "probe_ok=1".to_string(),
        "check_dir() {".to_string(),
        "  etiqueta=\"$1\"; ruta=\"$2\"; modo_ok=\"$3\"; dueno_ok=\"$4\"".to_string(),
        "  if [ ! -d \"$ruta\" ]; then emitir \"FINDING $tenant dir_faltante $etiqueta\"; return; fi".to_string(),
        "  modo=\"$(stat -c '%a' \"$ruta\")\"; dueno=\"$(stat -c '%U' \"$ruta\")\"".to_string(),
        "  if [ \"$modo\" = \"$modo_ok\" ] && [ \"$dueno\" = \"$dueno_ok\" ]; then".to_string(),
        "    emitir \"DIR $tenant $etiqueta ok $modo $dueno\"; return".to_string(),
        "  fi".to_string(),
        "  emitir \"DIR $tenant $etiqueta bad $modo $dueno\"".to_string(),
        "  case \"$modo\" in *[1-9]) emitir \"CROSSING $tenant permisos_abiertos $etiqueta:$modo\" ;; esac".to_string(),
        "  if [ \"$dueno\" != \"$dueno_ok\" ]; then emitir \"CROSSING $tenant dueno_ajeno $etiqueta:$dueno\"; fi".to_string(),
        "}".to_string(),
    ]
}

fn lineas_identidad(spec: &TenantSpec) -> Vec<String> {
    let id = &spec.id;
    let user = spec.linux_user();
    vec![
        format!("tenant={}", sh_quote(id)),
        format!("user={}", sh_quote(&user)),
        "tenant_root=\"$root/srv/tenants/$tenant\"".to_string(),
        "unit_dir=\"$root/etc/systemd/system\"".to_string(),
        format!("emitir \"AUDIT_TENANT {id}\""),
        format!("if id \"$user\" >/dev/null 2>&1; then emitir \"USER {id} ok\"; else emitir \"USER {id} missing\"; emitir \"FINDING {id} usuario_faltante $user\"; fi"),
        format!("check_dir root \"$tenant_root\" 750 \"$user\""),
        format!("check_dir data \"$tenant_root/data\" 750 \"$user\""),
        format!("check_dir backups \"$tenant_root/backups\" 700 \"$user\""),
        format!("check_dir sites \"$tenant_root/sites\" 750 \"$user\""),
    ]
}

fn lineas_sitios(spec: &TenantSpec) -> Vec<String> {
    let id = &spec.id;
    let mut lineas = Vec::new();
    for site in &spec.sites {
        lineas.extend([
            format!("emitir \"SITE {id} {site}\""),
            format!("check_dir data/{site} \"$tenant_root/data/{site}\" 750 \"$user\""),
            format!("check_dir backups/{site} \"$tenant_root/backups/{site}\" 700 \"$user\""),
            format!("check_dir sites/{site} \"$tenant_root/sites/{site}\" 755 root"),
        ]);
    }
    lineas
}

fn lineas_slice(spec: &TenantSpec) -> Vec<String> {
    let id = &spec.id;
    let slice = spec.slice();
    vec![
        format!("slice_file=\"$unit_dir/{slice}\""),
        format!("if [ ! -f \"$slice_file\" ]; then emitir \"FINDING {id} cuota_faltante {slice}\"; else"),
        "  falta=\"\"".to_string(),
        format!(
            "  grep -qx 'CPUQuota={}%' \"$slice_file\" || falta=\"$falta cpu\"",
            spec.cpu_pct
        ),
        format!(
            "  grep -qx 'MemoryMax={}M' \"$slice_file\" || falta=\"$falta mem\"",
            spec.memory_mb
        ),
        format!(
            "  grep -qx 'TasksMax={}' \"$slice_file\" || falta=\"$falta tasks\"",
            spec.tasks_max
        ),
        format!("  if [ -z \"$falta\" ]; then emitir \"SLICE {id} ok\"; else emitir \"SLICE {id} bad$falta\"; emitir \"FINDING {id} cuota$falta\"; fi"),
        "fi".to_string(),
    ]
}

fn lineas_red(spec: &TenantSpec) -> Vec<String> {
    let id = &spec.id;
    let red = sh_quote(&spec.network());
    vec![
        format!("if docker network inspect {red} >/dev/null 2>&1; then"),
        format!("  for contenedor in $({INSPECT_RED} {red} 2>/dev/null); do"),
        format!("    etiqueta=\"$({INSPECT_ETIQUETA} \"$contenedor\" 2>/dev/null || true)\""),
        format!("    if [ \"$etiqueta\" != \"{id}\" ]; then emitir \"CROSSING {id} red_cruzada $contenedor:$etiqueta\"; fi"),
        "  done".to_string(),
        format!("  emitir \"NETWORK {id} ok\""),
        format!("else emitir \"FINDING {id} red_faltante {}\"; fi", spec.network()),
    ]
}

fn lineas_unidades(spec: &TenantSpec) -> Vec<String> {
    let id = &spec.id;
    let user = spec.linux_user();
    let slice = spec.slice();
    let mut lineas = Vec::new();
    for site in &spec.sites {
        lineas.extend([
            format!("unit_site=\"$unit_dir/pier-{site}@.service\""),
            format!("if [ ! -f \"$unit_site\" ]; then emitir \"UNIT {id} {site} absent\"; else"),
            "  falta=\"\"".to_string(),
            format!("  grep -qx 'User={user}' \"$unit_site\" || falta=\"$falta user\""),
            format!("  grep -qx 'Group={user}' \"$unit_site\" || falta=\"$falta group\""),
            format!("  grep -qx 'Slice={slice}' \"$unit_site\" || falta=\"$falta slice\""),
            format!("  grep -qx \"ReadWritePaths=$root/srv/tenants/{id}/data/{site}\" \"$unit_site\" || falta=\"$falta data\""),
            format!("  if [ -z \"$falta\" ]; then emitir \"UNIT {id} {site} ok\"; else emitir \"UNIT {id} {site} bad$falta\"; emitir \"CROSSING {id} unidad_cruzada {site}:$falta\"; fi"),
            "fi".to_string(),
        ]);
    }
    lineas
}

fn lineas_disco(spec: &TenantSpec) -> Vec<String> {
    let id = &spec.id;
    let disco = spec.disk_mb;
    vec![
        "usado=\"$(du -sm \"$tenant_root\" 2>/dev/null | awk '{print $1}' || true)\"".to_string(),
        "usado=\"${usado:-0}\"".to_string(),
        format!("if [ \"$usado\" -gt {disco} ]; then emitir \"DISK {id} $usado {disco} over\"; emitir \"FINDING {id} disco_excedido $usado/{disco} MB\"; else emitir \"DISK {id} $usado {disco} ok\"; fi"),
    ]
}

fn lineas_sondas(spec: &TenantSpec, todas: &[TenantSpec]) -> Vec<String> {
    let id = &spec.id;
    let mut lineas = vec![format!(
        "if probar \"$user\" \"$tenant_root/data\"; then emitir \"PROBE_SELF {id} ok\"; else emitir \"PROBE_SELF {id} error\"; probe_ok=0; fi"
    )];
    for otro in todas.iter().filter(|otro| otro.id != spec.id) {
        let oid = &otro.id;
        for (ruta, etiqueta) in [("", "/root"), ("/backups", "/backups")] {
            lineas.push(format!(
                "if probar \"$user\" \"$root/srv/tenants/{oid}{ruta}\"; then emitir \"PROBE {id} {oid}{etiqueta} acceso\"; emitir \"CROSSING {id} acceso_cruzado {oid}{etiqueta}\"; else emitir \"PROBE {id} {oid}{etiqueta} denegado\"; fi"
            ));
        }
    }
    lineas
}

/// Script bash de auditoria multi-tenant: emite `CROSSING` por cada cruce (S4).
pub fn build_audit_script(specs: &[TenantSpec]) -> String {
    let mut lineas = lineas_cabecera_auditoria();
    for spec in specs {
        lineas.extend(lineas_identidad(spec));
        lineas.extend(lineas_sitios(spec));
        lineas.extend(lineas_slice(spec));
        lineas.extend(lineas_red(spec));
        lineas.extend(lineas_unidades(spec));
        lineas.extend(lineas_disco(spec));
        lineas.extend(lineas_sondas(spec, specs));
    }
    lineas.push(
        "if [ \"$probe_ok\" = \"1\" ]; then emitir \"AUDIT_STATUS ok\"; else emitir \"AUDIT_STATUS degraded\"; fi"
            .to_string(),
    );
    format!("{}\n", lineas.join("\n"))
}
