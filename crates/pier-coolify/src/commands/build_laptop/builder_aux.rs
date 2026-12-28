/* Bloque extraido a modulo propio para mantener el archivo bajo el tope de lineas. */
use super::*;

/* Limpieza del build host tras descargar: tgz y directorio efímero. Las imágenes
 * taggeadas se conservan como caché; las colgadas (dangling) se podan. */
pub(super) async fn limpiar_build_host(
    ssh: &mut SshClient,
    imagen: &ImagenRemota,
) -> std::result::Result<(), CoolifyError> {
    ssh.execute(&format!("rm -rf {}", sh_quote(&imagen.remote_dir)))
        .await?;
    ssh.execute("docker image prune -f >/dev/null 2>&1 || true")
        .await?;
    Ok(())
}

/* Script de la 89 (llega por stdin a `bash -s`). Verifica el sha256 antes de
 * enviar. El trap borra el known_hosts temporal, el directorio efímero y las
 * colgadas, también si el scp falla. */
pub(super) fn script_relevo_89(
    imagen: &ImagenRemota,
    destino_usuario_ip: &str,
    lineas_kh: &[String],
    destino_remoto: &str,
) -> String {
    let mut s = String::from("set -u\numask 077\nKH=\"$(mktemp)\"\n");
    s.push_str(&format!("DIR={}\n", sh_quote(&imagen.remote_dir)));
    s.push_str(
        r#"trap 'rm -f "$KH"; rm -rf "$DIR"; docker image prune -f >/dev/null 2>&1 || true' EXIT
"#,
    );
    let lineas: Vec<String> = lineas_kh.iter().map(|l| sh_quote(l)).collect();
    s.push_str(&format!("printf '%s\\n' {} > \"$KH\"\n", lineas.join(" ")));
    s.push_str(&format!("TGZ={}\n", sh_quote(&imagen.remote_tgz)));
    s.push_str("ACTUAL=\"$(sha256sum \"$TGZ\" | cut -c1-64)\"\n");
    s.push_str(&format!(
        "[ \"$ACTUAL\" = {} ] || {{ echo \"sha256 en build host no coincide: $ACTUAL\" >&2; exit 20; }}\n",
        sh_quote(&imagen.sha256)
    ));
    s.push_str(&format!(
        "scp -q -o BatchMode=yes -o StrictHostKeyChecking=yes -o UserKnownHostsFile=\"$KH\" -o ConnectTimeout=30 \"$TGZ\" {}:{}\n",
        sh_quote(destino_usuario_ip),
        sh_quote(destino_remoto)
    ));
    s
}

/* Script del laptop (Git Bash): agente temporal con las claves, `ssh -A` a la 89 y
 * el script de la 89 por stdin. El agente se mata al salir (trap). Sin passphrase
 * (ssh-add no puede pedirla sin terminal): el fallo se reporta, no se reintenta. */
pub(super) fn script_laptop(build_host: &VpsConfig, clave_build: &Path, claves: &[PathBuf]) -> String {
    let mut s = String::from("set -u\n");
    s.push_str(
        "eval \"$(ssh-agent -s)\" >/dev/null || { echo 'ssh-agent no arranca' >&2; exit 10; }\n",
    );
    s.push_str("trap 'ssh-agent -k >/dev/null 2>&1' EXIT\n");
    for clave in claves {
        let ruta = ruta_bash(clave);
        s.push_str(&format!(
            "ssh-add {} >/dev/null 2>&1 || {{ echo 'ssh-add fallo con {}: clave inexistente o con passphrase' >&2; exit 11; }}\n",
            sh_quote(&ruta),
            ruta
        ));
    }
    s.push_str(&format!(
        "ssh -A -i {} -o IdentitiesOnly=yes -o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=30 -o ServerAliveInterval=30 {} 'bash -s'\n",
        sh_quote(&ruta_bash(clave_build)),
        sh_quote(&format!("{}@{}", build_host.user, build_host.ip))
    ));
    s.push_str("exit $?\n");
    s
}

/* Líneas de known_hosts que corresponden a `ip` (plano o `[ip]:puerto`). Los hosts
 * hasheados (`|1|...`) no se pueden casar y se ignoran. */
