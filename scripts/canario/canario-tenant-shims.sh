#!/bin/bash
# canario PR-013 — shims del host para el E2E multi-tenant (se carga con `source`
# desde canario-tenant.sh).
#
# Emulan sin root ni systemd/Docker reales las primitivas que usa el
# aislamiento: usuarios y grupos (id/getent/groupadd/useradd), propiedad
# (chown + stat -c %U con el registro del shim), acceso entre usuarios (su con
# el modelo rwx del dueno frente a otros), red Docker por tenant (docker
# compose/network/inspect) y unidades systemd (systemctl/caddy) que arrancan
# el binario real del release.

instalar_shims_tenant() {
  local SHIM="$1"
  cat >"$SHIM/id" <<'SHIM_ID'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
if [ "$1" = "-u" ] && [ "$#" -eq 1 ]; then echo 0; exit 0; fi
if [ "$#" -eq 1 ] && grep -qx "$1" "$STATE/users" 2>/dev/null; then exit 0; fi
exec /usr/bin/id "$@"
SHIM_ID

  cat >"$SHIM/getent" <<'SHIM_GETENT'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
if [ "$1" = "group" ] && [ "$#" -ge 2 ]; then
  if grep -qx "$2" "$STATE/groups" 2>/dev/null; then echo "$2:x:999:"; exit 0; fi
  exit 2
fi
exec /usr/bin/getent "$@"
SHIM_GETENT

  cat >"$SHIM/groupadd" <<'SHIM_GROUPADD'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
ultimo=""
for arg in "$@"; do ultimo="$arg"; done
echo "$ultimo" >>"$STATE/groups"
exit 0
SHIM_GROUPADD

  cat >"$SHIM/useradd" <<'SHIM_USERADD'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
ultimo=""
for arg in "$@"; do ultimo="$arg"; done
echo "$ultimo" >>"$STATE/users"
exit 0
SHIM_USERADD

  cat >"$SHIM/chown" <<'SHIM_CHOWN'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
dueno=""
for arg in "$@"; do
  case "$arg" in -*) continue ;; esac
  if [ -z "$dueno" ]; then dueno="${arg%%:*}"; continue; fi
  echo "$arg $dueno" >>"$STATE/own"
done
exit 0
SHIM_CHOWN

  cat >"$SHIM/stat" <<'SHIM_STAT'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
if [ "$1" = "-c" ] && [ "$2" = "%U" ] && [ "$#" -eq 3 ]; then
  dueno="$(awk -v p="$3" '$1==p {print $2}' "$STATE/own" 2>/dev/null | tail -1)"
  if [ -n "$dueno" ]; then echo "$dueno"; exit 0; fi
fi
exec /usr/bin/stat "$@"
SHIM_STAT

  cat >"$SHIM/su" <<'SHIM_SU'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
usuario=""; comando=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    -s) shift 2 ;;
    -c) comando="${2:-}"; shift 2 ;;
    *) usuario="$1"; shift ;;
  esac
done
ruta="$(printf '%s' "$comando" | sed -n "s/^ls '\(.*\)'$/\1/p")"
[ -n "$ruta" ] && [ -e "$ruta" ] || exit 1
modo="$(/usr/bin/stat -c '%a' "$ruta" 2>/dev/null || echo 000)"
dueno="$(awk -v p="$ruta" '$1==p {print $2}' "$STATE/own" 2>/dev/null | tail -1)"
[ -n "$dueno" ] || dueno="$(/usr/bin/stat -c '%U' "$ruta" 2>/dev/null || echo nadie)"
tres="${modo: -3}"
if [ "$dueno" = "$usuario" ]; then digito="${tres:0:1}"; else digito="${tres:2:1}"; fi
if [ $(( digito & 5 )) -eq 5 ]; then exit 0; fi
exit 1
SHIM_SU

  cat >"$SHIM/caddy" <<'SHIM_CADDY'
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
  reload) echo "reload" >>"$STATE/caddy.reloads"; exit 0 ;;
  *) echo "caddy shim: comando no soportado '$1'" >&2; exit 1 ;;
esac
SHIM_CADDY

  cat >"$SHIM/systemctl" <<'SHIM_SYSTEMCTL'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
ROOT="${PIER_ROOT:?}"
accion="${1:-}"; shift || true
case "$accion" in
  daemon-reload|enable|disable) exit 0 ;;
  reload) echo "reload" >>"$STATE/caddy.reloads"; exit 0 ;;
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

  cat >"$SHIM/docker" <<'SHIM_DOCKER'
