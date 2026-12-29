#!/bin/bash
# canario PR-013 — E2E multi-tenant en sandbox (se carga con `source` desde
# canario-sandbox.sh). Usa los helpers ok/fallo/bloqueado y BIN/SANDBOX/CERO.
#
# Dos tenants en el mismo host simulado: `acme` (sitio nativo blog) y `globex`
# (sitio compose tienda). Flujo: guardrail y plan -> tenant-provision (idempotente)
# -> deploy nativo/compose con --tenant -> tenant-audit (S4 = 0 cruces) ->
# controles negativos (permisos abiertos, unidad manipulada, disco excedido)
# -> auditoria limpia final. Deja el conteo de cruces en $SANDBOX/s4-crossings.

source "$(dirname "${BASH_SOURCE[0]}")/canario-tenant-shims.sh"

e2e_pier_tenant() {
if "$BIN" tenant-provision --help >/dev/null 2>&1; then
  local ROOT="$SANDBOX/troot" SHIM="$SANDBOX/tbin" ESTADO="$SANDBOX/tenant-state" ART="$SANDBOX/tart"
  local TENANT_DIR; TENANT_DIR="$(dirname "${BASH_SOURCE[0]}")"
  local CHECK="canario-tenant-check.js" MANIFEST="$SANDBOX/tenant.toml"
  local rc=0 check="" chk=0 cruces=0
  mkdir -p "$ROOT/etc/caddy/sites-enabled" "$ROOT/etc/caddy/sites-available" "$ROOT/etc/systemd/system" "$SHIM" "$ESTADO" "$ART"
  printf 'import sites-enabled/*.caddy\n' >"$ROOT/etc/caddy/Caddyfile"
  : >"$ESTADO/users"; : >"$ESTADO/groups"; : >"$ESTADO/own"; : >"$ESTADO/networks"
  : >"$ESTADO/containers"; : >"$ESTADO/caddy.reloads"
  instalar_shims_tenant "$SHIM"

  cat >"$ART/app-v1.js" <<'ART_V1'
#!/usr/bin/env node
const http = require("http");
const port = Number(process.env.PORT || 0);
http.createServer((req, res) => { res.writeHead(200, {"content-type": "text/plain"}); res.end("ok"); }).listen(port, "127.0.0.1");
ART_V1
  chmod +x "$ART/app-v1.js"

  cat >"$MANIFEST" <<'TOML'
version = 1

[[servers]]
name = "default"
host = "203.0.113.10"
user = "root"

[[sites]]
name = "blog"
server = "default"
runtime = "native"
domain = "blog.ejemplo.test"

[sites.native]
service_name = "pier-blog@.service"
release_dir = "/srv/native/blog"
binary = "app-v1.js"

[[sites]]
name = "tienda"
server = "default"
runtime = "compose"
domain = "tienda.ejemplo.test"

[sites.compose]
image = "app:1.0.0"
service = "app"

[[tenants]]
id = "acme"
name = "Acme"
cpu_pct = 150
memory_mb = 512
tasks_max = 128
disk_mb = 256
sites = ["blog"]

[[tenants]]
id = "globex"
name = "Globex"
cpu_pct = 100
memory_mb = 256
tasks_max = 64
disk_mb = 2
sites = ["tienda"]
TOML

  correr_check() {
    local modo="$1"; shift
    check="$(node "$TENANT_DIR/$CHECK" "$modo" "$@" 2>&1)"
    chk=$?
  }
  correr_script() {
    local script="$1" out="$2" extra="$3"
    env PIER_ROOT="$ROOT" PIER_FAKE_STATE="$ESTADO" PIER_HEALTH_RETRIES=10 PIER_HEALTH_INTERVAL=0.2 PATH="$SHIM:$PATH" $extra bash "$script" >"$out" 2>"$out.err"
    rc=$?
  }
  correr_auditoria() {
    env PIER_ROOT="$ROOT" PIER_FAKE_STATE="$ESTADO" PATH="$SHIM:$PATH" bash "$SANDBOX/t-audit.sh" >"$SANDBOX/t-audit-$1.out" 2>"$SANDBOX/t-audit-$1.err"
    rc=$?
  }

  # 1) Guardrail, plan verificable y rechazo de tenant ambiguo o inexistente.
  bloqueado "tenant-provision" "tenant-provision sin aprobacion" tenant-provision --target default --manifest "$MANIFEST" --tenant acme
  (cd "$CERO" && timeout 15 "$BIN" tenant-provision --target default --manifest "$MANIFEST" --tenant acme --dry-run --json >"$SANDBOX/t-plan.out" 2>"$SANDBOX/t-plan.err")
  rc=$?
  correr_check plan "$SANDBOX/t-plan.out" "$SANDBOX/t-plan.err"
  if [ "$rc" -eq 0 ] && [ "$chk" -eq 0 ]; then ok "tenant-provision --dry-run --json: $check"; else fallo "tenant-provision --dry-run --json (rc=$rc): $check"; fi
  (cd "$CERO" && timeout 15 "$BIN" tenant-provision --target default --manifest "$MANIFEST" --dry-run --json >"$SANDBOX/t-ambiguo.out" 2>/dev/null)
  rc=$?
  if [ "$rc" -eq 2 ] && grep -q 'indica --tenant' "$SANDBOX/t-ambiguo.out"; then ok "tenant ambiguo rechazado (rc=2)"; else fallo "tenant ambiguo debio rechazarse (rc=$rc)"; fi
  (cd "$CERO" && timeout 15 "$BIN" tenant-provision --target default --manifest "$MANIFEST" --tenant fantasma --print-script >"$SANDBOX/t-fantasma.out" 2>/dev/null)
  rc=$?
  if [ "$rc" -eq 2 ] && grep -q 'no declarado' "$SANDBOX/t-fantasma.out"; then ok "tenant inexistente rechazado (rc=2)"; else fallo "tenant inexistente debio rechazarse (rc=$rc)"; fi

  # 2) Aprovisionamiento idempotente de los dos tenants.
  for tid in acme globex; do
    (cd "$CERO" && timeout 15 "$BIN" tenant-provision --target default --manifest "$MANIFEST" --tenant "$tid" --print-script >"$SANDBOX/t-prov-$tid.sh" 2>/dev/null)
    correr_script "$SANDBOX/t-prov-$tid.sh" "$SANDBOX/t-prov-$tid.out" ""
    if [ "$rc" -eq 0 ] && grep -qx 'TENANT_STATUS=provisioned' "$SANDBOX/t-prov-$tid.out" && grep -qx "USER=pier-t-$tid" "$SANDBOX/t-prov-$tid.out"; then
      ok "tenant-provision $tid: provisioned"
    else
      fallo "tenant-provision $tid (rc=$rc): $(head -3 "$SANDBOX/t-prov-$tid.out.err" | tr '\n' ' ')"
    fi
    correr_script "$SANDBOX/t-prov-$tid.sh" "$SANDBOX/t-prov-$tid-2.out" ""
    if [ "$rc" -eq 0 ] && grep -qx 'TENANT_STATUS=unchanged' "$SANDBOX/t-prov-$tid-2.out"; then
      ok "tenant-provision $tid idempotente: unchanged"
    else
      fallo "tenant-provision $tid 2a corrida (rc=$rc)"
    fi
  done

  # 3) Deploy nativo del sitio de acme con usuario y slice del tenant.
  (cd "$CERO" && timeout 15 "$BIN" native-deploy --target default --site blog --domain blog.ejemplo.test --artifact "$ART/app-v1.js" --health-path /salud --env APP_ENV=produccion --tenant acme --print-script >"$SANDBOX/t-native.sh" 2>"$SANDBOX/t-native.print.err")
  rc=$?
  local rid; rid="$(sed -n "s/^release_id='\([0-9a-f]\{12\}\)'$/\1/p" "$SANDBOX/t-native.sh" | head -1)"
  if [ "$rc" -eq 0 ] && [ -n "$rid" ]; then
    mkdir -p "$ROOT/srv/tenants/acme/sites/blog/incoming"
    cp "$ART/app-v1.js" "$ROOT/srv/tenants/acme/sites/blog/incoming/$rid"
    correr_script "$SANDBOX/t-native.sh" "$SANDBOX/t-native.out" ""
    local unit="$ROOT/etc/systemd/system/pier-blog@.service"
    if [ "$rc" -eq 0 ] && grep -qx 'DEPLOY_STATUS=deployed' "$SANDBOX/t-native.out" && grep -qx 'HEALTH=ok' "$SANDBOX/t-native.out" \
      && grep -qx 'User=pier-t-acme' "$unit" && grep -qx 'Group=pier-t-acme' "$unit" \
      && grep -qx 'Slice=pier-t-acme.slice' "$unit" \
      && grep -qx "ReadWritePaths=$ROOT/srv/tenants/acme/data/blog" "$unit" \
      && grep -q "^$ROOT/srv/tenants/acme/data/blog pier-t-acme$" "$ESTADO/own"; then
      ok "native-deploy --tenant acme: unit con User/Slice/ReadWritePaths del tenant y health ok"
    else
      fallo "native-deploy --tenant acme (rc=$rc): $(grep -E 'REASON|DEPLOY_STATUS' "$SANDBOX/t-native.out" | tr '\n' ' ')"
    fi
  else
    fallo "native-deploy --tenant acme no genero script (rc=$rc)"
  fi

  # 4) Deploy compose del sitio de globex en la red aislada del tenant.
  (cd "$CERO" && timeout 15 "$BIN" compose-deploy --target default --site tienda --domain tienda.ejemplo.test --image app:1.0.0 --container-port 8080 --health-path /salud --tenant globex --print-script >"$SANDBOX/t-compose.sh" 2>"$SANDBOX/t-compose.print.err")
  rc=$?
  if [ "$rc" -eq 0 ]; then
    correr_script "$SANDBOX/t-compose.sh" "$SANDBOX/t-compose.out" ""
    local yml="$ROOT/srv/tenants/globex/sites/tienda/current/compose.yml"
    if [ "$rc" -eq 0 ] && grep -qx 'DEPLOY_STATUS=deployed' "$SANDBOX/t-compose.out" && grep -qx 'HEALTH=ok' "$SANDBOX/t-compose.out" \
      && grep -qx '    name: pier-t-globex' "$yml" && grep -qx '    external: true' "$yml" \
      && grep -q 'pier.tenant: "globex"' "$yml" && grep -q ' pier-t-globex$' "$ESTADO/containers"; then
      ok "compose-deploy --tenant globex: compose.yml con red pier-t-globex, label y health ok"
    else
      fallo "compose-deploy --tenant globex (rc=$rc): $(grep -E 'REASON|DEPLOY_STATUS' "$SANDBOX/t-compose.out" | tr '\n' ' ')"
    fi
  else
    fallo "compose-deploy --tenant globex no genero script (rc=$rc)"
  fi

  # 5) Auditoria limpia: S4 = 0 cruces entre los dos tenants.
  (cd "$CERO" && timeout 15 "$BIN" tenant-audit --target default --manifest "$MANIFEST" --print-script >"$SANDBOX/t-audit.sh" 2>"$SANDBOX/t-audit.print.err")
  rc=$?
  if [ "$rc" -eq 0 ]; then
    correr_auditoria 1
    correr_check audit-ok "$SANDBOX/t-audit-1.out"
    if [ "$rc" -eq 0 ] && [ "$chk" -eq 0 ]; then
      ok "tenant-audit: $check"
    else
      fallo "tenant-audit limpia (rc=$rc): $check"
    fi
  else
    fallo "tenant-audit no genero script (rc=$rc)"
  fi

  # 6) Controles negativos: permisos abiertos, unidad manipulada y disco excedido.
  chmod 755 "$ROOT/srv/tenants/globex"
  correr_auditoria 2
  correr_check audit-cruce "$SANDBOX/t-audit-2.out" acceso_cruzado
  local chk1=$chk
  check="$(node "$TENANT_DIR/$CHECK" audit-cruce "$SANDBOX/t-audit-2.out" permisos_abiertos 2>&1)"
  chk=$?
  if [ "$chk1" -eq 0 ] && [ "$chk" -eq 0 ]; then ok "control negativo permisos 755: acceso cruzado y permisos abiertos detectados"; else fallo "control negativo permisos: $check"; fi
  chmod 750 "$ROOT/srv/tenants/globex"

  sed -i 's/^User=pier-t-acme$/User=pier-blog/' "$ROOT/etc/systemd/system/pier-blog@.service"
  correr_auditoria 3
  correr_check audit-cruce "$SANDBOX/t-audit-3.out" unidad_cruzada
  if [ "$chk" -eq 0 ]; then ok "control negativo unidad manipulada: $check"; else fallo "control negativo unidad: $check"; fi
  sed -i 's/^User=pier-blog$/User=pier-t-acme/' "$ROOT/etc/systemd/system/pier-blog@.service"

  mkdir -p "$ROOT/srv/tenants/globex/data/tienda"
  head -c 3145728 /dev/zero >"$ROOT/srv/tenants/globex/data/tienda/relleno.bin"
  correr_auditoria 4
  correr_check audit-disk "$SANDBOX/t-audit-4.out"
  if [ "$chk" -eq 0 ]; then ok "control negativo disco excedido: $check"; else fallo "control negativo disco: $check"; fi
  rm -f "$ROOT/srv/tenants/globex/data/tienda/relleno.bin"

  # 7) Auditoria final limpia: S4 = 0 cruces entre 2 tenants.
  correr_auditoria 5
  correr_check audit-ok "$SANDBOX/t-audit-5.out"
  if [ "$rc" -eq 0 ] && [ "$chk" -eq 0 ]; then
    cruces="$(grep -c '^CROSSING ' "$SANDBOX/t-audit-5.out" || true)"
    printf '%s' "$cruces" >"$SANDBOX/s4-crossings"
    ok "multi-tenant S4=$cruces: $check"
  else
    fallo "tenant-audit final (rc=$rc): $check"
  fi
  (cd "$CERO" && timeout 15 "$BIN" tenant-audit --target default --manifest "$MANIFEST" --tenant globex --print-script >"$SANDBOX/t-audit-globex.sh" 2>/dev/null)
  if grep -q 'AUDIT_TENANT globex' "$SANDBOX/t-audit-globex.sh" && ! grep -q 'AUDIT_TENANT acme' "$SANDBOX/t-audit-globex.sh"; then
    ok "tenant-audit --tenant globex filtra un solo tenant"
  else
    fallo "tenant-audit --tenant globex no filtro el tenant"
  fi
fi
}
