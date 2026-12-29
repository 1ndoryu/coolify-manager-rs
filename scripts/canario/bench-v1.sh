#!/bin/bash
# bench-v1 — medicion de latencias L1..L7 y garantias S1..S6.
#
# Uso: scripts/canario/bench-v1.sh [--bin RUTA] [--out ARCHIVO]
# Corre en Linux (Colab) con el binario release; nunca toca la VPS de produccion.
# Imprime una tabla Markdown y un JSON con las cifras. Los items que aun no
# existen en el binario salen como "pendiente" con el PR que los activa.

set -uo pipefail

BIN="${PIER_BIN:-}"
OUT=""
while [ $# -gt 0 ]; do
  case "$1" in
    --bin) BIN="${2:-}"; shift 2 ;;
    --out) OUT="${2:-}"; shift 2 ;;
    *) echo "uso: $0 [--bin RUTA] [--out ARCHIVO]"; exit 2 ;;
  esac
done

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

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
CERO="$TMP/cero-config"
mkdir -p "$CERO"
export CERO

FECHA="$(date -u +%Y-%m-%d)"
COMMIT="$(git rev-parse --short HEAD 2>/dev/null || echo desconocido)"
HARDWARE="$(uname -s) $(uname -r) $(uname -m), $(nproc) vCPU, $(awk '/MemTotal/ {printf "%.1f GiB", $2/1048576}' /proc/meminfo)"
VERSION_TXT="$(cd "$CERO" && timeout 15 "$BIN" --version 2>/dev/null | tr -d '\r' | head -1)"

# --- L1: arranque --version (mediana de 3, ms) ------------------------------
L1="$(node -e '
const { spawnSync } = require("child_process");
const bin = process.argv[1];
const tiempos = [];
for (let i = 0; i < 3; i++) {
  const t0 = process.hrtime.bigint();
  const r = spawnSync(bin, ["--version"], { stdio: "ignore", cwd: process.env.CERO });
  const t1 = process.hrtime.bigint();
  if (r.status !== 0) process.exit(1);
  tiempos.push(Number(t1 - t0) / 1e6);
}
tiempos.sort((a, b) => a - b);
console.log(tiempos[1].toFixed(1));
' "$BIN" 2>/dev/null || echo "error")"

# --- L2: plan --dry-run --json (mediana de 3, ms; objetivo < 100 ms) --------
L2="$(node -e '
const { spawnSync } = require("child_process");
const bin = process.argv[1];
const tiempos = [];
for (let i = 0; i < 3; i++) {
  const t0 = process.hrtime.bigint();
  const r = spawnSync(bin, ["plan", "--dry-run", "--json"], { cwd: process.env.CERO });
  const t1 = process.hrtime.bigint();
  if (r.status !== 0) process.exit(1);
  JSON.parse(r.stdout.toString("utf8").trim());
  tiempos.push(Number(t1 - t0) / 1e6);
}
tiempos.sort((a, b) => a - b);
console.log(tiempos[1].toFixed(1));
' "$BIN" 2>/dev/null || echo "error")"

# --- S6: tamano de la salida JSON compacta del contrato ---------------------
S6_JSON_BYTES="$(cd "$CERO" && timeout 15 "$BIN" plan --dry-run --json 2>/dev/null | wc -c | tr -d ' ')"

# --- S1: fugas de secretos en salidas ---------------------------------------
(cd "$CERO" && timeout 15 "$BIN" --version >"$TMP/version.out" 2>"$TMP/version.err")
(cd "$CERO" && timeout 15 "$BIN" --help >"$TMP/help.out" 2>"$TMP/help.err")
printf '%s\n%s\n%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"bench-v1","version":"1.0"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  '{"jsonrpc":"2.0","id":3,"method":"metodo-inexistente"}' \
  | (cd "$CERO" && timeout 15 "$BIN" --mcp >"$TMP/mcp.out" 2>"$TMP/mcp.err")
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"no_existe","arguments":{}}}' \
  | (cd "$CERO" && timeout 15 "$BIN" --mcp >"$TMP/mcp-error.out" 2>"$TMP/mcp-error.err")
SECRETOS='-----BEGIN [A-Z ]*PRIVATE KEY-----|(password|passwd|apiToken|api_token|secret|token)["'"'"']?[[:space:]]*[:=][[:space:]]*["'"'"'][^"'"'"']{6,}|Bearer [A-Za-z0-9._-]{10,}|wandori|nakomi|kamples\.com|1ndoryu|66\.94\.100\.241|89\.117\.16\.170|[A-Za-z]:[\\/]+Users[\\/]'
S1="$(grep -rEoi "$SECRETOS" "$TMP/version.out" "$TMP/version.err" "$TMP/help.out" "$TMP/help.err" "$TMP/mcp.out" "$TMP/mcp.err" "$TMP/mcp-error.out" "$TMP/mcp-error.err" 2>/dev/null | wc -l | tr -d ' ')"

# --- S5: tamano del binario y RAM pico --------------------------------------
BIN_BYTES="$(stat -c %s "$BIN" 2>/dev/null || echo 0)"
S5_MB="$(awk -v b="$BIN_BYTES" 'BEGIN { printf "%.2f", b/1048576 }')"
S5_RSS_KB="n/d"
S5_RSS_NOTA='`--version`'
if [ -x /usr/bin/time ]; then
  S5_RSS_KB="$(/usr/bin/time -v "$BIN" --version 2>&1 >/dev/null | awk -F: '/Maximum resident set size/ { gsub(/ /, "", $2); print $2 }')"
fi
if [ -z "$S5_RSS_KB" ] || [ "$S5_RSS_KB" = "n/d" ]; then
  S5_RSS_NOTA='`--mcp` (VmHWM)'
  S5_RSS_KB="$(node -e '
