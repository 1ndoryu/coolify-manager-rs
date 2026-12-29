#!/bin/bash
# canario PR-010 — E2E del motor pier-compose en sandbox (se carga con `source`
# desde canario-sandbox.sh). Usa los helpers ok/fallo/pendiente/bloqueado y las
# variables BIN, SANDBOX y CERO del canario principal.
#
# El sandbox no trae Docker ni Caddy reales: shims de docker/caddy/systemctl
# emulan compose (con servidores node reales en el puerto publicado) y la
# validacion/recarga de Caddy; el script remoto del motor se ejecuta tal cual
# con PIER_ROOT apuntando al sandbox.

e2e_pier_compose() {
if "$BIN" compose-deploy --help >/dev/null 2>&1; then
  ROOT="$SANDBOX/root"
  SHIM="$SANDBOX/bin"
  ESTADO="$SANDBOX/docker-state"
  mkdir -p "$ROOT/etc/caddy/sites-enabled" "$ROOT/etc/caddy/sites-available" "$SHIM" "$ESTADO"
  printf 'import sites-enabled/*.caddy\n' >"$ROOT/etc/caddy/Caddyfile"

  # El sandbox no trae Docker ni Caddy reales: shims que emulan compose (con
  # servidores node reales en el puerto publicado) y la validacion/recarga de Caddy.
  cat >"$SHIM/docker" <<'SHIM_DOCKER'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
if [ "$1" = "compose" ] && [ "$2" = "version" ]; then
  echo "Docker Compose version v2.29.0"
  exit 0
fi
if [ "$1" != "compose" ]; then echo "docker shim: solo compose" >&2; exit 1; fi
shift
proj=""; file=""; accion=""
while [ $# -gt 0 ]; do
  case "$1" in
    -p) proj="$2"; shift 2 ;;
    -f) file="$2"; shift 2 ;;
    up|down) accion="$1"; shift ;;
    *) shift ;;
  esac
done
if [ "$accion" = "up" ]; then
  image="$(awk '/^[[:space:]]+image:/ {print $2; exit}' "$file")"
  port="$(sed -n 's/.*127\.0\.0\.1:\([0-9][0-9]*\):.*/\1/p' "$file" | head -1)"
  if [ -z "$port" ]; then echo "docker shim: compose sin puerto" >&2; exit 1; fi
  if [ -f "$STATE/$proj.pid" ]; then kill "$(cat "$STATE/$proj.pid")" 2>/dev/null || true; fi
  codigo=200
  case "$image" in *roto*) codigo=500 ;; esac
  PIER_FAKE_CODE="$codigo" node -e 'const http=require("http");const port=Number(process.argv[1]);const code=Number(process.env.PIER_FAKE_CODE||200);http.createServer((req,res)=>{res.writeHead(code,{"content-type":"text/plain"});res.end(code===200?"ok":"roto");}).listen(port,"127.0.0.1");' "$port" >/dev/null 2>&1 &
  echo $! >"$STATE/$proj.pid"
  echo "$port" >"$STATE/$proj.port"
  echo "$image" >"$STATE/$proj.image"
  exit 0
fi
if [ "$accion" = "down" ]; then
  if [ -f "$STATE/$proj.pid" ]; then kill "$(cat "$STATE/$proj.pid")" 2>/dev/null || true; fi
  rm -f "$STATE/$proj.pid" "$STATE/$proj.port" "$STATE/$proj.image"
  exit 0
fi
echo "docker shim: accion no soportada '$accion'" >&2
exit 1
SHIM_DOCKER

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
if [ "$1" = "reload" ] && [ "$2" = "caddy" ]; then
  if [ "${PIER_FAKE_FAIL_CADDY:-0}" = "1" ]; then exit 1; fi
  echo "reload" >>"${PIER_FAKE_STATE:?}/caddy.reloads"
fi
exit 0
SHIM_SYSTEMCTL
  chmod +x "$SHIM/docker" "$SHIM/caddy" "$SHIM/systemctl"

  # 4a. Guardrail y contrato: mutacion bloqueada sin aprobacion, plan verificable
  # y rechazo de imagenes no reproducibles (:latest).
  bloqueado "compose-deploy" "compose-deploy sin aprobacion" compose-deploy --target default --site blog --domain blog.ejemplo.test --image app:1.0.0 --container-port 8080 --health-path /salud

  (cd "$CERO" && timeout 15 "$BIN" compose-deploy --target default --site blog --domain blog.ejemplo.test --image app:1.0.0 --container-port 8080 --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --dry-run --json >"$SANDBOX/compose-plan.out" 2>"$SANDBOX/compose-plan.err")
  COMPOSE_PLAN_RC=$?
  COMPOSE_PLAN_CHECK="$(node -e '
