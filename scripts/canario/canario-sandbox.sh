#!/bin/bash
# canario-v1 — nivel sandbox efimero (<= 120 s).
#
# Corre en un Linux efimero aislado (Colab: `sentinela run --colab -- bash
# scripts/canario/canario-sandbox.sh`), nunca contra la VPS de produccion.
# Cubre: perfil cero-config en Linux + contrato JSON/guardrail/MCP + deploy
# pier-compose (PR-010: azul/verde, healthcheck, idempotencia, rollback
# automatico con shims de docker/caddy) + deploy pier-native (PR-011: systemd
# endurecido, usuario aislado, releases inmutables, proxy TLS, rollback con
# shims de useradd/id/chown/systemctl/caddy) + migracion pier-migrate (PR-012:
# contenedor->nativo, nativo->compose, idempotencia, rollbacks y corte DNS con
# shims de docker/systemd/caddy) + multi-tenant pier-tenant (PR-013: 2 tenants
# aislados, S4 = 0 cruces y controles negativos con shims de
# id/getent/useradd/chown/stat/su/docker/systemctl) + limpieza.
#
# Variables:
#   PIER_BIN   ruta al binario a probar (si falta, busca en target/ y /content/target/)

set -uo pipefail

LIMITE_S=120
INICIO=$(date +%s)
FALLOS=0
PENDIENTES=0
SANDBOX="$(mktemp -d)"
trap 'rm -rf "$SANDBOX"' EXIT

ok() { printf '  OK        %s\n' "$1"; }
fallo() { printf '  FALLO     %s\n' "$1"; FALLOS=$((FALLOS + 1)); }
pendiente() { printf '  PENDIENTE %s\n' "$1"; PENDIENTES=$((PENDIENTES + 1)); }
paso() { printf '[%s] %s\n' "$1" "$2"; }

# [PR-008] Comando que debe quedar bloqueado: rc=4 y sobre JSON kind=blocked.
bloqueado() {
  local slug="$1" etiqueta="$2"
  shift 2
  local out="$SANDBOX/bloqueo-$slug.out" rc check check_rc
  (cd "$CERO" && timeout 15 "$BIN" "$@" --json >"$out" 2>/dev/null)
  rc=$?
  check="$(node -e '
const fs = require("fs");
const v = JSON.parse(fs.readFileSync(process.argv[1], "utf8").trim());
if (v.ok !== false || !v.error || v.error.kind !== "blocked" || v.error.code !== 4) { console.error("sobre invalido: " + JSON.stringify(v)); process.exit(1); }
console.log("kind=" + v.error.kind + " code=" + v.error.code);
' "$out" 2>&1)"
  check_rc=$?
  if [ "$rc" -eq 4 ] && [ "$check_rc" -eq 0 ]; then
    ok "$etiqueta: rc=4 bloqueado ($check)"
  else
    fallo "$etiqueta (rc=$rc): $check"
  fi
}

# --- 1. Entorno -------------------------------------------------------------
paso 1/6 "entorno Linux efimero"
SO="$(uname -s)"
if [ "$SO" = "Linux" ]; then
  ok "Linux $(uname -r), $(nproc) vCPU, $(awk '/MemTotal/ {printf "%.1f GiB", $2/1048576}' /proc/meminfo)"
else
  fallo "se esperaba Linux y llego $SO"
fi

# --- 2. Binario -------------------------------------------------------------
paso 2/6 "binario"
BIN="${PIER_BIN:-}"
if [ -z "$BIN" ]; then
  for cand in target/release/pier target/release/coolify-manager; do
    if [ -x "$cand" ]; then BIN="$cand"; break; fi
  done
fi
if [ -z "$BIN" ]; then
  for cand in /content/target/*/release/pier /content/target/*/release/coolify-manager; do
    if [ -x "$cand" ]; then BIN="$cand"; break; fi
  done
fi
if [ -z "$BIN" ] || [ ! -x "$BIN" ]; then
  echo "FALLO: binario no encontrado (define PIER_BIN o compila el binario release)"
  exit 1
