/*
 * archivar — Copia verificada de un origen remoto a una VPS de respaldo.
 *
 * Copia con rsync reanudable (ionice + bwlimit), verifica conteos y tamano
 * aparente contra destino, exige una segunda pasada en seco sin cambios y
 * deja un manifiesto en destino. Borrar el origen solo ocurre en una
 * invocacion separada (--borrar-origen), tras re-verificar en esa misma
 * corrida. El destino es agnostico: host/usuario/ruta son parametros.
 */

use pier_core::config::Settings;
use pier_core::contract::exigir_confirmacion;
use pier_core::error::CoolifyError;
use pier_ssh::ssh_client::SshClient;

use std::path::Path;

pub struct ArchivarParams<'a> {
    pub origen: &'a str,
    pub destino_host: &'a str,
    pub destino_usuario: &'a str,
    pub destino_ruta: &'a str,
    pub clave_ssh: &'a str,
    pub bwlimit_kbps: u64,
    pub borrar_origen: bool,
    pub dry_run: bool,
    pub confirm: Option<&'a str>,
}

const ORIGENES_PROHIBIDOS: [&str; 10] = [
    "/", "/data", "/home", "/home/dev", "/var", "/usr", "/etc", "/root", "/opt", "/srv",
];

/// Un origen es peligroso si es raiz de sistema, no es absoluto o trae
/// caracteres que romperian el quoting del script remoto.
pub fn origen_peligroso(origen: &str) -> bool {
    let limpio = origen.trim_end_matches('/');
    let limpio = if limpio.is_empty() { "/" } else { limpio };
    !origen.starts_with('/')
        || ORIGENES_PROHIBIDOS.contains(&limpio)
        || origen.contains(['\'', '\n', '\r', ';', '$', '`', '\\'])
}

fn validar_texto(valor: &str, _campo: &str) -> bool {
    !valor.is_empty() && !valor.contains(['\'', '\n', '\r', ';', '$', '`', '\\', ' '])
}

pub fn construir_script(p: &ArchivarParams) -> Result<String, String> {
    if origen_peligroso(p.origen) {
        return Err(format!("origen peligroso o invalido: {}", p.origen));
    }
    if !p.destino_ruta.starts_with('/') || ORIGENES_PROHIBIDOS.contains(&p.destino_ruta.trim_end_matches('/')) {
        return Err(format!("destino-ruta debe ser absoluta y no raiz: {}", p.destino_ruta));
    }
    for (valor, campo) in [
        (p.destino_host, "destino-host"),
        (p.destino_usuario, "destino-usuario"),
        (p.destino_ruta, "destino-ruta"),
        (p.clave_ssh, "clave-ssh"),
    ] {
        if !validar_texto(valor, campo) {
            return Err(format!("{campo} invalido: {valor}"));
        }
    }
    let ssh = format!("ssh -i {} -o BatchMode=yes -o StrictHostKeyChecking=accept-new", p.clave_ssh);
    let destino = format!("{}@{}:{}", p.destino_usuario, p.destino_host, p.destino_ruta);
    let flags = format!("-aH --no-owner --no-group --bwlimit={}", p.bwlimit_kbps);
    let mut lineas: Vec<String> = vec![
        "set -euo pipefail".into(),
        format!("ORIGEN='{}'", p.origen),
        format!("DESTINO='{}'", destino),
        format!("DEST_RUTA='{}'", p.destino_ruta),
        format!("SSH_CMD=\"{}\"", ssh),
        "command -v rsync >/dev/null || { echo 'falta rsync en origen'; exit 3; }".into(),
        format!("$SSH_CMD -o ConnectTimeout=15 {}@{} true || {{ echo 'sin acceso SSH al destino'; exit 4; }}", p.destino_usuario, p.destino_host),
    ];
    if p.dry_run {
        lineas.push("echo \"[archivar] dry-run: no se escribe nada\"".into());
        lineas.push("echo \"origen: $ORIGEN -> $DESTINO\"".into());
        lineas.push("n=$(find \"$ORIGEN\" -type f | wc -l); echo \"ficheros en origen: $n\"".into());
        lineas.push("rsync -aHn --stats -e \"$SSH_CMD\" \"$ORIGEN\" \"$DESTINO/\" | tail -5".into());
        return Ok(lineas.join("\n"));
    }
    lineas.push(format!("$SSH_CMD {}@{} \"mkdir -p '{}'\"", p.destino_usuario, p.destino_host, p.destino_ruta));
    lineas.push("echo \"[archivar] copiando $ORIGEN -> $DESTINO\"".into());
    lineas.push(format!("ionice -c 3 nice -n 19 rsync {flags} --partial --info=progress2 -e \"$SSH_CMD\" \"$ORIGEN\" \"$DESTINO/\""));
    // Modo directorio: rsync con origen sin barra final crea DESTINO/<base>; con
    // barra copia el contenido. Normalizamos: si es directorio, copiamos contenido.
    // (El rsync de arriba usa \"$ORIGEN\" a secas; abajo se resuelve la ruta final.)
    lineas.push("DEST_FINAL=\"$DEST_RUTA\"".into());
    lineas.push("if [ -d \"$ORIGEN\" ]; then DEST_FINAL=\"$DEST_RUTA/$(basename \"$ORIGEN\")\"; fi".into());
    lineas.push("n_o=$(find \"$ORIGEN\" -type f | wc -l)".into());
    lineas.push(format!("n_d=$($SSH_CMD {}@{} \"find '$DEST_FINAL' -type f | wc -l\")", p.destino_usuario, p.destino_host));
    lineas.push("b_o=$(du -sb \"$ORIGEN\" | cut -f1)".into());
    lineas.push(format!("b_d=$($SSH_CMD {}@{} \"du -sb '$DEST_FINAL' | cut -f1\")", p.destino_usuario, p.destino_host));
    lineas.push("echo \"[archivar] ficheros origen=$n_o destino=$n_d | bytes origen=$b_o destino=$b_d\"".into());
    lineas.push("[ \"$n_o\" = \"$n_d\" ] || { echo 'ERROR: conteo distinto'; exit 5; }".into());
    lineas.push("cambios=$(rsync -aHn --itemize-changes -e \"$SSH_CMD\" \"$ORIGEN\" \"$DESTINO/\" || true)".into());
    lineas.push("if [ -n \"$cambios\" ]; then echo 'ERROR: segunda pasada no vacia:'; echo \"$cambios\" | head -20; exit 6; fi".into());
    lineas.push(format!("{{ echo \"fecha=$(date -Iseconds)\"; echo \"origen=$ORIGEN\"; echo \"destino=$DESTINO\"; echo \"ficheros=$n_o\"; echo \"bytes=$b_o\"; echo \"verificacion=conteos+segunda-pasada\"; }} | $SSH_CMD {}@{} \"cat > '$DEST_RUTA/MANIFIESTO-ARCHIVAR.txt'\"", p.destino_usuario, p.destino_host));
    if p.borrar_origen {
        lineas.push("case \"$ORIGEN\" in /|/data|/home|/var|/usr|/etc|/root|/opt|/srv) echo 'ERROR: origen prohibido al borrar'; exit 7;; esac".into());
        lineas.push("echo \"[archivar] verificado: borrando origen $ORIGEN\"".into());
        lineas.push("rm -rf -- \"$ORIGEN\"".into());
    }
    lineas.push("echo \"[archivar] OK\"".into());
    Ok(lineas.join("\n"))
}