const fs = require("fs");
const plan = JSON.parse(fs.readFileSync(process.argv[1], "utf8").trim());
const err = fs.readFileSync(process.argv[2], "utf8");
if (plan.kind !== "plan" || plan.actions.length !== 4 || plan.changes !== 4) { console.error("plan inesperado: " + JSON.stringify(plan).slice(0, 120)); process.exit(1); }
if (!/^[0-9a-f]{64}$/.test(plan.plan_hash)) { console.error("plan_hash invalido"); process.exit(1); }
if (JSON.stringify(plan).includes("clave-db-1")) { console.error("plan filtra entorno"); process.exit(1); }
if (!/plan_hash: [0-9a-f]{64}/.test(err)) { console.error("stderr sin plan_hash: " + err.slice(0, 80)); process.exit(1); }
console.log(plan.actions.length + " acciones, hash " + plan.plan_hash.slice(0, 12));
' "$SANDBOX/compose-plan.out" "$SANDBOX/compose-plan.err" 2>&1)"
  COMPOSE_PLAN_NODE_RC=$?
  if [ "$COMPOSE_PLAN_RC" -eq 0 ] && [ "$COMPOSE_PLAN_NODE_RC" -eq 0 ]; then
    ok "compose-deploy --dry-run --json: $COMPOSE_PLAN_CHECK"
  else
    fallo "compose-deploy --dry-run --json (rc=$COMPOSE_PLAN_RC): $COMPOSE_PLAN_CHECK"
  fi

  (cd "$CERO" && timeout 15 "$BIN" compose-deploy --target default --site blog --domain blog.ejemplo.test --image app:latest --container-port 8080 --health-path /salud --dry-run --json >"$SANDBOX/compose-latest.out" 2>/dev/null)
  COMPOSE_LATEST_RC=$?
  if [ "$COMPOSE_LATEST_RC" -eq 2 ] && grep -q 'latest' "$SANDBOX/compose-latest.out"; then
    ok "imagen :latest rechazada (rc=2)"
  else
    fallo "imagen :latest debio rechazarse (rc=$COMPOSE_LATEST_RC)"
  fi

  # 4b. E2E del motor: 6 deploys sobre el script real con shims.
  ejecutar_deploy() {
    local etiqueta="$1" imagen="$2" extra="$3"
    local script="$SANDBOX/deploy-$etiqueta.sh"
    (cd "$CERO" && timeout 15 "$BIN" compose-deploy --target default --site blog --domain blog.ejemplo.test --image "$imagen" --container-port 8080 --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --print-script >"$script" 2>"$SANDBOX/deploy-$etiqueta.print.err")
    local rc=$?
    if [ "$rc" -ne 0 ]; then echo "rc=$rc" >"$SANDBOX/deploy-$etiqueta.out"; return; fi
    env PIER_ROOT="$ROOT" PIER_FAKE_STATE="$ESTADO" PIER_HEALTH_RETRIES=10 PIER_HEALTH_INTERVAL=0.2 PATH="$SHIM:$PATH" $extra bash "$script" >"$SANDBOX/deploy-$etiqueta.out" 2>"$SANDBOX/deploy-$etiqueta.err"
    echo "rc=$?" >>"$SANDBOX/deploy-$etiqueta.out"
  }
  # Foto del estado tras cada deploy: current, caddy, recargas, contenedores y health.
  snapshot() {
    local n="$1"
    local dir="$SANDBOX/snap-$n"
    mkdir -p "$dir"
    local cur; cur="$(readlink -f "$ROOT/srv/hosting/blog/current" 2>/dev/null || true)"
    printf '%s' "$cur" >"$dir/current"
    cp "$ROOT/etc/caddy/sites-enabled/blog.caddy" "$dir/caddy" 2>/dev/null || true
    cp "$ESTADO/caddy.reloads" "$dir/reloads" 2>/dev/null || true
    ls "$ESTADO" >"$dir/estado"
    local port; port="$(sed -n 's/^PIER_RELEASE_PORT=//p' "$cur/release.env" 2>/dev/null | head -1)"
    printf '%s' "$port" >"$dir/port"
    curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$port/salud" >"$dir/health" 2>/dev/null || true
  }
  ejecutar_deploy 1 app:1.0.0 ""
  snapshot 1
  ejecutar_deploy 2 app:1.0.0 ""
  snapshot 2
  ejecutar_deploy 3 app:2.0.0 ""
  snapshot 3
  ejecutar_deploy 4 app:roto-1 ""
  snapshot 4
  ejecutar_deploy 5 app:2.0.0 ""
  snapshot 5
  ejecutar_deploy 6 app:3.0.0 "PIER_FAKE_FAIL_CADDY=1"
  snapshot 6

  COMPOSE_E2E_RESUMEN="$(node -e '