#!/bin/bash
STATE="${PIER_FAKE_STATE:?}"
if [ "$1" = "compose" ] && [ "$2" = "version" ]; then
  echo "Docker Compose version v2.29.0"
  exit 0
fi
if [ "$1" = "network" ] && [ "$2" = "inspect" ]; then
  shift 2
  fmt=""; red=""
  while [ $# -gt 0 ]; do case "$1" in -f) fmt="$2"; shift 2 ;; *) red="$1"; shift ;; esac; done
  grep -qx "$red" "$STATE/networks" 2>/dev/null || exit 1
  if [ -n "$fmt" ]; then
    for c in $(awk -v n="$red" '$2==n {print $1}' "$STATE/containers" 2>/dev/null); do printf '%s ' "$c"; done
  fi
  exit 0
fi
if [ "$1" = "network" ] && [ "$2" = "create" ]; then
  shift 2
  red=""
  while [ $# -gt 0 ]; do case "$1" in --driver|--label|-d) shift 2 ;; *) red="$1"; shift ;; esac; done
  echo "$red" >>"$STATE/networks"
  exit 0
fi
if [ "$1" = "inspect" ]; then
  shift
  fmt=""; nombre=""
  while [ $# -gt 0 ]; do case "$1" in -f) fmt="$2"; shift 2 ;; *) nombre="$1"; shift ;; esac; done
  [ -f "$STATE/container-$nombre.labels" ] || exit 1
  if printf '%s' "$fmt" | grep -q 'pier.tenant'; then cat "$STATE/container-$nombre.labels"; else cat "$STATE/container-$nombre.image"; fi
  exit 0
fi
if [ "$1" = "compose" ]; then
  shift
  proj=""; file=""; accion=""
  while [ $# -gt 0 ]; do
    case "$1" in -p) proj="$2"; shift 2 ;; -f) file="$2"; shift 2 ;; up|down) accion="$1"; shift ;; *) shift ;; esac
  done
  if [ "$accion" = "up" ]; then
    image="$(awk '/^[[:space:]]+image:/ {print $2; exit}' "$file")"
    port="$(sed -n 's/.*127\.0\.0\.1:\([0-9][0-9]*\):.*/\1/p' "$file" | head -1)"
    red="$(sed -n 's/^[[:space:]]*name: \(pier-t-[a-z0-9-]*\)$/\1/p' "$file" | head -1)"
    etiqueta="$(sed -n 's/^[[:space:]]*pier\.tenant: "\([a-z0-9-]*\)"$/\1/p' "$file" | head -1)"
    [ -n "$port" ] || { echo "docker shim: compose sin puerto" >&2; exit 1; }
    if [ -f "$STATE/$proj.pid" ]; then kill "$(cat "$STATE/$proj.pid")" 2>/dev/null || true; fi
    node -e 'const http=require("http");const port=Number(process.argv[1]);http.createServer((req,res)=>{res.writeHead(200,{"content-type":"text/plain"});res.end("ok");}).listen(port,"127.0.0.1");' "$port" >/dev/null 2>&1 &
    echo $! >"$STATE/$proj.pid"
    echo "$image" >"$STATE/container-$proj.image"
    printf '%s\n' "$etiqueta" >"$STATE/container-$proj.labels"
    if [ -n "$red" ]; then
      grep -v "^$proj " "$STATE/containers" >"$STATE/containers.tmp" 2>/dev/null || true
      mv -f "$STATE/containers.tmp" "$STATE/containers"
      echo "$proj $red" >>"$STATE/containers"
    fi
    exit 0
  fi
  if [ "$accion" = "down" ]; then
    if [ -f "$STATE/$proj.pid" ]; then kill "$(cat "$STATE/$proj.pid")" 2>/dev/null || true; fi
    rm -f "$STATE/$proj.pid" "$STATE/container-$proj.image" "$STATE/container-$proj.labels"
    grep -v "^$proj " "$STATE/containers" >"$STATE/containers.tmp" 2>/dev/null || true
    mv -f "$STATE/containers.tmp" "$STATE/containers"
    exit 0
  fi
fi
echo "docker shim: comando no soportado: $*" >&2
exit 1
SHIM_DOCKER
  chmod +x "$SHIM/id" "$SHIM/getent" "$SHIM/groupadd" "$SHIM/useradd" "$SHIM/chown" "$SHIM/stat" "$SHIM/su" "$SHIM/caddy" "$SHIM/systemctl" "$SHIM/docker"
}