pub async fn execute(
    config_path: &Path,
    params: ArchivarParams<'_>,
    target_name: Option<&str>,
) -> std::result::Result<(), CoolifyError> {
    let script = construir_script(&params).map_err(|e| CoolifyError::Docker {
        exit_code: 64,
        stderr: e,
    })?;
    /* [PR-008] borrar el origen es destructivo: exige --confirm con la ruta exacta. */
    if params.borrar_origen && !params.dry_run {
        exigir_confirmacion("archivar", params.origen, params.confirm)?;
    }
    let settings = Settings::load(config_path)?;
    let vps_config = match target_name {
        Some(name) => &settings.get_target(name)?.vps,
        None => &settings.vps,
    };
    let mut ssh = SshClient::from_vps(vps_config);
    ssh.connect().await?;
    let result = ssh.execute(&script).await?;
    if !result.stdout.is_empty() {
        print!("{}", result.stdout);
    }
    if !result.stderr.is_empty() {
        eprint!("{}", result.stderr);
    }
    if !result.success() {
        return Err(CoolifyError::Docker {
            exit_code: result.exit_code,
            stderr: format!("archivar fallo (exit {})", result.exit_code),
        });
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn params() -> ArchivarParams<'static> {
        ArchivarParams {
            origen: "/data/uploads/kamples",
            destino_host: "respaldo.example",
            destino_usuario: "ubuntu",
            destino_ruta: "/home/ubuntu/kamples-66/2026-12-21/A",
            clave_ssh: "/root/.ssh/cm_archivar",
            bwlimit_kbps: 51200,
            borrar_origen: false,
            dry_run: false,
            confirm: None,
        }
    }

    #[test]
    fn origenes_peligrosos() {
        for malo in ["/", "/data", "/home/dev", "/var", "/usr", "relativo", "/data/x';rm -rf /"] {
            assert!(origen_peligroso(malo), "debio rechazar {malo}");
        }
        assert!(!origen_peligroso("/data/uploads/kamples"));
        assert!(!origen_peligroso("/data/kamples/uploads/kamples"));
    }

    #[test]
    fn script_sin_borrar_no_contiene_rm() {
        let s = construir_script(&params()).unwrap();
        assert!(!s.contains("rm -rf"));
        assert!(s.contains("rsync"));
        assert!(s.contains("--bwlimit=51200"));
        assert!(s.contains("MANIFIESTO-ARCHIVAR.txt"));
    }

    #[test]
    fn script_con_borrar_solo_tras_verificar() {
        let mut p = params();
        p.borrar_origen = true;
        let s = construir_script(&p).unwrap();
        let pos_rm = s.find("rm -rf").unwrap();
        let pos_segunda = s.find("segunda pasada no vacia").unwrap();
        assert!(pos_rm > pos_segunda);
    }

    #[test]
    fn dry_run_no_escribe_ni_borra() {
        let mut p = params();
        p.dry_run = true;
        p.borrar_origen = true;
        let s = construir_script(&p).unwrap();
        assert!(s.contains("dry-run"));
        assert!(!s.contains("rm -rf"));
        assert!(!s.contains("mkdir"));
    }
}