const fs = require("fs");
const path = require("path");
const http = require("http");
const sandbox = process.argv[1];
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
  const v = kv(path.join(sandbox, "deploy-" + n + ".out"));
  if (v.rc !== "0") fallo("deploy " + n + " rc=" + v.rc + " " + leer(path.join(sandbox, "deploy-" + n + ".err")).slice(0, 200));
  return v;
};
const snap = (n) => {
  const dir = path.join(sandbox, "snap-" + n);
  return {
    current: leer(path.join(dir, "current")),
    caddy: leer(path.join(dir, "caddy")),
    reloads: leer(path.join(dir, "reloads")).trim().split("\n").length,
    estado: leer(path.join(dir, "estado")).split("\n"),
    port: leer(path.join(dir, "port")),
    health: leer(path.join(dir, "health")).trim(),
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
  if (!s1.estado.includes("blog-" + r1.RELEASE_ID + ".pid")) fallo("contenedor 1 ausente");
  if (s1.reloads !== 1) fallo("reloads 1: " + s1.reloads);
  if (s1.health !== "200") fallo("health 1: " + s1.health);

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
  if (s3.estado.includes("blog-" + r1.RELEASE_ID + ".pid")) fallo("release 1 sigue corriendo");
  if (!s3.estado.includes("blog-" + r3.RELEASE_ID + ".pid")) fallo("release 3 ausente");
  if (s3.reloads !== 2) fallo("reloads 3: " + s3.reloads);
  if (s3.health !== "200") fallo("health 3: " + s3.health);
  if (await get(p1, "/salud") !== 0) fallo("puerto viejo sigue escuchando");

  const r4 = rc(4);
  const s4 = snap(4);
  if (r4.DEPLOY_STATUS !== "failed" || r4.REASON !== "healthcheck" || r4.ROLLED_BACK !== "1" || r4.PREVIOUS_RELEASE !== r3.RELEASE_ID) fallo("deploy 4: " + JSON.stringify(r4));
  if (!s4.current.endsWith("/releases/" + r3.RELEASE_ID)) fallo("current 4 cambio tras rollback: " + s4.current);
  if (!s4.caddy.includes("reverse_proxy 127.0.0.1:" + p3)) fallo("caddy 4 cambio tras rollback");
  if (s4.estado.includes("blog-" + r4.RELEASE_ID + ".pid")) fallo("release roto sigue corriendo");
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
  if (s6.estado.includes("blog-" + r6.RELEASE_ID + ".pid")) fallo("release 6 sigue corriendo");
  if (s6.reloads !== 2) fallo("reloads 6: " + s6.reloads);
  if (s6.health !== "200") fallo("health 6: " + s6.health);
  console.log("deploy azul/verde ok, idempotente, rollback healthcheck y rollback caddy");
})().catch((e) => { console.error(e.message); process.exit(1); });
' "$SANDBOX" 2>&1)"
  COMPOSE_E2E_RC=$?
  if [ "$COMPOSE_E2E_RC" -eq 0 ]; then
    ok "E2E pier-compose: $COMPOSE_E2E_RESUMEN"
  else
    fallo "E2E pier-compose: $COMPOSE_E2E_RESUMEN"
  fi
  for pid in "$ESTADO"/*.pid; do
    [ -f "$pid" ] && kill "$(cat "$pid")" 2>/dev/null || true
  done
else
  pendiente "deploy pier-compose + healthcheck (PR-010: subcomando compose-deploy aun no existe)"
  pendiente "2a ejecucion idempotente (PR-010)"
  pendiente "fallo inyectado + rollback automatico (PR-010)"
fi
pendiente "deploy pier-native + proxy TLS (PR-011: motor aun no existe)"
pendiente "2a ejecucion idempotente (PR-011)"
pendiente "fallo inyectado + rollback automatico (PR-011)"
}
