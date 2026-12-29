#!/bin/bash
# canario-v1 — nivel local determinista (<= 45 s).
#
# Perfil publico cero-config + tests acotados + sentinela check.
# Uso:
#   scripts/canario/canario-local.sh [filtro_tests]
# Variables:
#   PIER_BIN         ruta al binario a probar (si falta, busca en target/)
#   CANARIO_FILTRO   filtro de tests (si falta, usa el argumento o "config")
#
# Sale con 0 solo si no hay fallos y el total es <= 45 s.

set -uo pipefail

RAIZ="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$RAIZ" || { echo "FALLO: no existe $RAIZ"; exit 1; }

LIMITE_S=45
INICIO=$(date +%s)
FALLOS=0
PENDIENTES=0
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

ok() { printf '  OK        %s\n' "$1"; }
fallo() { printf '  FALLO     %s\n' "$1"; FALLOS=$((FALLOS + 1)); }
pendiente() { printf '  PENDIENTE %s\n' "$1"; PENDIENTES=$((PENDIENTES + 1)); }
paso() { printf '[%s] %s\n' "$1" "$2"; }

# --- 1. Binario -------------------------------------------------------------
paso 1/5 "binario"
BIN="${PIER_BIN:-}"
if [ -z "$BIN" ]; then
  for cand in \
    target/release/pier.exe target/release/pier \
    target/release/coolify-manager.exe target/release/coolify-manager \
    target/debug/pier.exe target/debug/pier \
    target/debug/coolify-manager.exe target/debug/coolify-manager \
    "${HOME:-/nonexistent}/bin/pier.exe" "${HOME:-/nonexistent}/bin/coolify-manager.exe"; do
    if [ -x "$cand" ]; then BIN="$cand"; break; fi
  done
fi
if [ -z "$BIN" ] || [ ! -x "$BIN" ]; then
  echo "FALLO: binario no encontrado (compila con 'sentinela cargo build' o define PIER_BIN)"
  exit 1
