#!/bin/bash
# canario PR-012 — E2E del motor pier-migrate en sandbox (se carga con `source`
# desde canario-sandbox.sh). Usa los helpers ok/fallo/pendiente/bloqueado y las
# variables BIN, SANDBOX y CERO del canario principal.
#
# El sandbox no trae Docker, systemd, Caddy ni root: shims de
# docker/useradd/id/chown/systemctl/caddy emulan el host (contenedores con
# servidores node reales, compose con servidores node en el puerto publicado,
# systemctl que arranca el binario real del release). El script remoto del motor
# se ejecuta tal cual con PIER_ROOT apuntando al sandbox.

e2e_pier_migrate() {
if "$BIN" migrate-stack --help >/dev/null 2>&1; then
  MROOT="$SANDBOX/mroot"
  MSHIM="$SANDBOX/mbin"
  MESTADO="$SANDBOX/mstate"
  MART="$SANDBOX/martefactos"
  MDATA="$SANDBOX/mdata-src"
  MSET="$SANDBOX/migrate-settings.json"
  mkdir -p "$MROOT/etc/caddy/sites-enabled" "$MROOT/etc/caddy/sites-available" "$MROOT/etc/pier/dns" \
    "$MSHIM" "$MESTADO/containers" "$MART" "$MDATA/uploads"
  printf 'import sites-enabled/*.caddy\n' >"$MROOT/etc/caddy/Caddyfile"
  : >"$MESTADO/users"
  : >"$MESTADO/enabled"
  : >"$MESTADO/caddy.reloads"

  cat >"$MSET" <<'JSON'
{
  "vps": {"ip": "203.0.113.10", "user": "root", "sshKey": "/home/usuario/.ssh/id_ed25519"},
  "coolify": {"baseUrl": "http://203.0.113.10:8000", "apiToken": "tok-prueba-1", "serverUuid": "srv-1", "projectUuid": "proj-1"},
  "wordpress": {"dbUser": "manager", "dbPassword": "clave-db-1", "defaultAdminEmail": "ops@ejemplo.test"},
  "glory": {"templateRepo": "https://github.com/ejemplo/plantilla.git", "libraryRepo": "https://github.com/ejemplo/libreria.git"},
  "targets": [
    {"name": "default", "vps": {"ip": "203.0.113.10", "user": "root", "sshKey": "/home/usuario/.ssh/id_ed25519"}, "coolify": {"baseUrl": "http://203.0.113.10:8000", "apiToken": "tok-prueba-1", "serverUuid": "srv-1", "projectUuid": "proj-1"}}
  ]
}
JSON

  # Datos del origen: sqlite real si hay sqlite3; si no, archivo plano (modo archivos).
  if command -v sqlite3 >/dev/null 2>&1; then
    sqlite3 "$MDATA/db.sqlite" "CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT); INSERT INTO t (v) VALUES ('hola');"
  else
    printf 'sqlite-falso\n' >"$MDATA/db.sqlite"
  fi
  printf 'archivo de uploads\n' >"$MDATA/uploads/a.txt"

  # Apps node: origen sano (200) y destino roto (500) para el rollback por healthcheck.
  cat >"$MART/src.js" <<'JS_SRC'
const http = require("http");
const port = Number(process.env.PORT || 0);
http.createServer((req, res) => { res.writeHead(200, {"content-type": "text/plain"}); res.end("origen"); }).listen(port, "127.0.0.1");
JS_SRC
  cat >"$MART/app-v1.js" <<'JS_V1'
#!/usr/bin/env node
const http = require("http");
const port = Number(process.env.PORT || 0);
http.createServer((req, res) => { res.writeHead(200, {"content-type": "text/plain"}); res.end("ok v1"); }).listen(port, "127.0.0.1");
JS_V1
  cat >"$MART/app-roto.js" <<'JS_ROTO'
#!/usr/bin/env node
const http = require("http");
const port = Number(process.env.PORT || 0);
http.createServer((req, res) => { res.writeHead(500, {"content-type": "text/plain"}); res.end("roto"); }).listen(port, "127.0.0.1");
JS_ROTO
  chmod +x "$MART"/*.js

  # Shims del host: docker (inspect/stop/start/compose), useradd/id/chown/systemctl/caddy.
  cat >"$MSHIM/docker" <<'SHIM_DOCKER'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
if [ "$1" = "compose" ]; then
  shift
  if [ "$1" = "version" ]; then echo "Docker Compose version v2.29.0"; exit 0; fi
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
  echo "docker shim: accion compose no soportada '$accion'" >&2
  exit 1
fi
if [ "$1" = "inspect" ]; then
  shift
  tpl=""; nombre=""
  while [ $# -gt 0 ]; do
    case "$1" in
      -f|--format) tpl="$2"; shift 2 ;;
      *) nombre="$1"; shift ;;
    esac
  done
  dir="$STATE/containers/${nombre:-}"
  [ -d "$dir" ] || { echo "Error: No such object: $nombre" >&2; exit 1; }
  case "$tpl" in
    *State.Running*) if [ "$(cat "$dir/running" 2>/dev/null)" = "true" ]; then echo true; else echo false; fi ;;
    *Config.Image*) cat "$dir/image" 2>/dev/null ;;
    *Config.Env*) cat "$dir/env" 2>/dev/null ;;
    *Config.Labels*) cat "$dir/coolify" 2>/dev/null ;;
    *NetworkSettings.Ports*) cat "$dir/ports" 2>/dev/null ;;
    *Mounts*) cat "$dir/mounts" 2>/dev/null ;;
    *) echo "docker shim: plantilla no soportada: $tpl" >&2; exit 1 ;;
  esac
  exit 0
fi
if [ "$1" = "stop" ]; then
  dir="$STATE/containers/${2:-}"
  [ -d "$dir" ] || { echo "Error: No such container: $2" >&2; exit 1; }
  if [ "${PIER_FAKE_FAIL_DOCKER_STOP:-0}" = "1" ]; then echo "docker shim: stop inyectado" >&2; exit 1; fi
  if [ -f "$dir/pid" ]; then kill "$(cat "$dir/pid")" 2>/dev/null || true; rm -f "$dir/pid"; fi
  echo false >"$dir/running"
  exit 0
fi
if [ "$1" = "start" ]; then
  dir="$STATE/containers/${2:-}"
  [ -d "$dir" ] || { echo "Error: No such container: $2" >&2; exit 1; }
  puerto="$(awk -F'|' 'NF==2 {print $2; exit}' "$dir/ports" 2>/dev/null)"
  ( PORT="$puerto" PIER_FAKE_CODE=200 exec node "$dir/node" ) >/dev/null 2>&1 &
  echo $! >"$dir/pid"
  echo true >"$dir/running"
  exit 0
fi
echo "docker shim: comando no soportado '$1'" >&2
exit 1
SHIM_DOCKER

  cat >"$MSHIM/useradd" <<'SHIM_USERADD'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
usuario=""
for arg in "$@"; do usuario="$arg"; done
echo "$usuario" >>"$STATE/users"
exit 0
SHIM_USERADD

  cat >"$MSHIM/id" <<'SHIM_ID'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
if [ "$#" -eq 1 ] && grep -qx "$1" "$STATE/users" 2>/dev/null; then exit 0; fi
exec /usr/bin/id "$@"
SHIM_ID

  cat >"$MSHIM/chown" <<'SHIM_CHOWN'
#!/bin/bash
exit 0
SHIM_CHOWN

  cat >"$MSHIM/caddy" <<'SHIM_CADDY'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
case "$1" in
  validate)
    cfg=""; shift
    while [ $# -gt 0 ]; do case "$1" in --config) cfg="$2"; shift 2 ;; *) shift ;; esac; done
    for f in "$(dirname "$cfg")/sites-enabled"/*.caddy; do
      [ -f "$f" ] || continue
      grep -q 'reverse_proxy' "$f" || { echo "caddy shim: $f sin reverse_proxy" >&2; exit 1; }
    done
    exit 0
    ;;
  reload)
    echo "reload" >>"$STATE/caddy.reloads"
    exit 0
    ;;
  *) echo "caddy shim: comando no soportado '$1'" >&2; exit 1 ;;
esac
SHIM_CADDY

  cat >"$MSHIM/systemctl" <<'SHIM_SYSTEMCTL'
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
  *) echo "systemctl shim: accion no soportada '$accion'" >&2; exit 1 ;;
esac
SHIM_SYSTEMCTL
  chmod +x "$MSHIM/docker" "$MSHIM/useradd" "$MSHIM/id" "$MSHIM/chown" "$MSHIM/caddy" "$MSHIM/systemctl"

  # Contenedor origen: estado en $MESTADO/containers/<nombre> y servidor node real.
  crear_contenedor() {
    local nombre="$1" puerto="$2" coolify="$3" node="$4"
    local dir="$MESTADO/containers/$nombre"
    mkdir -p "$dir"
    echo true >"$dir/running"
    echo "node:24" >"$dir/image"
    printf 'APP_ENV=produccion\nDB_PASS=clave-db-1\nPATH=/usr/bin\nHOSTNAME=shim\nPORT=%s\n' "$puerto" >"$dir/env"
    printf 'bind|%s|/data\n' "$MDATA" >"$dir/mounts"
    printf '80/tcp|%s\n' "$puerto" >"$dir/ports"
    echo "$coolify" >"$dir/coolify"
    cp "$node" "$dir/node"
    ( PORT="$puerto" exec node "$dir/node" ) >/dev/null 2>&1 &
    echo $! >"$dir/pid"
  }

  correr_migracion() {
    local etiqueta="$1" script="$2" extra="$3"
    env PIER_ROOT="$MROOT" PIER_FAKE_STATE="$MESTADO" PIER_HEALTH_RETRIES=10 PIER_HEALTH_INTERVAL=0.2 PATH="$MSHIM:$PATH" $extra bash "$script" >"$SANDBOX/migrate-$etiqueta.out" 2>"$SANDBOX/migrate-$etiqueta.err"
    echo "rc=$?" >>"$SANDBOX/migrate-$etiqueta.out"
  }

  # Foto del estado tras cada migracion (symlinks, caddy, unidades, DNS, datos).
  foto_migracion() {
    local dir="$SANDBOX/msnap-$1"
    mkdir -p "$dir"
    local cur=""
    [ -L "$MROOT/srv/native/blog/current" ] && cur="$(readlink -f "$MROOT/srv/native/blog/current")"
    printf '%s' "$cur" >"$dir/native-blog-current"
    cur=""
    [ -L "$MROOT/srv/hosting/blog/current" ] && cur="$(readlink -f "$MROOT/srv/hosting/blog/current")"
    printf '%s' "$cur" >"$dir/compose-blog-current"
    cur=""
    [ -L "$MROOT/srv/native/api/current" ] && cur="$(readlink -f "$MROOT/srv/native/api/current")"
    printf '%s' "$cur" >"$dir/native-api-current"
    cp "$MROOT/etc/caddy/sites-enabled/blog.caddy" "$dir/blog-caddy" 2>/dev/null || true
    cp "$MROOT/etc/caddy/sites-enabled/api.caddy" "$dir/api-caddy" 2>/dev/null || true
    cp "$MESTADO/enabled" "$dir/enabled" 2>/dev/null || true
    cp "$MROOT/etc/pier/dns/blog.ejemplo.test.a" "$dir/dns" 2>/dev/null || true
    cp "$MROOT/srv/native/blog/data/uploads/a.txt" "$dir/native-upload" 2>/dev/null || true
    cp "$MROOT/srv/hosting/blog/data/uploads/a.txt" "$dir/compose-upload" 2>/dev/null || true
    local p_nat p_comp code
    p_nat="$(sed -n 's/^PIER_RELEASE_PORT=//p' "$MROOT/srv/native/blog/current/release.env" 2>/dev/null | head -1)"
    code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$p_nat/salud" 2>/dev/null)"
    printf '%s' "${code:-000}" >"$dir/health-native-blog"
    p_comp="$(sed -n 's/^PIER_RELEASE_PORT=//p' "$MROOT/srv/hosting/blog/current/release.env" 2>/dev/null | head -1)"
    code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:$p_comp/salud" 2>/dev/null)"
    printf '%s' "${code:-000}" >"$dir/health-compose-blog"
    code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:21850/salud" 2>/dev/null)"
    printf '%s' "${code:-000}" >"$dir/health-src-blog"
    code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:21851/salud" 2>/dev/null)"
    printf '%s' "${code:-000}" >"$dir/health-src-api"
    code="$(curl -s -o /dev/null -w '%{http_code}' --max-time 2 "http://127.0.0.1:21852/salud" 2>/dev/null)"
    printf '%s' "${code:-000}" >"$dir/health-src-legacy"
  }

  # 4e. Guardrail y contrato: mutacion bloqueada sin aprobacion y plan verificable.
  bloqueado "migrate-stack" "migrate-stack sin aprobacion" migrate-stack --target default --site blog --domain blog.ejemplo.test --from contenedor --to nativo --artifact "$MART/app-v1.js" --health-path /salud

  (cd "$CERO" && timeout 15 "$BIN" migrate-stack --config "$MSET" --target default --site blog --domain blog.ejemplo.test --from contenedor --to nativo --artifact "$MART/app-v1.js" --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --dry-run --json >"$SANDBOX/migrate-plan.out" 2>"$SANDBOX/migrate-plan.err")
  MIGRATE_PLAN_RC=$?
  MIGRATE_PLAN_CHECK="$(node -e '
const fs = require("fs");
const plan = JSON.parse(fs.readFileSync(process.argv[1], "utf8").trim());
const err = fs.readFileSync(process.argv[2], "utf8");
if (plan.kind !== "plan" || plan.actions.length !== 5 || plan.changes !== 5) { console.error("plan inesperado: " + JSON.stringify(plan).slice(0, 160)); process.exit(1); }
if (!/^[0-9a-f]{64}$/.test(plan.plan_hash)) { console.error("plan_hash invalido"); process.exit(1); }
if (JSON.stringify(plan).includes("clave-db-1")) { console.error("plan filtra entorno"); process.exit(1); }
if (!plan.actions.some((a) => a.id === "migrate:blog:cut")) { console.error("plan sin migrar:blog:cut"); process.exit(1); }
if (!/plan_hash: [0-9a-f]{64}/.test(err)) { console.error("stderr sin plan_hash: " + err.slice(0, 80)); process.exit(1); }
console.log(plan.actions.length + " acciones, hash " + plan.plan_hash.slice(0, 12));
' "$SANDBOX/migrate-plan.out" "$SANDBOX/migrate-plan.err" 2>&1)"
  MIGRATE_PLAN_NODE_RC=$?
  if [ "$MIGRATE_PLAN_RC" -eq 0 ] && [ "$MIGRATE_PLAN_NODE_RC" -eq 0 ]; then
    ok "migrate-stack --dry-run --json: $MIGRATE_PLAN_CHECK"
  else
    fallo "migrate-stack --dry-run --json (rc=$MIGRATE_PLAN_RC): $MIGRATE_PLAN_CHECK"
  fi

  # Manifiesto pier.toml generado: parsea con validate y no filtra secretos.
  (cd "$CERO" && timeout 15 "$BIN" migrate-stack --config "$MSET" --target default --site blog --domain blog.ejemplo.test --from contenedor --to nativo --artifact "$MART/app-v1.js" --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --print-manifest >"$SANDBOX/migrate-manifest.toml" 2>"$SANDBOX/migrate-manifest.err")
  MIGRATE_MANIFEST_RC=$?
  MIGRATE_MANIFEST_CHECK="$(node -e '
const fs = require("fs");
const toml = fs.readFileSync(process.argv[1], "utf8");
const fallo = (m) => { console.error(m); process.exit(1); };
if (!toml.includes("runtime = \"native\"")) fallo("manifiesto sin runtime native");
if (!toml.includes("service_name = \"pier-blog@.service\"")) fallo("manifiesto sin service_name");
if (!toml.includes("DB_PASS = \"env:DB_PASS\"")) fallo("manifiesto sin secreto por referencia");
if (toml.includes("clave-db-1")) fallo("manifiesto filtra secreto");
console.log("pier.toml nativo con secretos por referencia");
' "$SANDBOX/migrate-manifest.toml" 2>&1)"
  MIGRATE_MANIFEST_NODE_RC=$?
  (cd "$SANDBOX" && timeout 15 "$BIN" validate --json "$SANDBOX/migrate-manifest.toml" >"$SANDBOX/migrate-manifest-val.out" 2>/dev/null)
  MIGRATE_VALIDATE_RC=$?
  MIGRATE_VALIDATE_CHECK="$(node -e '
const fs = require("fs");
const v = JSON.parse(fs.readFileSync(process.argv[1], "utf8").trim());
if (v.ok !== true || v.sites !== 1 || v.servers !== 1) { console.error("validate inesperado: " + JSON.stringify(v)); process.exit(1); }
console.log("validate ok, 1 sitio");
' "$SANDBOX/migrate-manifest-val.out" 2>&1)"
  MIGRATE_VALIDATE_NODE_RC=$?
  if [ "$MIGRATE_MANIFEST_RC" -eq 0 ] && [ "$MIGRATE_MANIFEST_NODE_RC" -eq 0 ] && [ "$MIGRATE_VALIDATE_RC" -eq 0 ] && [ "$MIGRATE_VALIDATE_NODE_RC" -eq 0 ]; then
    ok "migrate-stack --print-manifest: $MIGRATE_MANIFEST_CHECK ($MIGRATE_VALIDATE_CHECK)"
  else
    fallo "migrate-stack --print-manifest (rc=$MIGRATE_MANIFEST_RC/$MIGRATE_VALIDATE_RC): $MIGRATE_MANIFEST_CHECK $MIGRATE_VALIDATE_CHECK"
  fi

  # 4f. E2E: contenedor -> nativo con datos, corte DNS y origen detenido.
  crear_contenedor blog 21850 false "$MART/src.js"
  crear_contenedor api 21851 false "$MART/src.js"
  crear_contenedor legacy 21852 false "$MART/src.js"
  printf 'SECRET_KEY=clave-corta-1\n' >>"$MESTADO/containers/legacy/env"

  (cd "$CERO" && timeout 15 "$BIN" migrate-stack --config "$MSET" --target default --site blog --domain blog.ejemplo.test --from contenedor --to nativo --source blog --artifact "$MART/app-v1.js" --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --dns-ip 203.0.113.50 --print-script >"$SANDBOX/migrate-c2n.sh" 2>"$SANDBOX/migrate-c2n.print.err")
  C2N_RID="$(sed -n "s/^release_id='\([0-9a-f]\{12\}\)'$/\1/p" "$SANDBOX/migrate-c2n.sh" | head -1)"
  mkdir -p "$MROOT/srv/native/blog/incoming"
  cp "$MART/app-v1.js" "$MROOT/srv/native/blog/incoming/$C2N_RID"
  correr_migracion c2n "$SANDBOX/migrate-c2n.sh" ""
  foto_migracion c2n

  # Segunda pasada identica: el release ya esta activo y el origen detenido.
  correr_migracion c2n2 "$SANDBOX/migrate-c2n.sh" ""
  foto_migracion c2n2

  # nativo -> compose (el release nativo migrado pasa a Docker Compose).
  (cd "$CERO" && timeout 15 "$BIN" migrate-stack --config "$MSET" --target default --site blog --domain blog.ejemplo.test --from nativo --to compose --image app:2.0.0 --container-port 8080 --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --dns-ip 203.0.113.51 --print-script >"$SANDBOX/migrate-n2c.sh" 2>"$SANDBOX/migrate-n2c.print.err")
  correr_migracion n2c "$SANDBOX/migrate-n2c.sh" ""
  foto_migracion n2c

  # Rollback por healthcheck del destino (artefacto roto): el origen sigue sirviendo.
  (cd "$CERO" && timeout 15 "$BIN" migrate-stack --config "$MSET" --target default --site api --domain api.ejemplo.test --from contenedor --to nativo --artifact "$MART/app-roto.js" --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --print-script >"$SANDBOX/migrate-api-roto.sh" 2>"$SANDBOX/migrate-api-roto.print.err")
  API_ROTO_RID="$(sed -n "s/^release_id='\([0-9a-f]\{12\}\)'$/\1/p" "$SANDBOX/migrate-api-roto.sh" | head -1)"
  mkdir -p "$MROOT/srv/native/api/incoming"
  cp "$MART/app-roto.js" "$MROOT/srv/native/api/incoming/$API_ROTO_RID"
  correr_migracion api-roto "$SANDBOX/migrate-api-roto.sh" ""
  foto_migracion api-roto

  # Rollback por fallo al detener el origen: el destino se revierte y el origen sigue.
  (cd "$CERO" && timeout 15 "$BIN" migrate-stack --config "$MSET" --target default --site api --domain api.ejemplo.test --from contenedor --to nativo --artifact "$MART/app-v1.js" --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --print-script >"$SANDBOX/migrate-api-stop.sh" 2>"$SANDBOX/migrate-api-stop.print.err")
  API_STOP_RID="$(sed -n "s/^release_id='\([0-9a-f]\{12\}\)'$/\1/p" "$SANDBOX/migrate-api-stop.sh" | head -1)"
  mkdir -p "$MROOT/srv/native/api/incoming"
  cp "$MART/app-v1.js" "$MROOT/srv/native/api/incoming/$API_STOP_RID"
  correr_migracion api-stop "$SANDBOX/migrate-api-stop.sh" "PIER_FAKE_FAIL_DOCKER_STOP=1"
  foto_migracion api-stop

  # Entorno incompleto en el destino: falla antes de tocar nada.
  (cd "$CERO" && timeout 15 "$BIN" migrate-stack --config "$MSET" --target default --site legacy --domain legacy.ejemplo.test --from contenedor --to compose --image app:2.0.0 --container-port 8080 --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --print-script >"$SANDBOX/migrate-legacy.sh" 2>"$SANDBOX/migrate-legacy.print.err")
  correr_migracion legacy "$SANDBOX/migrate-legacy.sh" ""
  foto_migracion legacy

  # Contenedor sin etiqueta coolify.managed: el origen coolify se rechaza.
  (cd "$CERO" && timeout 15 "$BIN" migrate-stack --config "$MSET" --target default --site blog --domain blog.ejemplo.test --from coolify --to nativo --artifact "$MART/app-v1.js" --health-path /salud --env APP_ENV=produccion --env DB_PASS=clave-db-1 --print-script >"$SANDBOX/migrate-nocoolify.sh" 2>"$SANDBOX/migrate-nocoolify.print.err")
  correr_migracion nocoolify "$SANDBOX/migrate-nocoolify.sh" ""
  foto_migracion nocoolify

  MIGRATE_E2E_RESUMEN="$(node "$(dirname "$0")/canario-migrate-check.js" "$SANDBOX" "$MROOT" "$MESTADO" "$C2N_RID" "$API_ROTO_RID" "$API_STOP_RID" 2>&1)"
  MIGRATE_E2E_RC=$?
  if [ "$MIGRATE_E2E_RC" -eq 0 ]; then
    ok "E2E pier-migrate: $MIGRATE_E2E_RESUMEN"
  else
    fallo "E2E pier-migrate: $MIGRATE_E2E_RESUMEN"
  fi
  for pid in "$MESTADO"/*.pid "$MESTADO"/containers/*/pid "$MESTADO"/unit-*.pid; do
    [ -f "$pid" ] && kill "$(cat "$pid")" 2>/dev/null || true
  done
else
  pendiente "migracion transaccional entre runtimes (PR-012: subcomando migrate-stack aun no existe)"
  pendiente "E2E de migracion contenedor->nativo y nativo->compose (PR-012)"
  pendiente "rollback inmediato y corte DNS (PR-012)"
fi
}