const { spawn } = require("child_process");
const fs = require("fs");
const bin = process.argv[1];
const hijo = spawn(bin, ["--mcp"], { cwd: process.env.CERO, stdio: ["pipe", "ignore", "ignore"] });
let kb = "n/d";
const cerrar = () => {
  try {
    const st = fs.readFileSync("/proc/" + hijo.pid + "/status", "utf8");
    const m = st.match(/VmHWM:\s+(\d+)\s+kB/);
    if (m) kb = m[1];
  } catch (e) { console.error(e.message); }
  hijo.stdin.end();
};
setTimeout(cerrar, 400);
setTimeout(() => { hijo.kill(); console.log(kb); process.exit(0); }, 3000);
hijo.on("exit", () => { console.log(kb); process.exit(0); });
' "$BIN" 2>/dev/null || echo "n/d")"
fi

# --- S6: tamano de respuestas MCP -------------------------------------------
S6_TOOLS_BYTES="$(wc -c <"$TMP/mcp.out" | tr -d ' ')"
S6_INIT_BYTES="$(head -1 "$TMP/mcp.out" | wc -c | tr -d ' ')"
S6_TOOLS_TOKENS="$(( S6_TOOLS_BYTES / 4 ))"

# --- S4: aislamiento multi-tenant (2 tenants, 0 cruces entre ellos) ---------
S4="pendiente"
if "$BIN" tenant-audit --help >/dev/null 2>&1; then
  S4="$(bash -c '
    ok() { :; }
    fallo() { echo "$1" >&2; exit 1; }
    bloqueado() { :; }
    pendiente() { :; }
    BIN="$1"; SANDBOX="$2"; CERO="$3"
    source "$4"
    e2e_pier_tenant >/dev/null 2>&1 || exit 1
    cat "$SANDBOX/s4-crossings" 2>/dev/null || echo error
  ' _s4 "$BIN" "$TMP/s4" "$CERO" "$(dirname "$0")/canario-tenant.sh" 2>/dev/null || echo error)"
fi
S4_JSON="null"
case "$S4" in ''|*[!0-9]*) ;; *) S4_JSON="$S4" ;; esac

# --- Salida -----------------------------------------------------------------
{
  echo "## bench-v1 — linea base"
  echo ""
  echo "- fecha: $FECHA"
  echo "- commit: $COMMIT"
  echo "- hardware: $HARDWARE"
  echo "- binario: $VERSION_TXT ($S5_MB MB)"
  echo ""
  echo "| Metrica | Valor | Nota |"
  echo "|---|---|---|"
  echo "| L1 arranque \`--version\` | $L1 ms | mediana de 3, release |"
  echo "| L2 \`plan --dry-run --json\` | $L2 ms | mediana de 3, release (objetivo < 100 ms) |"
  echo "| L3 \`health\`/\`inspect\` remoto | pendiente | sin sandbox SSH (PR-014) |"
  echo "| L4 deploy \`pier-compose\` | pendiente | motor listo (PR-010); falta host Docker real (PR-014) |"
  echo "| L5 deploy \`pier-native\` | pendiente | pier-native listo (PR-011); falta host systemd real (PR-014) |"
  echo "| L6 rollback automatico | pendiente | pier-compose listo (PR-010); falta host Docker real (PR-014) |"
  echo "| L7 \`audit-security\` sandbox | pendiente | sin sandbox SSH (PR-014) |"
  echo "| S1 fugas de secretos | $S1 | salidas de --version/--help/--mcp |"
  echo "| S2 idempotencia 2a corrida | pendiente | pier-compose listo (PR-010); falta host Docker real (PR-014) |"
  echo "| S3 recuperacion tras fallo | pendiente | pier-compose listo (PR-010); falta host Docker real (PR-014) |"
  echo "| S4 aislamiento multi-tenant | $S4 | 2 tenants (acme nativo, globex compose), cruces entre tenants |"
  echo "| S5 tamano binario release | $S5_MB MB | $BIN_BYTES bytes |"
  echo "| S5 RAM pico cliente | $S5_RSS_KB KB | $S5_RSS_NOTA |"
  echo "| S5 overhead residente host | 0 procesos | sin daemon |"
  echo "| S6 MCP tools/list | $S6_TOOLS_BYTES bytes (~$S6_TOOLS_TOKENS tokens) | initialize+tools/list |"
  echo "| S6 MCP initialize | $S6_INIT_BYTES bytes | primera linea |"
  echo "| S6 \`--json\` plan | $S6_JSON_BYTES bytes | salida compacta del contrato |"
  echo ""
  echo '```json'
  echo "{\"fecha\":\"$FECHA\",\"commit\":\"$COMMIT\",\"hardware\":\"$HARDWARE\",\"binario\":\"$VERSION_TXT\",\"L1_ms\":\"$L1\",\"L2_ms\":\"$L2\",\"L3\":null,\"L4\":null,\"L5\":null,\"L6\":null,\"L7\":null,\"S1\":$S1,\"S2\":null,\"S3\":null,\"S4\":$S4_JSON,\"S5_binario_mb\":$S5_MB,\"S5_binario_bytes\":$BIN_BYTES,\"S5_rss_kb\":\"$S5_RSS_KB\",\"S5_overhead_host\":0,\"S6_tools_list_bytes\":$S6_TOOLS_BYTES,\"S6_tools_list_tokens\":$S6_TOOLS_TOKENS,\"S6_initialize_bytes\":$S6_INIT_BYTES,\"S6_json_bytes\":$S6_JSON_BYTES}"
  echo '```'
} | tee "${OUT:-/dev/stdout}"
