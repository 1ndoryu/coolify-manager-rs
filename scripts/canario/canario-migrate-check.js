/* canario PR-012 — verificador E2E de pier-migrate (se ejecuta con node tras
 * correr los scripts de migracion en el sandbox). Argumentos: sandbox, root,
 * estado, release id de contenedor->nativo, release ids de los rollbacks. */

const fs = require("fs");
const path = require("path");
const sandbox = process.argv[2];
const root = process.argv[3];
const estado = process.argv[4];
const c2nRid = process.argv[5];
const apiRotoRid = process.argv[6];
const apiStopRid = process.argv[7];
const leer = (p) => (fs.existsSync(p) ? fs.readFileSync(p, "utf8") : "");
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
  const v = kv(path.join(sandbox, "migrate-" + n + ".out"));
  if (v.rc !== "0") fallo("migracion " + n + " rc=" + v.rc + " " + leer(path.join(sandbox, "migrate-" + n + ".err")).slice(0, 300));
  return v;
};
const snap = (n) => {
  const dir = path.join(sandbox, "msnap-" + n);
  const opt = (f) => leer(path.join(dir, f));
  return {
    nativeBlog: opt("native-blog-current"),
    composeBlog: opt("compose-blog-current"),
    nativeApi: opt("native-api-current"),
    blogCaddy: opt("blog-caddy"),
    apiCaddy: opt("api-caddy"),
    enabled: opt("enabled").split("\n").filter(Boolean),
    dns: opt("dns").trim(),
    nativeUpload: opt("native-upload"),
    composeUpload: opt("compose-upload"),
    healthNative: opt("health-native-blog").trim(),
    healthCompose: opt("health-compose-blog").trim(),
    healthSrcBlog: opt("health-src-blog").trim(),
    healthSrcApi: opt("health-src-api").trim(),
    healthSrcLegacy: opt("health-src-legacy").trim(),
  };
};
(async () => {
  const v1 = rc("c2n");
  const s1 = snap("c2n");
  if (v1.MIGRATE_STATUS !== "migrated" || v1.FROM !== "contenedor" || v1.TO !== "nativo") fallo("c2n: " + JSON.stringify(v1));
  if (v1.RELEASE_ID !== c2nRid || v1.HEALTH !== "ok" || v1.ROLLED_BACK !== "0") fallo("c2n release/health: " + JSON.stringify(v1));
  if (v1.PARALLEL_OK !== "1" || v1.SOURCE_STOPPED !== "1" || v1.DNS_CUT !== "1") fallo("c2n corte: " + JSON.stringify(v1));
  if (!/^[0-9a-f]{64}$/.test(v1.DATA_SHA256) || !["archivos", "sqlite"].includes(v1.DATA_DB)) fallo("c2n datos: " + v1.DATA_SHA256 + " " + v1.DATA_DB);
  const p1 = Number(v1.PORT);
  if (!(p1 >= 21000 && p1 <= 23999)) fallo("c2n puerto: " + v1.PORT);
  if (!s1.nativeBlog.endsWith("/releases/" + c2nRid)) fallo("c2n current: " + s1.nativeBlog);
  if (!s1.blogCaddy.includes("reverse_proxy 127.0.0.1:" + p1)) fallo("c2n caddy: " + s1.blogCaddy.slice(0, 100));
  if (!s1.enabled.includes("pier-blog@" + c2nRid + ".service")) fallo("c2n unidad no habilitada");
  if (s1.dns !== "203.0.113.50") fallo("c2n dns: " + s1.dns);
  if (s1.nativeUpload !== "archivo de uploads\n") fallo("c2n datos no copiados: " + JSON.stringify(s1.nativeUpload));
  if (!fs.existsSync(path.join(root, "srv/native/blog/data/db.sqlite"))) fallo("c2n sin db.sqlite");
  if (s1.healthNative !== "200") fallo("c2n destino no responde 200: " + s1.healthNative);
  if (s1.healthSrcBlog !== "000") fallo("c2n origen sigue escuchando: " + s1.healthSrcBlog);

  const v2 = rc("c2n2");
  const s2 = snap("c2n2");
  if (v2.MIGRATE_STATUS !== "unchanged" || v2.RELEASE_ID !== c2nRid || v2.PORT !== v1.PORT || v2.ROLLED_BACK !== "0") fallo("c2n2: " + JSON.stringify(v2));
  if (s2.dns !== "203.0.113.50") fallo("c2n2 dns cambio");
  if (s2.healthNative !== "200") fallo("c2n2 destino no responde 200: " + s2.healthNative);

  const v3 = rc("n2c");
  const s3 = snap("n2c");
  if (v3.MIGRATE_STATUS !== "migrated" || v3.FROM !== "nativo" || v3.TO !== "compose") fallo("n2c: " + JSON.stringify(v3));
  if (v3.RELEASE_ID === c2nRid || v3.ROLLED_BACK !== "0" || v3.PARALLEL_OK !== "1" || v3.SOURCE_STOPPED !== "1") fallo("n2c contrato: " + JSON.stringify(v3));
  if (v3.DNS_CUT !== "1" || v3.HEALTH !== "ok") fallo("n2c corte: " + JSON.stringify(v3));
  const p2 = Number(v3.PORT);
  if (!(p2 >= 21000 && p2 <= 23999) || p2 === p1) fallo("n2c puerto: " + v3.PORT);
  if (!s3.composeBlog.endsWith("/releases/" + v3.RELEASE_ID)) fallo("n2c current: " + s3.composeBlog);
  if (!s3.blogCaddy.includes("reverse_proxy 127.0.0.1:" + p2)) fallo("n2c caddy: " + s3.blogCaddy.slice(0, 100));
  if (s3.enabled.includes("pier-blog@" + c2nRid + ".service")) fallo("n2c origen nativo sigue habilitado");
  if (s3.dns !== "203.0.113.51") fallo("n2c dns: " + s3.dns);
  if (s3.composeUpload !== "archivo de uploads\n") fallo("n2c datos no copiados: " + JSON.stringify(s3.composeUpload));
  const composeYml = leer(path.join(root, "srv/hosting/blog/releases", v3.RELEASE_ID, "compose.yml"));
  if (!composeYml.includes("/srv/hosting/blog/data:/data")) fallo("n2c compose sin volumen de datos");
  if (s3.healthCompose !== "200") fallo("n2c destino no responde 200: " + s3.healthCompose);
  if (s3.healthNative !== "000") fallo("n2c origen nativo sigue escuchando: " + s3.healthNative);

  const v4 = rc("api-roto");
  const s4 = snap("api-roto");
  if (v4.MIGRATE_STATUS !== "failed" || v4.REASON !== "destino_healthcheck") fallo("api-roto: " + JSON.stringify(v4));
  if (v4.ROLLED_BACK !== "1" || v4.SOURCE_STOPPED !== "0") fallo("api-roto rollback: " + JSON.stringify(v4));
  if (s4.nativeApi !== "") fallo("api-roto dejo current: " + s4.nativeApi);
  if (s4.apiCaddy !== "") fallo("api-roto dejo caddy");
  if (s4.enabled.some((u) => u.startsWith("pier-api@"))) fallo("api-roto dejo unidad habilitada");
  if (s4.healthSrcApi !== "200") fallo("api-roto origen no responde 200: " + s4.healthSrcApi);

  const v5 = rc("api-stop");
  const s5 = snap("api-stop");
  if (v5.MIGRATE_STATUS !== "failed" || v5.REASON !== "parar_origen") fallo("api-stop: " + JSON.stringify(v5));
  if (v5.ROLLED_BACK !== "1" || v5.SOURCE_STOPPED !== "0" || v5.RELEASE_ID !== apiStopRid) fallo("api-stop rollback: " + JSON.stringify(v5));
  if (s5.nativeApi !== "") fallo("api-stop dejo current: " + s5.nativeApi);
  if (s5.apiCaddy !== "") fallo("api-stop dejo caddy");
  if (s5.enabled.some((u) => u.startsWith("pier-api@"))) fallo("api-stop dejo unidad habilitada");
  if (fs.existsSync(path.join(estado, "unit-pier-api@" + apiStopRid + ".service.pid"))) fallo("api-stop dejo instancia destino corriendo");
  if (s5.healthSrcApi !== "200") fallo("api-stop origen no responde 200: " + s5.healthSrcApi);

  const v6 = rc("legacy");
  const s6 = snap("legacy");
  if (v6.MIGRATE_STATUS !== "failed" || v6.REASON !== "env_faltante") fallo("legacy: " + JSON.stringify(v6));
  if (!(v6.FALTAN || "").split(" ").includes("SECRET_KEY")) fallo("legacy faltan: " + v6.FALTAN);
  if ((v6.FALTAN || "").split(" ").includes("APP_ENV")) fallo("legacy falto APP_ENV: " + v6.FALTAN);
  if (v6.ROLLED_BACK !== "0") fallo("legacy rolled_back: " + v6.ROLLED_BACK);
  if (s6.composeBlog !== s3.composeBlog) fallo("legacy movio el sitio blog");
  if (fs.existsSync(path.join(root, "srv/hosting/legacy"))) fallo("legacy creo directorio destino");
  if (s6.healthSrcLegacy !== "200") fallo("legacy origen no responde 200: " + s6.healthSrcLegacy);

  const v7 = rc("nocoolify");
  if (v7.MIGRATE_STATUS !== "failed" || v7.REASON !== "no_coolify" || v7.ROLLED_BACK !== "0") fallo("nocoolify: " + JSON.stringify(v7));
  if (snap("nocoolify").healthCompose !== "200") fallo("nocoolify altero el sitio blog");
  if (apiRotoRid === "" || apiRotoRid === apiStopRid) fallo("release ids de api invalidos");
  console.log("contenedor->nativo, nativo->compose, idempotente, rollbacks healthcheck/parar_origen, env_faltante y no_coolify ok");
})().catch((e) => { console.error(e.message); process.exit(1); });