pub(super) fn lineas_known_hosts(contenido: &str, ip: &str) -> Vec<String> {
    let prefijo_puerto = format!("[{ip}]:");
    contenido
        .lines()
        .filter(|linea| {
            let linea = linea.trim();
            let host = linea.split_whitespace().next().unwrap_or("");
            !linea.is_empty()
                && !linea.starts_with('#')
                && !host.starts_with('|')
                && host
                    .split(',')
                    .any(|h| h == ip || h.starts_with(&prefijo_puerto))
        })
        .map(|linea| linea.trim().to_string())
        .collect()
}

/* Misma resolución de clave que SshClient: `sshKey` o ~/.ssh/id_ed25519 / id_rsa. */
pub(super) fn clave_laptop(vps: &VpsConfig) -> std::result::Result<PathBuf, CoolifyError> {
    if let Some(ruta) = vps.ssh_key.as_deref() {
        return Ok(PathBuf::from(ruta));
    }
    let ssh_dir = pier_core::infra::home::home_dir()
        .ok_or_else(|| {
            CoolifyError::Validation("Sin carpeta home para buscar la clave SSH".into())
        })?
        .join(".ssh");
    for nombre in ["id_ed25519", "id_rsa"] {
        let ruta = ssh_dir.join(nombre);
        if ruta.is_file() {
            validar_clave(&ssh_dir, &ruta)?;
            return Ok(ruta);
        }
    }
    Err(CoolifyError::Validation(format!(
        "No hay clave SSH para {} (sshKey en settings o {}/id_ed25519)",
        vps.ip,
        ssh_dir.display()
    )))
}

/* canonicalize solo para la comprobación: la ruta devuelta va a
 * `ssh -i` y en Windows la forma verbatim (`\\?\C:\...`) es la que
 * deja colgado al cliente docker (ver execute_file). */
pub(super) fn validar_clave(ssh_dir: &std::path::Path, ruta: &std::path::Path) -> std::result::Result<(), CoolifyError> {
    if let (Ok(dir), Ok(destino)) = (ssh_dir.canonicalize(), ruta.canonicalize()) {
        if !destino.starts_with(&dir) {
            return Err(CoolifyError::Validation(format!(
                "La clave SSH '{}' escapa de {}",
                ruta.display(),
                ssh_dir.display()
            )));
        }
    }
    Ok(())
}

pub(super) fn known_hosts_laptop() -> std::result::Result<PathBuf, CoolifyError> {
    pier_core::infra::home::home_dir()
        .map(|home| home.join(".ssh").join("known_hosts"))
        .ok_or_else(|| CoolifyError::Validation("Sin carpeta home para known_hosts".into()))
}

/* Git Bash del laptop; `CM_GIT_BASH` lo sobrescribe si Git no está en la ruta por defecto. */
pub(super) fn git_bash() -> std::result::Result<PathBuf, CoolifyError> {
    let ruta = std::env::var_os("CM_GIT_BASH")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(GIT_BASH_DEFECTO));
    if !ruta.exists() {
        return Err(CoolifyError::Validation(format!(
            "No existe Git Bash en '{}' (define CM_GIT_BASH)",
            ruta.display()
        )));
    }
    Ok(ruta)
}

/* Ruta Windows → forma que entiende el bash de MSYS. */
pub(super) fn ruta_bash(ruta: &Path) -> String {
    ruta.display().to_string().replace('\\', "/")
}

/* Error con la cola del log remoto para diagnosticar sin entrar por SSH. */
pub(super) async fn cola_remota(ssh: &mut SshClient, etapa: &str, log: &str, exit_code: i32) -> CoolifyError {
    /* execute_long_running conserva el log si falla: aquí se lee y se borra. */
    let cola = ssh
        .execute(&format!(
            "tail -n 30 {0} 2>/dev/null; rm -f {0}",
            sh_quote(log)
        ))
        .await
        .map(|out| out.stdout)
        .unwrap_or_else(|_| "(no se pudo leer el log remoto)".into());
    CoolifyError::Validation(format!(
        "{etapa} en la VPS de build falló (exit {exit_code}). Cola:\n{}",
        cola.trim()
    ))
}

pub(super) fn ultimas_lineas(texto: &str) -> String {
    let lineas: Vec<&str> = texto.lines().collect();
    let desde = lineas.len().saturating_sub(30);
    lineas[desde..].join("\n").trim().to_string()
}

/* Comillas simples seguras para `sh -c` (el comando remoto pasa por sh). */
pub(super) fn sh_quote(valor: &str) -> String {
    format!("'{}'", valor.replace('\'', "'\\''"))
}