fi
case "$BIN" in
  /*) ;;
  *) BIN="$(pwd)/$BIN" ;;
esac
ok "$BIN"

# --- 3. Perfil cero-config en Linux -----------------------------------------
paso 3/6 "perfil cero-config en Linux"
CERO="$SANDBOX/cero-config"
mkdir -p "$CERO"

(cd "$CERO" && timeout 15 "$BIN" --version >"$SANDBOX/version.out" 2>"$SANDBOX/version.err")
VERSION_RC=$?
VERSION_TXT="$(tr -d '\r' <"$SANDBOX/version.out" | head -1)"
if [ "$VERSION_RC" -eq 0 ] && printf '%s' "$VERSION_TXT" | grep -qE '^[a-z][a-z0-9-]* [0-9]+\.[0-9]+\.[0-9]+'; then
  ok "--version: $VERSION_TXT"
else
  fallo "--version (rc=$VERSION_RC, salida='$VERSION_TXT')"
fi

(cd "$CERO" && timeout 15 "$BIN" --help >"$SANDBOX/help.out" 2>"$SANDBOX/help.err")
HELP_RC=$?
if [ "$HELP_RC" -eq 0 ] && grep -q 'Usage:' "$SANDBOX/help.out"; then
  ok "--help ($(wc -l <"$SANDBOX/help.out" | tr -d ' ') lineas)"
else
  fallo "--help (rc=$HELP_RC)"
fi

if "$BIN" validate --help >/dev/null 2>&1; then
  printf 'version = 1\n' >"$CERO/pier.toml"
  if (cd "$CERO" && timeout 15 "$BIN" validate pier.toml >/dev/null 2>&1); then
    ok "pier.toml valido aceptado"
  else
    fallo "pier.toml valido rechazado"
  fi
  printf 'version = 1\n[[servers]]\nname = "principal"\nhost = "203.0.113.10"\nuser = "deploy"\nssh_password = "claro-123"\n' >"$CERO/pier.toml"
  if (cd "$CERO" && timeout 15 "$BIN" validate pier.toml >/dev/null 2>&1); then
    fallo "secreto en claro aceptado"
  else
    ok "secreto en claro rechazado"
  fi
  printf 'esto no es toml [[[\n' >"$CERO/pier.toml"
  if (cd "$CERO" && timeout 15 "$BIN" validate pier.toml >/dev/null 2>&1); then
    fallo "pier.toml invalido aceptado"
  else
    ok "pier.toml invalido rechazado"
  fi
  rm -f "$CERO/pier.toml"
else
  pendiente "pier.toml valido/invalido (PR-006: subcomando validate aun no existe)"
fi

# --- 3b. Contrato JSON y codigos semanticos (PR-007) ------------------------
if "$BIN" plan --help >/dev/null 2>&1; then
  (cd "$CERO" && timeout 15 "$BIN" plan --dry-run --json >"$SANDBOX/plan.out" 2>"$SANDBOX/plan.err")
  PLAN_RC=$?
  PLAN_JSON_RC=1
  if [ "$PLAN_RC" -eq 0 ]; then
    node -e 'const fs=require("fs");try{JSON.parse(fs.readFileSync(0,"utf8"));process.exit(0)}catch(e){console.error(e.message);process.exit(1)}' <"$SANDBOX/plan.out"
    PLAN_JSON_RC=$?
  fi
  if [ "$PLAN_RC" -eq 0 ] && [ "$PLAN_JSON_RC" -eq 0 ] && ! grep -q 'settings.json' "$SANDBOX/plan.out"; then
    ok "plan --dry-run --json cero-config (rc=0, $(wc -c <"$SANDBOX/plan.out" | tr -d ' ') bytes)"
  else
    fallo "plan --dry-run --json cero-config (rc=$PLAN_RC)"
  fi

  cat >"$CERO/pier.toml" <<'TOML'
version = 1

[[servers]]
name = "principal"
host = "203.0.113.10"
user = "deploy"
ssh_key = "env:PIER_SSH_KEY"

[servers.coolify]
base_url = "http://203.0.113.10:8000"
api_token = "env:TOK"

[[sites]]
name = "blog"
server = "principal"
runtime = "coolify"
domain = "blog.ejemplo.test"

[sites.coolify]
project_uuid = "proj-1"
server_uuid = "srv-1"
TOML
  (cd "$CERO" && timeout 15 "$BIN" plan --dry-run --json >"$SANDBOX/plan1.out" 2>"$SANDBOX/plan1.err")
  PLAN1_RC=$?
  (cd "$CERO" && timeout 15 "$BIN" plan --dry-run --json >"$SANDBOX/plan2.out" 2>"$SANDBOX/plan2.err")
  PLAN2_RC=$?
  PLAN_CHECK="$(node -e '
const fs = require("fs");
const a = fs.readFileSync(process.argv[1], "utf8").trim();
const b = fs.readFileSync(process.argv[2], "utf8").trim();
if (a !== b) { console.error("plan no determinista"); process.exit(1); }
const p = JSON.parse(a);
if (p.version !== 1 || p.kind !== "plan" || p.dry_run !== true) { console.error("cabecera de plan invalida"); process.exit(1); }
if (!/^[0-9a-f]{64}$/.test(p.plan_hash)) { console.error("plan_hash invalido"); process.exit(1); }
if (p.changes !== 1 || p.actions.length !== 2) { console.error("acciones inesperadas: " + p.actions.length); process.exit(1); }
if (a.includes("env:") || a.includes("PIER_SSH_KEY")) { console.error("plan expone secretos"); process.exit(1); }
console.log(p.plan_hash.slice(0, 12) + ", " + p.changes + " cambios");
' "$SANDBOX/plan1.out" "$SANDBOX/plan2.out" 2>&1)"
  PLAN_CHECK_RC=$?
  if [ "$PLAN1_RC" -eq 3 ] && [ "$PLAN2_RC" -eq 3 ] && [ "$PLAN_CHECK_RC" -eq 0 ]; then
    ok "plan con manifiesto: drift rc=3, determinista ($PLAN_CHECK)"
  else
    fallo "plan con manifiesto (rc=$PLAN1_RC/$PLAN2_RC): $PLAN_CHECK"
  fi

  (cd "$CERO" && timeout 15 "$BIN" validate --json pier.toml >"$SANDBOX/val-ok.out" 2>"$SANDBOX/val-ok.err")
  VAL_OK_RC=$?
  VAL_OK_CHECK="$(node -e '
const fs = require("fs");
const raw = fs.readFileSync(process.argv[1], "utf8").trim();
if (raw.includes("\n")) { console.error("JSON no compacto"); process.exit(1); }
const v = JSON.parse(raw);
if (v.ok !== true || v.command !== "validate" || v.version !== 1 || v.sites !== 1) { console.error("sobre invalido: " + raw); process.exit(1); }
console.log(raw);
' "$SANDBOX/val-ok.out" 2>&1)"
  VAL_OK_CHECK_RC=$?
  if [ "$VAL_OK_RC" -eq 0 ] && [ "$VAL_OK_CHECK_RC" -eq 0 ]; then
    ok "validate --json valido (rc=0): $VAL_OK_CHECK"
  else
    fallo "validate --json valido (rc=$VAL_OK_RC): $VAL_OK_CHECK"
  fi

  printf 'version = 9\n' >"$CERO/pier.toml"
  (cd "$CERO" && timeout 15 "$BIN" --json validate pier.toml >"$SANDBOX/val-bad.out" 2>"$SANDBOX/val-bad.err")
  VAL_BAD_RC=$?
  VAL_BAD_CHECK="$(node -e '
const fs = require("fs");
const raw = fs.readFileSync(process.argv[1], "utf8").trim();
const v = JSON.parse(raw);
if (v.ok !== false || v.command !== "validate" || v.error.code !== 2 || !Array.isArray(v.issues) || v.issues.length < 1) { console.error("sobre invalido: " + raw); process.exit(1); }
console.log("issues=" + v.issues.length);
' "$SANDBOX/val-bad.out" 2>&1)"
  VAL_BAD_CHECK_RC=$?
  if [ "$VAL_BAD_RC" -eq 2 ] && [ "$VAL_BAD_CHECK_RC" -eq 0 ]; then
    ok "validate --json invalido: rc=2 ($VAL_BAD_CHECK)"
  else
    fallo "validate --json invalido (rc=$VAL_BAD_RC): $VAL_BAD_CHECK"
  fi

  (cd "$CERO" && timeout 15 "$BIN" list --json >"$SANDBOX/list.out" 2>"$SANDBOX/list.err")
  LIST_RC=$?
  LIST_CHECK="$(node -e '
const fs = require("fs");
const v = JSON.parse(fs.readFileSync(process.argv[1], "utf8").trim());
if (v.ok !== false || v.command !== "list" || v.error.code !== 5) { console.error("sobre invalido"); process.exit(1); }
console.log("code=" + v.error.code + " kind=" + v.error.kind);
' "$SANDBOX/list.out" 2>&1)"
  LIST_CHECK_RC=$?
  if [ "$LIST_RC" -eq 5 ] && [ "$LIST_CHECK_RC" -eq 0 ]; then
    ok "list --json sin settings.json: rc=5 ($LIST_CHECK)"
  else
    fallo "list --json sin settings.json (rc=$LIST_RC): $LIST_CHECK"
  fi

  (cd "$CERO" && timeout 15 "$BIN" get-config-path --json >"$SANDBOX/cfg.out" 2>"$SANDBOX/cfg.err")
  CFG_RC=$?
  CFG_CHECK="$(node -e '
const fs = require("fs");
const v = JSON.parse(fs.readFileSync(process.argv[1], "utf8").trim());
if (v.ok !== true || v.command !== "get-config-path" || typeof v.path !== "string" || !v.path.endsWith("settings.json")) { console.error("sobre invalido"); process.exit(1); }
console.log(v.path);
' "$SANDBOX/cfg.out" 2>&1)"
  CFG_CHECK_RC=$?
  if [ "$CFG_RC" -eq 0 ] && [ "$CFG_CHECK_RC" -eq 0 ]; then
    ok "get-config-path --json (rc=0)"
  else
    fallo "get-config-path --json (rc=$CFG_RC): $CFG_CHECK"
  fi

  mkdir -p "$CERO/config"
  cat >"$CERO/config/settings.json" <<'JSON'
{
  "vps": {"ip": "203.0.113.10", "user": "root", "sshKey": "/home/usuario/.ssh/id_ed25519"},
  "coolify": {"baseUrl": "http://203.0.113.10:8000", "apiToken": "tok-prueba-1", "serverUuid": "srv-1", "projectUuid": "proj-1"},
  "wordpress": {"dbUser": "manager", "dbPassword": "clave-db-1", "defaultAdminEmail": "ops@ejemplo.test"},
  "glory": {"templateRepo": "https://github.com/ejemplo/plantilla.git", "libraryRepo": "https://github.com/ejemplo/libreria.git"},
  "targets": [{"name": "default", "vps": {"ip": "203.0.113.10", "user": "root", "sshKey": "/home/usuario/.ssh/id_ed25519"}, "coolify": {"baseUrl": "http://203.0.113.10:8000", "apiToken": "tok-prueba-1", "serverUuid": "srv-1", "projectUuid": "proj-1"}}],
  "sitios": [{"nombre": "blog", "dominio": "https://blog.ejemplo.test/", "stackUuid": "owck8sww4ogk8gskgwcsk4w0"}]
}
JSON
  (cd "$CERO" && timeout 15 "$BIN" import-settings --dry-run --json --output "$SANDBOX/importado.toml" >"$SANDBOX/imp-dry.out" 2>"$SANDBOX/imp-dry.err")
  IMP_DRY_RC=$?
  IMP_DRY_CHECK="$(node -e '
const fs = require("fs");
const v = JSON.parse(fs.readFileSync(process.argv[1], "utf8").trim());
if (v.ok !== true || v.command !== "import-settings" || v.written !== false || v.version !== 1 || v.sites !== 1 || v.env_vars < 1) { console.error("sobre invalido"); process.exit(1); }
console.log("written=false env_vars=" + v.env_vars);
' "$SANDBOX/imp-dry.out" 2>&1)"
  IMP_DRY_CHECK_RC=$?
  if [ "$IMP_DRY_RC" -eq 0 ] && [ "$IMP_DRY_CHECK_RC" -eq 0 ] && [ ! -e "$SANDBOX/importado.toml" ]; then
    ok "import-settings --dry-run --json: rc=0 sin escribir ($IMP_DRY_CHECK)"
  else
    fallo "import-settings --dry-run --json (rc=$IMP_DRY_RC): $IMP_DRY_CHECK"
  fi

  (cd "$CERO" && timeout 15 "$BIN" import-settings --json --yes --output "$SANDBOX/importado.toml" >"$SANDBOX/imp.out" 2>"$SANDBOX/imp.err")
  IMP_RC=$?
  if [ "$IMP_RC" -eq 0 ] && [ -s "$SANDBOX/importado.toml" ] && (cd "$CERO" && timeout 15 "$BIN" validate --json "$SANDBOX/importado.toml" >/dev/null 2>&1); then
    ok "import-settings --json escribe manifiesto valido (rc=0)"
  else
    fallo "import-settings --json (rc=$IMP_RC)"
  fi

  (cd "$CERO" && timeout 15 "$BIN" import-settings --json --yes --output "$SANDBOX/importado.toml" >"$SANDBOX/imp-dup.out" 2>"$SANDBOX/imp-dup.err")
  IMP_DUP_RC=$?
  if [ "$IMP_DUP_RC" -eq 2 ] && grep -q '"ok":false' "$SANDBOX/imp-dup.out"; then
    ok "import-settings --json sin --force: rc=2 con sobre JSON"
  else
    fallo "import-settings --json sin --force (rc=$IMP_DUP_RC)"
  fi
  # --- 3c. Guardrails de agentes (PR-008) ------------------------------------
  bloqueado "restart-sin-yes" "restart sin --yes" restart --name blog
  bloqueado "import-sin-yes" "import-settings sin --yes" import-settings --output "$SANDBOX/otro.toml"
  bloqueado "delete-sin-yes" "delete-site sin --yes" delete-site --name blog
  bloqueado "delete-sin-confirm" "delete-site --yes sin --confirm" delete-site --name blog --yes
  bloqueado "delete-confirm-malo" "delete-site --confirm incorrecto" delete-site --name blog --yes --confirm otro
  bloqueado "delete-hash-malo" "delete-site --plan-hash incorrecto" delete-site --name blog --yes --confirm blog --plan-hash 0000000000000000000000000000000000000000000000000000000000000000
  bloqueado "purge-sin-yes" "purge-docker-host sin --yes" purge-docker-host --target default
  bloqueado "purge-sin-confirm" "purge-docker-host --yes sin --confirm" purge-docker-host --target default --yes
  bloqueado "purge-confirm-malo" "purge-docker-host --confirm incorrecto" purge-docker-host --target default --yes --confirm otro
  bloqueado "purge-hash-malo" "purge-docker-host --plan-hash incorrecto" purge-docker-host --target default --yes --confirm default --plan-hash 0000000000000000000000000000000000000000000000000000000000000000
  bloqueado "light-delete-sin-yes" "light-site delete sin --yes" light-site --target default --site blog --action delete

  (cd "$CERO" && timeout 15 "$BIN" delete-site --name blog --dry-run >"$SANDBOX/g-plan.out" 2>"$SANDBOX/g-plan.err")
  G_PLAN_RC=$?
  G_PLAN_HASH="$(sed -n 's/^plan_hash: //p' "$SANDBOX/g-plan.err" | head -1 | tr -d '\r')"
  G_PLAN_CHECK="$(node -e '
const fs = require("fs");
const crypto = require("crypto");
const salida = fs.readFileSync(process.argv[1], "utf8");
const hash = process.argv[2];
const esperado = crypto.createHash("sha256").update(JSON.stringify(["delete-site", "--name", "blog"])).digest("hex");
if (!salida.includes("[dry-run]") || !salida.includes("Borrado seguro")) { console.error("salida dry-run inesperada"); process.exit(1); }
if (!/^[0-9a-f]{64}$/.test(hash)) { console.error("plan_hash ausente o invalido: " + hash); process.exit(1); }
if (hash !== esperado) { console.error("plan_hash no coincide con argv normalizado: " + hash + " != " + esperado); process.exit(1); }
console.log("plan_hash=" + hash.slice(0, 12) + " dry_run=true");
' "$SANDBOX/g-plan.out" "$G_PLAN_HASH" 2>&1)"
  G_PLAN_CHECK_RC=$?
  if [ "$G_PLAN_RC" -eq 0 ] && [ "$G_PLAN_CHECK_RC" -eq 0 ]; then
    ok "delete-site --dry-run: rc=0 con plan_hash verificable ($G_PLAN_CHECK)"
  else
    fallo "delete-site --dry-run (rc=$G_PLAN_RC): $G_PLAN_CHECK"
  fi

  (cd "$CERO" && timeout 15 "$BIN" list --json >"$SANDBOX/g-list.out" 2>"$SANDBOX/g-list.err")
  G_LIST_RC=$?
  G_LIST_CHECK="$(node -e '
const fs = require("fs");
const v = JSON.parse(fs.readFileSync(process.argv[1], "utf8").trim());
if (v.ok !== true || v.command !== "list" || v.total !== 1 || !Array.isArray(v.sites) || v.sites.length !== 1 || v.sites[0].name !== "blog") { console.error("sobre invalido: " + JSON.stringify(v)); process.exit(1); }
console.log("total=" + v.total + " sites=" + v.sites.length);
' "$SANDBOX/g-list.out" 2>&1)"
  G_LIST_CHECK_RC=$?
  if [ "$G_LIST_RC" -eq 0 ] && [ "$G_LIST_CHECK_RC" -eq 0 ]; then
    ok "list --json con settings: rc=0 ($G_LIST_CHECK)"
  else
    fallo "list --json con settings (rc=$G_LIST_RC): $G_LIST_CHECK"
  fi
  rm -rf "$CERO/config"
  rm -f "$CERO/pier.toml"
else
  pendiente "contrato JSON plan/validate/import-settings (PR-007: subcomando plan aun no existe)"
fi

# --- 3d. Smoke MCP pier_* (PR-009) -------------------------------------------
mkdir -p "$CERO/config"
cat >"$CERO/config/settings.json" <<'JSON'
{
  "vps": {"ip": "203.0.113.10", "user": "root", "sshKey": "/home/usuario/.ssh/id_ed25519"},
  "coolify": {"baseUrl": "http://203.0.113.10:8000", "apiToken": "tok-prueba-1", "serverUuid": "srv-1", "projectUuid": "proj-1"},
  "wordpress": {"dbUser": "manager", "dbPassword": "clave-db-1", "defaultAdminEmail": "ops@ejemplo.test"},
  "glory": {"templateRepo": "https://github.com/ejemplo/plantilla.git", "libraryRepo": "https://github.com/ejemplo/libreria.git"},
  "sitios": [{"nombre": "blog", "dominio": "https://blog.ejemplo.test/", "stackUuid": "owck8sww4ogk8gskgwcsk4w0"}]
}
JSON
cat >"$SANDBOX/mcp.in" <<'JSONRPC'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"canario-v1","version":"1.0"}}}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"pier_list_sites","arguments":{}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"pier_restart","arguments":{"site_name":"blog"}}}
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"pier_restart","arguments":{"site_name":"blog","dry_run":true}}}
{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"pier_restart","arguments":{"site_name":"blog","plan_hash":"0000000000000000000000000000000000000000000000000000000000000000"}}}
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"pier_restore_backup","arguments":{"site_name":"blog","backup_id":"b1","yes":true}}}
{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"pier_restore_backup","arguments":{"site_name":"blog","backup_id":"b1","yes":true,"confirm":"otro"}}}
{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"pier_list_sites","arguments":{"otro":1}}}
{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"coolify_list_sites","arguments":{}}}
{"jsonrpc":"2.0","id":11,"method":"resources/list"}
{"jsonrpc":"2.0","id":12,"method":"resources/read","params":{"uri":"pier://status"}}
{"jsonrpc":"2.0","id":13,"method":"resources/read","params":{"uri":"pier://audit"}}
{"jsonrpc":"2.0","id":14,"method":"resources/read","params":{"uri":"pier://sites"}}
{"jsonrpc":"2.0","id":15,"method":"resources/read","params":{"uri":"pier://config"}}
JSONRPC
(cd "$CERO" && timeout 15 "$BIN" --mcp <"$SANDBOX/mcp.in" >"$SANDBOX/mcp.out" 2>"$SANDBOX/mcp.err")
MCP_RC=$?
MCP_RESUMEN="$(node -e '
const fs = require("fs");
const crudo = fs.readFileSync(process.argv[1], "utf8");
const lineas = crudo.split(/\r?\n/).filter((l) => l.trim().length > 0);
if (lineas.length !== 15) { console.error("respuestas JSON-RPC: " + lineas.length + " (esperadas 15)"); process.exit(1); }
const porId = {};
for (const l of lineas) {
  let m;
  try { m = JSON.parse(l); } catch (e) { console.error("linea no JSON: " + l.slice(0, 80)); process.exit(1); }
  porId[m.id] = m;
}
const fallo = (msg) => { console.error(msg); process.exit(1); };
const init = porId[1].result || {};
if (init.serverInfo.name !== "pier") fallo("serverInfo.name=" + init.serverInfo.name);
const tools = (porId[2].result || {}).tools || [];
if (tools.length !== 26) fallo("tools=" + tools.length);
const nombres = tools.map((t) => t.name);
if (!nombres.every((n) => n.startsWith("pier_"))) fallo("tool no pier_*");
if (nombres.some((n) => n.startsWith("coolify_"))) fallo("queda coolify_*");
const malos = tools.filter((t) => !t.inputSchema || t.inputSchema.additionalProperties !== false);
if (malos.length > 0) fallo("sin additionalProperties:false: " + malos.map((t) => t.name).join(","));
const props = (n) => (tools.find((t) => t.name === n) || { inputSchema: { properties: {} } }).inputSchema.properties || {};
for (const n of ["pier_restart", "pier_health", "pier_backup", "pier_migrate"]) {
  for (const k of ["dry_run", "yes", "plan_hash"]) if (!(k in props(n))) fallo(n + " sin " + k);
}
for (const n of ["pier_import_db", "pier_restore_backup", "pier_migrate", "pier_failover"]) if (!("confirm" in props(n))) fallo(n + " sin confirm");
for (const n of ["pier_list_sites", "pier_view_logs", "pier_db_compare"]) if ("yes" in props(n)) fallo(n + " de lectura con yes");
const texto = (id) => { const r = porId[id].result || {}; return { t: ((r.content || [])[0] || {}).text || "", err: r.isError === true }; };
const list = texto(3);
if (list.err) fallo("list_sites isError: " + list.t);
const lv = JSON.parse(list.t);
if (lv.ok !== true || lv.tool !== "pier_list_sites" || lv.data.total !== 1 || lv.data.sites[0].name !== "blog") fallo("list_sites sobre: " + list.t);
if (list.t.includes("\n")) fallo("list_sites no compacto");
const errorTexto = (id) => { const r = texto(id); if (!r.err) fallo("id " + id + " debio ser error: " + r.t); return r.t; };
if (!errorTexto(4).includes("Bloqueado")) fallo("restart sin aprobacion: " + texto(4).t);
if (!errorTexto(6).includes("plan_hash")) fallo("plan_hash incorrecto: " + texto(6).t);
if (!errorTexto(7).includes("confirmacion tipada")) fallo("restore sin confirm: " + texto(7).t);
if (!errorTexto(8).includes("confirmacion tipada")) fallo("restore confirm incorrecto: " + texto(8).t);
if (!errorTexto(9).includes("desconocido")) fallo("parametro desconocido: " + texto(9).t);
if (!errorTexto(10).includes("no existe")) fallo("tool coolify_*: " + texto(10).t);
const plan = texto(5);
if (plan.err) fallo("dry_run isError: " + plan.t);
const pv = JSON.parse(plan.t);
if (pv.ok !== true || pv.dry_run !== true || !/^[0-9a-f]{64}$/.test(pv.plan_hash) || pv.args.site_name !== "blog") fallo("plan invalido: " + plan.t);
const recursos = (porId[11].result || {}).resources || [];
if (recursos.length !== 5 || !recursos.every((r) => r.uri.startsWith("pier://"))) fallo("recursos: " + recursos.length);
const leer = (id) => JSON.parse(((porId[id].result || {}).contents || [])[0].text || "null");
const estado = leer(12);
if (estado.configLoaded !== true || estado.tools !== 26 || estado.resources !== 5) fallo("status: " + JSON.stringify(estado));
const audit = leer(13);
if (audit.counts.destructive !== 4 || audit.tools.length !== 26) fallo("audit: " + JSON.stringify(audit.counts));
const sitios = leer(14);
if (!Array.isArray(sitios) || sitios.length !== 1 || sitios[0].name !== "blog") fallo("sites: " + JSON.stringify(sitios));
const cfg = leer(15);
if (cfg.coolify.apiToken !== "***" || JSON.stringify(cfg).includes("tok-prueba-1")) fallo("config filtra token");
console.log(tools.length + " tools pier_*, " + recursos.length + " recursos, " + Buffer.byteLength(crudo, "utf8") + " bytes");
' "$SANDBOX/mcp.out" 2>&1)"
MCP_NODE_RC=$?
if [ "$MCP_RC" -eq 0 ] && [ "$MCP_NODE_RC" -eq 0 ]; then
  ok "smoke MCP pier_*: $MCP_RESUMEN"
else
  fallo "smoke MCP pier_* (rc=$MCP_RC): $MCP_RESUMEN"
fi
rm -rf "$CERO/config"

# --- 4. Deploy pier-compose (PR-010) + pier-native (PR-011) + pier-migrate (PR-012) + pier-tenant (PR-013) ---
paso 4/6 "deploy pier-compose + pier-native + pier-migrate + pier-tenant (S4) + healthcheck + idempotencia + rollback"
source "$(dirname "$0")/canario-compose.sh"
e2e_pier_compose
source "$(dirname "$0")/canario-native.sh"
e2e_pier_native
source "$(dirname "$0")/canario-migrate.sh"
e2e_pier_migrate
source "$(dirname "$0")/canario-tenant.sh"
e2e_pier_tenant

# --- 5. Limpieza ------------------------------------------------------------
paso 5/6 "limpieza"
rm -rf "$SANDBOX"
if [ ! -d "$SANDBOX" ]; then
  ok "sandbox temporal eliminado"
else
  fallo "no se pudo eliminar $SANDBOX"
fi

# --- 6. Tiempo total --------------------------------------------------------
paso 6/6 "tiempo total"
TOTAL=$(( $(date +%s) - INICIO ))
if [ "$TOTAL" -le "$LIMITE_S" ]; then
  ok "${TOTAL}s <= ${LIMITE_S}s"
else
  fallo "${TOTAL}s > ${LIMITE_S}s"
fi

if [ "$FALLOS" -eq 0 ]; then
  echo "canario-v1 sandbox: OK (${TOTAL}s, pendientes: ${PENDIENTES})"
  exit 0
fi
echo "canario-v1 sandbox: FALLO (${FALLOS} fallos, ${TOTAL}s)"
exit 1
