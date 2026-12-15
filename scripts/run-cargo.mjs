#!/usr/bin/env node

/* Compila y prueba en el taller remoto (VPS principal) a través de `sentinela cargo`.
 *
 * [por que es un shim] `sentinela cargo` ya es el único camino a cargo del área: pone la sesión
 * de Mutagen, el `cm-heavy`, el target del taller y la BD por rama. Este script se conserva solo
 * para no romper los `package.json` que todavía lo llaman; no tiene lógica propia y no debe
 * volver a tenerla: un `ssh … cargo` o un `cargo` suelto perdería cola, target y bases.
 */

import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import path from 'node:path';

const nombre = process.platform === 'win32' ? 'sentinela.exe' : 'sentinela';
const directorios = (process.env.PATH || '').split(path.delimiter).filter(Boolean);
const binario = directorios.map((d) => path.join(d, nombre)).find((ruta) => existsSync(ruta));
if (!binario) {
  console.error(`run-cargo: no encuentro ${nombre} en el PATH; instálalo con \`sentinela self-install\``);
  process.exit(1);
}

const r = spawnSync(binario, ['cargo', ...process.argv.slice(2)], { stdio: 'inherit' });
process.exit(r.status ?? 1);
