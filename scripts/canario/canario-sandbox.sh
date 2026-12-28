#!/bin/bash
# canario-v1 — nivel sandbox efimero (<= 120 s).
#
# Corre en un Linux efimero aislado (Colab: `sentinela run --colab -- bash
# scripts/canario/canario-sandbox.sh`), nunca contra la VPS de produccion.
# Cubre: perfil cero-config en Linux + deploy + healthcheck + 2a ejecucion
# idempotente + fallo inyectado con rollback automatico + limpieza.
# Los pasos de deploy/healthcheck/idempotencia/rollback quedan PENDIENTES
# mientras no existan los motores (PR-010 pier-compose, PR-011 pier-native).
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

printf '%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"canario-v1","version":"1.0"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  | (cd "$CERO" && timeout 15 "$BIN" --mcp >"$SANDBOX/mcp.out" 2>"$SANDBOX/mcp.err")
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
' <"$SANDBOX/mcp.out" 2>&1)"
MCP_NODE_RC=$?
if [ "$MCP_RC" -eq 0 ] && [ "$MCP_NODE_RC" -eq 0 ]; then
  ok "--mcp tools/list: $MCP_RESUMEN"
else
  fallo "--mcp tools/list (rc=$MCP_RC): $MCP_RESUMEN"
fi

# --- 4. Deploy + healthcheck + idempotencia + rollback ----------------------
paso 4/6 "deploy + healthcheck + idempotencia + rollback"
pendiente "deploy pier-compose + healthcheck (PR-010: motor aun no existe)"
pendiente "deploy pier-native + proxy TLS (PR-011: motor aun no existe)"
pendiente "2a ejecucion idempotente (PR-010/PR-011)"
pendiente "fallo inyectado + rollback automatico (PR-010/PR-011)"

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