fi
case "$BIN" in
  /*|[A-Za-z]:*) ;;
  *) BIN="$RAIZ/$BIN" ;;
esac
ok "$BIN"

# --- 2. Perfil cero-config --------------------------------------------------
paso 2/5 "perfil cero-config (sin settings.json ni .env)"
CERO="$TMP/cero-config"
mkdir -p "$CERO"

(cd "$CERO" && timeout 15 "$BIN" --version >"$TMP/version.out" 2>"$TMP/version.err")
VERSION_RC=$?
VERSION_TXT="$(tr -d '\r' <"$TMP/version.out" | head -1)"
if [ "$VERSION_RC" -eq 0 ] && printf '%s' "$VERSION_TXT" | grep -qE '^[a-z][a-z0-9-]* [0-9]+\.[0-9]+\.[0-9]+'; then
  ok "--version: $VERSION_TXT"
else
  fallo "--version (rc=$VERSION_RC, salida='$VERSION_TXT')"
fi

(cd "$CERO" && timeout 15 "$BIN" --help >"$TMP/help.out" 2>"$TMP/help.err")
HELP_RC=$?
if [ "$HELP_RC" -eq 0 ] && grep -q 'Usage:' "$TMP/help.out"; then
  ok "--help ($(wc -l <"$TMP/help.out" | tr -d ' ') lineas)"
else
  fallo "--help (rc=$HELP_RC)"
fi

printf '%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"canario-v1","version":"1.0"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | (cd "$CERO" && timeout 15 "$BIN" --mcp >"$TMP/mcp.out" 2>"$TMP/mcp.err")
MCP_RC=$?
MCP_RESUMEN="$(node -e '
const fs = require("fs");
const crudo = fs.readFileSync(0, "utf8");
const lineas = crudo.split(/\r?\n/).filter((l) => l.trim().length > 0);
if (lineas.length < 2) { console.error("lineas JSON-RPC insuficientes: " + lineas.length); process.exit(1); }
let init;
let lista;
try { init = JSON.parse(lineas[0]); lista = JSON.parse(lineas[1]); } catch (e) { console.error("JSON invalido: " + e.message); process.exit(1); }
const r0 = init.result || {};
const r1 = lista.result || {};
const tools = Array.isArray(r1.tools) ? r1.tools : [];
if (!r0.protocolVersion || !r0.serverInfo || !r0.serverInfo.name) { console.error("initialize sin protocolVersion/serverInfo"); process.exit(1); }
if (tools.length < 1) { console.error("tools/list vacio"); process.exit(1); }
const malos = tools.filter((t) => !t || typeof t.name !== "string" || !t.name || typeof t.inputSchema !== "object" || t.inputSchema === null);
if (malos.length > 0) { console.error("tools sin name/inputSchema: " + malos.length); process.exit(1); }
console.log(tools.length + " tools, " + Buffer.byteLength(crudo, "utf8") + " bytes");
' <"$TMP/mcp.out" 2>&1)"
MCP_NODE_RC=$?
if [ "$MCP_RC" -eq 0 ] && [ "$MCP_NODE_RC" -eq 0 ]; then
  ok "--mcp tools/list: $MCP_RESUMEN"
else
  fallo "--mcp tools/list (rc=$MCP_RC): $MCP_RESUMEN"
fi

PRIVADOS='wandori|nakomi|kamples\.com|1ndoryu|66\.94\.100\.241|89\.117\.16\.170|[A-Za-z]:[\\/]+Users[\\/]'
HITS="$(grep -rEoi "$PRIVADOS" "$TMP/version.out" "$TMP/help.out" "$TMP/mcp.out" "$TMP/mcp.err" 2>/dev/null | sort -u | head -5 | tr '\n' ' ')"
if [ -z "$HITS" ]; then
  ok "sin menciones privadas en salidas"
else
  fallo "menciones privadas en salidas: $HITS"
fi

if "$BIN" validate --help >/dev/null 2>&1; then
  printf 'version = 1\n' >"$CERO/pier.toml"
  if (cd "$CERO" && timeout 15 "$BIN" validate pier.toml >/dev/null 2>&1); then
    ok "pier.toml valido aceptado"
  else
    fallo "pier.toml valido rechazado"
  fi
  if (cd "$CERO" && timeout 15 "$BIN" validate --json pier.toml >"$TMP/val.out" 2>&1) && node -e 'const v=JSON.parse(require("fs").readFileSync(0,"utf8"));process.exit(v.ok===true&&v.command==="validate"&&v.version===1&&v.sites===0?0:1)' <"$TMP/val.out"; then
    ok "validate --json sobre valido"
  else
    fallo "validate --json sobre valido"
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

if "$BIN" plan --help >/dev/null 2>&1; then
  (cd "$CERO" && timeout 15 "$BIN" plan --dry-run --json >"$TMP/plan.out" 2>"$TMP/plan.err")
  PLAN_RC=$?
  PLAN_JSON_RC=1
  if [ "$PLAN_RC" -eq 0 ]; then
    node -e 'const fs=require("fs");try{JSON.parse(fs.readFileSync(0,"utf8"));process.exit(0)}catch(e){console.error(e.message);process.exit(1)}' <"$TMP/plan.out"
    PLAN_JSON_RC=$?
  fi
  if [ "$PLAN_RC" -eq 0 ] && [ "$PLAN_JSON_RC" -eq 0 ]; then
    if grep -q 'settings.json' "$TMP/plan.out"; then
      fallo "plan --dry-run --json menciona settings.json"
    else
      ok "plan --dry-run --json valido ($(wc -c <"$TMP/plan.out" | tr -d ' ') bytes)"
    fi
  else
    fallo "plan --dry-run --json (rc=$PLAN_RC)"
  fi
else
  pendiente "plan --dry-run --json (PR-007: subcomando plan aun no existe)"
fi

# --- 3. Sentinela check -----------------------------------------------------
paso 3/5 "sentinela check"
CHECK_SALIDA="$(sentinela check 2>&1)"
CHECK_RC=$?
if [ "$CHECK_RC" -eq 0 ] && printf '%s' "$CHECK_SALIDA" | grep -q '^OK'; then
  ok "sentinela check"
else
  fallo "sentinela check (rc=$CHECK_RC): $(printf '%s' "$CHECK_SALIDA" | tail -2 | tr '\n' ' ')"
fi

# --- 4. Tests acotados ------------------------------------------------------
paso 4/5 "tests acotados"
FILTRO="${1:-${CANARIO_FILTRO:-config}}"
sentinela cargo test "$FILTRO" >"$TMP/test.log" 2>&1
TEST_RC=$?
RESUMEN_TEST="$(grep -a 'test result:' "$TMP/test.log" | head -1 | tr -d '\r')"
if [ "$TEST_RC" -eq 0 ] && printf '%s' "$RESUMEN_TEST" | grep -q 'test result: ok'; then
  ok "tests '$FILTRO': $RESUMEN_TEST"
else
  fallo "tests '$FILTRO' (rc=$TEST_RC): $(tail -3 "$TMP/test.log" | tr -d '\r' | tr '\n' ' ' | cut -c1-200)"
fi

# --- 5. Tiempo total --------------------------------------------------------
paso 5/5 "tiempo total"
TOTAL=$(( $(date +%s) - INICIO ))
if [ "$TOTAL" -le "$LIMITE_S" ]; then
  ok "${TOTAL}s <= ${LIMITE_S}s"
else
  fallo "${TOTAL}s > ${LIMITE_S}s"
fi

if [ "$FALLOS" -eq 0 ]; then
  echo "canario-v1 local: OK (${TOTAL}s, pendientes: ${PENDIENTES})"
  exit 0
fi
echo "canario-v1 local: FALLO (${FALLOS} fallos, ${TOTAL}s)"
exit 1
