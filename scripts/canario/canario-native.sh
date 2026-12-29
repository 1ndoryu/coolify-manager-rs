#!/bin/bash
# canario PR-011 — E2E del motor pier-native en sandbox (se carga con `source`
# desde canario-sandbox.sh). Usa los helpers ok/fallo/pendiente/bloqueado y las
# variables BIN, SANDBOX y CERO del canario principal.
#
# El sandbox no trae systemd ni Caddy reales ni root: shims de
# useradd/id/chown/systemctl/caddy emulan el host (systemctl arranca el binario
# real del release con el entorno de su .env) y el script remoto del motor se
# ejecuta tal cual con PIER_ROOT apuntando al sandbox.

e2e_pier_native() {
if "$BIN" native-deploy --help >/dev/null 2>&1; then
  ROOT="$SANDBOX/nroot"
  SHIM="$SANDBOX/nbin"
  ESTADO="$SANDBOX/native-state"
  ART="$SANDBOX/artefactos"
  mkdir -p "$ROOT/etc/caddy/sites-enabled" "$ROOT/etc/caddy/sites-available" "$SHIM" "$ESTADO" "$ART"
  printf 'import sites-enabled/*.caddy\n' >"$ROOT/etc/caddy/Caddyfile"
  : >"$ESTADO/users"
  : >"$ESTADO/enabled"
  : >"$ESTADO/caddy.reloads"

  # Artefactos reales: scripts node con shebang que sirven HTTP en $PORT.
  cat >"$ART/app-v1.js" <<'ART_V1'
#!/usr/bin/env node
const http = require("http");
const port = Number(process.env.PORT || 0);
http.createServer((req, res) => { res.writeHead(200, {"content-type": "text/plain"}); res.end("ok v1"); }).listen(port, "127.0.0.1");
ART_V1
  cat >"$ART/app-v2.js" <<'ART_V2'
#!/usr/bin/env node
const http = require("http");
const port = Number(process.env.PORT || 0);
http.createServer((req, res) => { res.writeHead(200, {"content-type": "text/plain"}); res.end("ok v2"); }).listen(port, "127.0.0.1");
ART_V2
  cat >"$ART/app-v3.js" <<'ART_V3'
#!/usr/bin/env node
const http = require("http");
const port = Number(process.env.PORT || 0);
http.createServer((req, res) => { res.writeHead(200, {"content-type": "text/plain"}); res.end("ok v3"); }).listen(port, "127.0.0.1");
ART_V3
  cat >"$ART/app-roto.js" <<'ART_ROTO'
#!/usr/bin/env node
const http = require("http");
const port = Number(process.env.PORT || 0);
http.createServer((req, res) => { res.writeHead(500, {"content-type": "text/plain"}); res.end("roto"); }).listen(port, "127.0.0.1");
ART_ROTO
  chmod +x "$ART"/*.js

  # Shims del host: sin root no se puede useradd/chown ni hay systemd PID 1.
  cat >"$SHIM/useradd" <<'SHIM_USERADD'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
usuario=""
for arg in "$@"; do usuario="$arg"; done
echo "$usuario" >>"$STATE/users"
exit 0
SHIM_USERADD

  cat >"$SHIM/id" <<'SHIM_ID'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
if [ "$#" -eq 1 ] && grep -qx "$1" "$STATE/users" 2>/dev/null; then exit 0; fi
exec /usr/bin/id "$@"
SHIM_ID

  cat >"$SHIM/chown" <<'SHIM_CHOWN'
#!/bin/bash
exit 0
SHIM_CHOWN

  cat >"$SHIM/caddy" <<'SHIM_CADDY'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
case "$1" in
  validate)
    cfg=""; shift
    while [ $# -gt 0 ]; do case "$1" in --config) cfg="$2"; shift 2 ;; *) shift ;; esac; done
    if [ "${PIER_FAKE_FAIL_CADDY_VALIDATE:-0}" = "1" ]; then echo "caddy shim: validate inyectado" >&2; exit 1; fi
    for f in "$(dirname "$cfg")/sites-enabled"/*.caddy; do
      [ -f "$f" ] || continue
      grep -q 'reverse_proxy' "$f" || { echo "caddy shim: $f sin reverse_proxy" >&2; exit 1; }
      abre=$(grep -c '{' "$f"); cierra=$(grep -c '}' "$f")
      [ "$abre" = "$cierra" ] || { echo "caddy shim: llaves desbalanceadas en $f" >&2; exit 1; }
    done
    exit 0
    ;;
  reload)
    if [ "${PIER_FAKE_FAIL_CADDY:-0}" = "1" ]; then echo "caddy shim: reload inyectado" >&2; exit 1; fi
    echo "reload" >>"$STATE/caddy.reloads"
    exit 0
    ;;
  *) echo "caddy shim: comando no soportado '$1'" >&2; exit 1 ;;
esac
SHIM_CADDY

  cat >"$SHIM/systemctl" <<'SHIM_SYSTEMCTL'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
ROOT="${PIER_ROOT:?}"
accion="${1:-}"; shift || true
case "$accion" in
  daemon-reload) exit 0 ;;
  enable|disable)
    inst="${1:-}"
    if [ "$accion" = "enable" ]; then
      echo "$inst" >>"$STATE/enabled"
    else
      grep -vx "$inst" "$STATE/enabled" >"$STATE/enabled.tmp" 2>/dev/null || true
      mv -f "$STATE/enabled.tmp" "$STATE/enabled" 2>/dev/null || true
    fi
    exit 0
    ;;
  reload)
    if [ "${PIER_FAKE_FAIL_CADDY:-0}" = "1" ]; then exit 1; fi
    echo "reload" >>"$STATE/caddy.reloads"
    exit 0
    ;;
  start)
    inst="${1:-}"
    site="${inst%%@*}"; site="${site#pier-}"
    resto="${inst#*@}"; inst_id="${resto%.service}"
    unit="$ROOT/etc/systemd/system/pier-${site}@.service"
    [ -f "$unit" ] || { echo "systemctl shim: falta $unit" >&2; exit 1; }
    exec_start="$(sed -n 's/^ExecStart=//p' "$unit" | head -1 | sed "s/%i/$inst_id/g")"
    env_file="$(sed -n 's/^EnvironmentFile=//p' "$unit" | head -1 | sed "s/%i/$inst_id/g")"
    [ -x "$exec_start" ] || { echo "systemctl shim: ExecStart no ejecutable: $exec_start" >&2; exit 1; }
    [ -f "$env_file" ] || { echo "systemctl shim: falta EnvironmentFile: $env_file" >&2; exit 1; }
    if [ -f "$STATE/unit-$inst.pid" ]; then kill "$(cat "$STATE/unit-$inst.pid")" 2>/dev/null || true; fi
    ( set -a; . "$env_file"; set +a; exec "$exec_start" ) >/dev/null 2>&1 &
    echo $! >"$STATE/unit-$inst.pid"
    exit 0
    ;;
  stop)
    inst="${1:-}"
    if [ -f "$STATE/unit-$inst.pid" ]; then
      kill "$(cat "$STATE/unit-$inst.pid")" 2>/dev/null || true
      rm -f "$STATE/unit-$inst.pid"
    fi
    exit 0
    ;;
  is-active)
    inst="${1:-}"
    if [ -f "$STATE/unit-$inst.pid" ] && kill -0 "$(cat "$STATE/unit-$inst.pid")" 2>/dev/null; then
      echo active; exit 0
    fi
    echo inactive; exit 3
    ;;
  *) echo "systemctl shim: accion no soportada '$accion'" >&2; exit 1 ;;
esac
SHIM_SYSTEMCTL
  chmod +x "$SHIM/useradd" "$SHIM/id" "$SHIM/chown" "$SHIM/caddy" "$SHIM/systemctl"

  # 4c. Guardrail y contrato: mutacion bloqueada sin aprobacion, plan verificable
  # y rechazo de artefactos inexistentes.
  bloqueado "native-deploy" "native-deploy sin aprobacion" native-deploy --target default --site blog --domain blog.ejemplo.test --artifact "$ART/app-v1.js" --health-path /salud

  (cd "$CERO" && timeout 15 "$BIN" native-deploy --target default --site blog --domain blog.ejemplo.test --artifact "$ART/app-v1.js" --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --dry-run --json >"$SANDBOX/native-plan.out" 2>"$SANDBOX/native-plan.err")
  NATIVE_PLAN_RC=$?
  NATIVE_PLAN_CHECK="$(node -e '
const fs = require("fs");
const plan = JSON.parse(fs.readFileSync(process.argv[1], "utf8").trim());
const err = fs.readFileSync(process.argv[2], "utf8");
if (plan.kind !== "plan" || plan.actions.length !== 4 || plan.changes !== 4) { console.error("plan inesperado: " + JSON.stringify(plan).slice(0, 120)); process.exit(1); }
if (!/^[0-9a-f]{64}$/.test(plan.plan_hash)) { console.error("plan_hash invalido"); process.exit(1); }
if (JSON.stringify(plan).includes("clave-db-1")) { console.error("plan filtra entorno"); process.exit(1); }
if (!/plan_hash: [0-9a-f]{64}/.test(err)) { console.error("stderr sin plan_hash: " + err.slice(0, 80)); process.exit(1); }
console.log(plan.actions.length + " acciones, hash " + plan.plan_hash.slice(0, 12));
' "$SANDBOX/native-plan.out" "$SANDBOX/native-plan.err" 2>&1)"
  NATIVE_PLAN_NODE_RC=$?
  if [ "$NATIVE_PLAN_RC" -eq 0 ] && [ "$NATIVE_PLAN_NODE_RC" -eq 0 ]; then
    ok "native-deploy --dry-run --json: $NATIVE_PLAN_CHECK"
  else
    fallo "native-deploy --dry-run --json (rc=$NATIVE_PLAN_RC): $NATIVE_PLAN_CHECK"
  fi

  (cd "$CERO" && timeout 15 "$BIN" native-deploy --target default --site blog --domain blog.ejemplo.test --artifact "$ART/no-existe" --health-path /salud --dry-run --json >"$SANDBOX/native-missing.out" 2>/dev/null)
  NATIVE_MISSING_RC=$?
  if [ "$NATIVE_MISSING_RC" -eq 2 ] && grep -q 'artefacto' "$SANDBOX/native-missing.out"; then
    ok "artefacto inexistente rechazado (rc=2)"
  else
    fallo "artefacto inexistente debio rechazarse (rc=$NATIVE_MISSING_RC)"
  fi

  # 4d. E2E del motor: 6 deploys sobre el script real con shims.
  ejecutar_deploy() {
    local etiqueta="$1" artefacto="$2" extra="$3"
    local script="$SANDBOX/native-$etiqueta.sh"
    (cd "$CERO" && timeout 15 "$BIN" native-deploy --target default --site blog --domain blog.ejemplo.test --artifact "$artefacto" --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --print-script >"$script" 2>"$SANDBOX/native-$etiqueta.print.err")
    local rc=$?
    if [ "$rc" -ne 0 ]; then echo "rc=$rc" >"$SANDBOX/native-$etiqueta.out"; return; fi
    local rid; rid="$(sed -n "s/^release_id='\([0-9a-f]\{12\}\)'$/\1/p" "$script" | head -1)"
    mkdir -p "$ROOT/srv/native/blog/incoming"
    cp "$artefacto" "$ROOT/srv/native/blog/incoming/$rid"
    env PIER_ROOT="$ROOT" PIER_FAKE_STATE="$ESTADO" PIER_HEALTH_RETRIES=10 PIER_HEALTH_INTERVAL=0.2 PATH="$SHIM:$PATH" $extra bash "$script" >"$SANDBOX/native-$etiqueta.out" 2>"$SANDBOX/native-$etiqueta.err"
    echo "rc=$?" >>"$SANDBOX/native-$etiqueta.out"
  }
  # Foto del estado tras cada deploy: current, caddy, recargas, unidades, enabled y health.
  snapshot() {
    local n="$1"
    local dir="$SANDBOX/nsnap-$n"
    mkdir -p "$dir"
    local cur; cur="$(readlink -f "$ROOT/srv/native/blog/current" 2>/dev/null || true)"
    printf '%s' "$cur" >"$dir/current"
    cp "$ROOT/etc/caddy/sites-enabled/blog.caddy" "$dir/caddy" 2>/dev/null || true
    cp "$ESTADO/caddy.reloads" "$dir/reloads" 2>/dev/null || true
    cp "$ESTADO/enabled" "$dir/enabled" 2>/dev/null || true
    cp "$ESTADO/users" "$dir/users" 2>/dev/null || true
    ls "$ESTADO" >"$dir/estado"
    local port; port="$(sed -n 's/^PIER_RELEASE_PORT=//p' "$cur/release.env" 2>/dev/null | head -1)"
    printf '%s' "$port" >"$dir/port"
    curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$port/salud" >"$dir/health" 2>/dev/null || true
  }
  ejecutar_deploy 1 "$ART/app-v1.js" ""
  snapshot 1
  ejecutar_deploy 2 "$ART/app-v1.js" ""
  snapshot 2
  ejecutar_deploy 3 "$ART/app-v2.js" ""
  snapshot 3
  ejecutar_deploy 4 "$ART/app-roto.js" ""
  snapshot 4
  ejecutar_deploy 5 "$ART/app-v2.js" ""
  snapshot 5
  ejecutar_deploy 6 "$ART/app-v3.js" "PIER_FAKE_FAIL_CADDY=1"
  snapshot 6

  NATIVE_E2E_RESUMEN="$(node -e '
const fs = require("fs");
const path = require("path");
const http = require("http");
const sandbox = process.argv[1];
const root = process.argv[2];
const leer = (p) => fs.readFileSync(p, "utf8");
const kv = (p) => {
  const out = {};
  for (const l of leer(p).split(/\r?\n/)) {
    const i = l.indexOf("=");
    if (i > 0) out[l.slice(0, i)] = l.slice(i + 1);
  }
  return out;
};
const fallo = (m) => { console.error(m); process.exit(1); };
const rc = (n) => {
  const v = kv(path.join(sandbox, "native-" + n + ".out"));
  if (v.rc !== "0") fallo("deploy " + n + " rc=" + v.rc + " " + leer(path.join(sandbox, "native-" + n + ".err")).slice(0, 200));
  return v;
};
const snap = (n) => {
  const dir = path.join(sandbox, "nsnap-" + n);
  const opt = (f) => fs.existsSync(path.join(dir, f)) ? leer(path.join(dir, f)) : "";
  return {
    current: opt("current"),
    caddy: opt("caddy"),
    reloads: opt("reloads").trim().split("\n").filter(Boolean).length,
    enabled: opt("enabled").split("\n"),
    users: opt("users").split("\n"),
    estado: opt("estado").split("\n"),
    port: opt("port"),
    health: opt("health").trim(),
  };
};
const get = (port, ruta) => new Promise((resolve) => {
  const req = http.get({ host: "127.0.0.1", port, path: ruta, timeout: 1500 }, (res) => { res.resume(); resolve(res.statusCode); });
  req.on("error", () => resolve(0));
  req.on("timeout", () => { req.destroy(); resolve(0); });
});
(async () => {
  const r1 = rc(1);
  const s1 = snap(1);
  if (r1.DEPLOY_STATUS !== "deployed" || r1.HEALTH !== "ok" || r1.ROLLED_BACK !== "0") fallo("deploy 1: " + JSON.stringify(r1));
  if (!/^[0-9a-f]{12}$/.test(r1.RELEASE_ID)) fallo("release id 1: " + r1.RELEASE_ID);
  const p1 = Number(r1.PORT);
  if (!(p1 >= 21000 && p1 <= 23999)) fallo("puerto 1: " + r1.PORT);
  if (!s1.current.endsWith("/releases/" + r1.RELEASE_ID)) fallo("current 1: " + s1.current);
  if (!s1.caddy.includes("reverse_proxy 127.0.0.1:" + p1)) fallo("caddy 1: " + s1.caddy.slice(0, 80));
  if (!s1.estado.includes("unit-pier-blog@" + r1.RELEASE_ID + ".service.pid")) fallo("unidad 1 ausente");
  if (!s1.enabled.includes("pier-blog@" + r1.RELEASE_ID + ".service")) fallo("unidad 1 no habilitada");
  if (!s1.users.includes("pier-blog")) fallo("usuario pier-blog no creado");
  if (s1.reloads !== 1) fallo("reloads 1: " + s1.reloads);
  if (s1.health !== "200") fallo("health 1: " + s1.health);
  const unit = leer(path.join(root, "etc/systemd/system/pier-blog@.service"));
  for (const req of ["User=pier-blog", "NoNewPrivileges=true", "ProtectSystem=strict", "ProtectHome=true", "PrivateTmp=true", "CapabilityBoundingSet=", "ReadWritePaths=" + root + "/srv/native/blog/data", "EnvironmentFile=" + root + "/srv/native/blog/releases/%i/.env", "ExecStart=" + root + "/srv/native/blog/releases/%i/"]) {
    if (!unit.includes(req)) fallo("unidad sin " + req);
  }
  const mode = (p) => (fs.statSync(p).mode & 0o777).toString(8);
  if (mode(path.join(s1.current, ".env")) !== "600") fallo(".env modo " + mode(path.join(s1.current, ".env")));
  if (mode(path.join(s1.current, "release.env")) !== "600") fallo("release.env modo");
  const env1 = leer(path.join(s1.current, ".env"));
  if (!env1.includes("PORT=" + p1) || !env1.includes("APP_ENV=produccion")) fallo(".env 1: " + env1.slice(0, 80));
  const rel1 = kv(path.join(s1.current, "release.env"));
  if (mode(path.join(s1.current, rel1.PIER_RELEASE_BINARY)) !== "755") fallo("binario modo");
  if (rel1.PIER_RELEASE_SHA256.length !== 64) fallo("sha256 release 1");

  const r2 = rc(2);
  const s2 = snap(2);
  if (r2.DEPLOY_STATUS !== "unchanged" || r2.RELEASE_ID !== r1.RELEASE_ID || r2.PORT !== r1.PORT) fallo("deploy 2 no idempotente: " + JSON.stringify(r2));
  if (s2.reloads !== 1) fallo("reloads 2 (no debio recargar): " + s2.reloads);
  if (s2.health !== "200") fallo("health 2: " + s2.health);

  const r3 = rc(3);
  const s3 = snap(3);
  if (r3.DEPLOY_STATUS !== "deployed" || r3.PREVIOUS_RELEASE !== r1.RELEASE_ID) fallo("deploy 3: " + JSON.stringify(r3));
  const p3 = Number(r3.PORT);
  if (p3 === p1) fallo("deploy 3 reutilizo puerto");
  if (!s3.current.endsWith("/releases/" + r3.RELEASE_ID)) fallo("current 3: " + s3.current);
  if (!s3.caddy.includes("reverse_proxy 127.0.0.1:" + p3)) fallo("caddy 3");
  if (s3.estado.includes("unit-pier-blog@" + r1.RELEASE_ID + ".service.pid")) fallo("instancia 1 sigue corriendo");
  if (!s3.estado.includes("unit-pier-blog@" + r3.RELEASE_ID + ".service.pid")) fallo("instancia 3 ausente");
  if (!s3.enabled.includes("pier-blog@" + r3.RELEASE_ID + ".service")) fallo("instancia 3 no habilitada");
  if (s3.enabled.includes("pier-blog@" + r1.RELEASE_ID + ".service")) fallo("instancia 1 sigue habilitada");
  if (s3.reloads !== 2) fallo("reloads 3: " + s3.reloads);
  if (s3.health !== "200") fallo("health 3: " + s3.health);
  if (await get(p1, "/salud") !== 0) fallo("puerto viejo sigue escuchando");

  const r4 = rc(4);
  const s4 = snap(4);
  if (r4.DEPLOY_STATUS !== "failed" || r4.REASON !== "healthcheck" || r4.ROLLED_BACK !== "1" || r4.PREVIOUS_RELEASE !== r3.RELEASE_ID) fallo("deploy 4: " + JSON.stringify(r4));
  if (!s4.current.endsWith("/releases/" + r3.RELEASE_ID)) fallo("current 4 cambio tras rollback: " + s4.current);
  if (!s4.caddy.includes("reverse_proxy 127.0.0.1:" + p3)) fallo("caddy 4 cambio tras rollback");
  if (s4.estado.includes("unit-pier-blog@" + r4.RELEASE_ID + ".service.pid")) fallo("instancia rota sigue corriendo");
  if (s4.reloads !== 2) fallo("reloads 4: " + s4.reloads);
  if (s4.health !== "200") fallo("health 4: " + s4.health);

  const r5 = rc(5);
  const s5 = snap(5);
  if (r5.DEPLOY_STATUS !== "unchanged" || r5.RELEASE_ID !== r3.RELEASE_ID) fallo("deploy 5: " + JSON.stringify(r5));
  if (s5.health !== "200") fallo("health 5: " + s5.health);

  const r6 = rc(6);
  const s6 = snap(6);
  if (r6.DEPLOY_STATUS !== "failed" || r6.REASON !== "caddy_reload" || r6.ROLLED_BACK !== "1") fallo("deploy 6: " + JSON.stringify(r6));
  if (!s6.current.endsWith("/releases/" + r3.RELEASE_ID)) fallo("current 6 cambio: " + s6.current);
  if (!s6.caddy.includes("reverse_proxy 127.0.0.1:" + p3)) fallo("caddy 6 no restaurado");
  if (s6.estado.includes("unit-pier-blog@" + r6.RELEASE_ID + ".service.pid")) fallo("instancia 6 sigue corriendo");
  if (s6.reloads !== 2) fallo("reloads 6: " + s6.reloads);
  if (s6.health !== "200") fallo("health 6: " + s6.health);
  console.log("systemd azul/verde ok, unidad endurecida, idempotente, rollback healthcheck y rollback caddy");
})().catch((e) => { console.error(e.message); process.exit(1); });
' "$SANDBOX" "$ROOT" 2>&1)"
  NATIVE_E2E_RC=$?
  if [ "$NATIVE_E2E_RC" -eq 0 ]; then
    ok "E2E pier-native: $NATIVE_E2E_RESUMEN"
  else
    fallo "E2E pier-native: $NATIVE_E2E_RESUMEN"
  fi
  for pid in "$ESTADO"/*.pid; do
    [ -f "$pid" ] && kill "$(cat "$pid")" 2>/dev/null || true
  done
else
  pendiente "deploy pier-native + proxy TLS (PR-011: subcomando native-deploy aun no existe)"
  pendiente "2a ejecucion idempotente (PR-011)"
  pendiente "fallo inyectado + rollback automatico (PR-011)"
fi
}
