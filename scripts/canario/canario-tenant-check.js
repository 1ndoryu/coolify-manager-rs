// canario PR-013 — verificador node del E2E multi-tenant (lo invoca canario-tenant.sh).
// Modos: audit-ok <out> | audit-cruce <out> <tipo> | audit-disk <out> | plan <out> <err>
const fs = require("fs");

const modo = process.argv[2];
const leer = (ruta) => fs.readFileSync(ruta, "utf8");
const lineas = (texto) => texto.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
const cruces = (texto) => lineas(texto).filter((l) => l.startsWith("CROSSING "));

function exigir(condicion, mensaje) {
  if (!condicion) {
    console.error(mensaje);
    process.exit(1);
  }
}

function auditOk(texto) {
  const ls = lineas(texto);
  const falta = [];
  for (const esperado of [
    "AUDIT_STATUS ok",
    "USER acme ok",
    "USER globex ok",
    "DIR acme root ok 750 pier-t-acme",
    "DIR globex backups ok 700 pier-t-globex",
    "SLICE acme ok",
    "SLICE globex ok",
    "UNIT acme blog ok",
    "NETWORK globex ok",
    "PROBE_SELF acme ok",
    "PROBE_SELF globex ok",
    "PROBE acme globex/root denegado",
    "PROBE acme globex/backups denegado",
    "PROBE globex acme/root denegado",
    "PROBE globex acme/backups denegado",
  ]) {
    if (!ls.includes(esperado)) falta.push(esperado);
  }
  const conCruce = cruces(texto);
  exigir(conCruce.length === 0, "cruces inesperados: " + conCruce.join(" | "));
  exigir(falta.length === 0, "faltan lineas: " + falta.join(" ; "));
  const discos = ls.filter((l) => /^DISK \w+ \d+ \d+ ok$/.test(l));
  exigir(discos.length === 2, "discos ok esperados: " + discos.length);
  console.log("S4=0 (2 tenants, 4 sondas denegadas, cuotas y red ok)");
}

function auditCruce(texto, tipo) {
  const conCruce = cruces(texto).filter((l) => l.includes(" " + tipo + " "));
  exigir(conCruce.length > 0, "no se detecto cruce " + tipo + ": " + texto.slice(0, 300));
  console.log(conCruce.length + " cruce(s) " + tipo + " detectado(s)");
}

function auditDisk(texto) {
  const ls = lineas(texto);
  exigir(cruces(texto).length === 0, "disco no debe generar cruces");
  const over = ls.find((l) => /^DISK globex \d+ 2 over$/.test(l));
  exigir(Boolean(over), "falta DISK globex over");
  exigir(ls.some((l) => l.startsWith("FINDING globex disco_excedido ")), "falta FINDING disco_excedido");
  exigir(ls.includes("AUDIT_STATUS ok"), "estado degradado inesperado");
  console.log(over);
}

function plan(texto, err) {
  const p = JSON.parse(texto.trim());
  exigir(p.kind === "plan" && p.actions.length === 4 && p.changes === 4, "plan inesperado: " + JSON.stringify(p).slice(0, 140));
  const ids = p.actions.map((a) => a.id).sort();
  exigir(
    JSON.stringify(ids) === JSON.stringify(["tenant:acme:dirs", "tenant:acme:network", "tenant:acme:slice", "tenant:acme:user"]),
    "ids inesperados: " + ids.join(",")
  );
  exigir(/^[0-9a-f]{64}$/.test(p.plan_hash), "plan_hash invalido");
  exigir(JSON.stringify(p).includes("acme") && !JSON.stringify(p).includes("clave-db-1"), "plan filtra datos");
  exigir(/plan_hash: [0-9a-f]{64}/.test(err), "stderr sin plan_hash: " + err.slice(0, 80));
  console.log("4 acciones, hash " + p.plan_hash.slice(0, 12));
}

const [a, b] = process.argv.slice(3);
if (modo === "audit-ok") auditOk(leer(a));
else if (modo === "audit-cruce") auditCruce(leer(a), b);
else if (modo === "audit-disk") auditDisk(leer(a));
else if (modo === "plan") plan(leer(a), leer(b));
else {
  console.error("modo desconocido: " + modo);
  process.exit(1);
}
