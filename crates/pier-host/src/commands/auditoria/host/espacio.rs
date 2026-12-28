/*
 * espacio — Inventario de solo lectura de disco y backups de un target.
 *
 * df/du/inodos, ocupacion de /data y del taller, backups con fecha y
 * tamano, estado de Docker y trabajos periodicos (cron/timers). No
 * escribe nada en remoto.
 */

use pier_core::config::Settings;
use pier_core::error::CoolifyError;
use pier_ssh::ssh_client::SshClient;

use std::path::Path;

pub const SCRIPT_ESPACIO: &str = concat!(
    "hostname; echo ==DF==; df -h /; df -i / | tail -1; ",
    "echo ==DATA==; du -sh /data/* 2>/dev/null | sort -hr | head -15; ",
    "echo ==TALLER==; du -sh ~/taller/* 2>/dev/null | sort -hr | head -10; ",
    "echo ==VARTMP==; du -sh /var/tmp/* 2>/dev/null | sort -hr | head -5; ",
    "echo ==DOCKER==; docker system df 2>/dev/null || true; ",
    "echo ==BACKUPS_RECIENTES==; find /data/backups /data/incident-backups -type f -printf '%TY-%Tm-%Td %s %p\\n' 2>/dev/null | sort -r | head -30; ",
    "echo ==CRON_ROOT==; crontab -l 2>/dev/null; ",
    "echo ==TIMERS_CM==; systemctl list-timers --all --no-pager 2>/dev/null | grep -E 'cm-|UNIT' | head -15; true"
);

pub async fn execute(
    config_path: &Path,
    target_name: Option<&str>,
) -> std::result::Result<(), CoolifyError> {
    let settings = Settings::load(config_path)?;
    let vps_config = match target_name {
        Some(name) => &settings.get_target(name)?.vps,
        None => &settings.vps,
    };
    let mut ssh = SshClient::from_vps(vps_config);
    ssh.connect().await?;
    let result = ssh.execute(SCRIPT_ESPACIO).await?;
    if !result.stdout.is_empty() {
        print!("{}", result.stdout);
    }
    if !result.stderr.is_empty() {
        eprint!("{}", result.stderr);
    }
    if !result.success() {
        return Err(CoolifyError::Docker {
            exit_code: result.exit_code,
            stderr: format!("espacio fallo (exit {})", result.exit_code),
        });
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn script_es_solo_lectura() {
        for prohibido in ["rm ", "mv ", "docker system prune", "apt-get", "systemctl restart", " > /"] {
            assert!(!SCRIPT_ESPACIO.contains(prohibido), "el script no debe contener: {prohibido}");
        }
        assert!(SCRIPT_ESPACIO.contains("df -h"));
        assert!(SCRIPT_ESPACIO.contains("/data/backups"));
    }
}