/*! Espera y verificación tras parar, arrancar o reiniciar un sitio.

[por que] La API de Coolify responde 202 cuando acepta la orden, no cuando el contenedor está
arriba. Sin esperar y comprobar (`docker ps` y health), un `stop`/`restart` impreso como listo
puede dejar el sitio caído sin que el comando lo diga. Y en un sitio Rust la imagen vive solo
en el host (`cm-local/`): si se podó, Coolify para el servicio y ya no puede levantarlo.

[por que funciones puras para la orden y el recuento] Así la decisión («¿está arriba?»,
«¿existe la imagen?») se prueba sin SSH, con salidas reales de `docker ps` y de un inspect
vacío. */

use std::time::Duration;

use pier_core::error::CoolifyError;
use pier_ssh::ssh_client::SshClient;

/// Cuántos segundos se espera a que el stack llegue al estado pedido.
pub const ESPERA_SECS: u64 = 60;
/// Intervalo entre sondeos de `docker ps`.
pub const INTERVALO_SECS: u64 = 2;

/// Cita un texto para una orden de shell con comillas simples.
fn cita(texto: &str) -> String {
    format!("'{}'", texto.replace('\'', "'\\''"))
}

/// `docker ps` del stack: nombre y estado, una línea por contenedor.
pub fn comando_ps(stack_uuid: &str) -> String {
    format!(
        "docker ps --format '{{{{.Names}}}}|{{{{.Status}}}}' | grep -i {} || true",
        cita(stack_uuid)
    )
}

/// Orden que comprueba que una imagen existe en el host.
pub fn comando_imagen(image_ref: &str) -> String {
    format!("docker image inspect --format '{{{{.Id}}}}' {}", cita(image_ref))
}

/// Cuenta contenedores del stack `stack_uuid` que están arriba (no en `Restarting`).
///
/// [por que filtra por nombre] El `grep` de la orden ya filtra, pero un nombre de otro stack
/// puede contener el mismo texto; se comprueba aquí también para no contar de más.
pub fn contenedores_arriba(salida: &str, stack_uuid: &str) -> usize {
    let uuid = stack_uuid.to_lowercase();
    salida
        .lines()
        .filter(|linea| {
            let (nombre, estado) = linea.rsplit_once('|').unwrap_or(("", linea));
            nombre.to_lowercase().contains(&uuid)
                && (estado.contains("Up") || estado.contains("healthy"))
                && !estado.contains("Restarting")
        })
        .count()
}

/// `true` si `docker image inspect` devolvió un id de imagen.
pub fn imagen_cargada(salida: &str) -> bool {
    !salida.trim().is_empty()
}

/// Espera hasta que el stack tenga al menos un contenedor arriba.
pub async fn esperar_contenedores_arriba(
    ssh: &SshClient,
    stack_uuid: &str,
    espera: Duration,
) -> std::result::Result<(), CoolifyError> {
    esperar(ssh, stack_uuid, espera, true).await
}

/// Espera hasta que el stack no tenga ningún contenedor corriendo.
pub async fn esperar_stack_parado(
    ssh: &SshClient,
    stack_uuid: &str,
    espera: Duration,
) -> std::result::Result<(), CoolifyError> {
    esperar(ssh, stack_uuid, espera, false).await
}

async fn esperar(
    ssh: &SshClient,
    stack_uuid: &str,
    espera: Duration,
    quiere_arriba: bool,
) -> std::result::Result<(), CoolifyError> {
    let inicio = std::time::Instant::now();
    loop {
        let salida = ssh.execute(&comando_ps(stack_uuid)).await?;
        let arriba = contenedores_arriba(&salida.stdout, stack_uuid);
        if (arriba > 0) == quiere_arriba {
            return Ok(());
        }
        if inicio.elapsed() >= espera {
            let que = if quiere_arriba { "arriba" } else { "parado" };
            return Err(CoolifyError::Validation(format!(
                "Timeout esperando el stack '{}' {que} tras {}s: {arriba} contenedor(es) corriendo. Comprueba con: docker ps -a | grep {}",
                stack_uuid,
                espera.as_secs(),
                stack_uuid
            )));
        }
        tokio::time::sleep(Duration::from_secs(INTERVALO_SECS)).await;
    }
}

/// Falla si la imagen local no está cargada en el host.
///
/// [por que antes de levantar] Un sitio Rust usa una imagen que no está en ningún registry: si
/// falta, Coolify para el servicio y no puede recrearlo (incidente 2026-10-18).
pub async fn comprobar_imagen_local(
    ssh: &SshClient,
    image_ref: &str,
) -> std::result::Result<(), CoolifyError> {
    pier_core::infra::validation::validate_image_ref(image_ref)?;
    let salida = ssh.execute(&comando_imagen(image_ref)).await?;
    if !salida.success() || !imagen_cargada(&salida.stdout) {
        return Err(CoolifyError::Validation(format!(
            "La imagen local '{image_ref}' no está cargada en la VPS; no se arranca el sitio sin ella. Reconstruye con deploy-service o build-laptop."
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_orden_ps_filtra_por_stack_y_no_falla_sin_coincidencias() {
        let orden = comando_ps("abc123");
        assert!(orden.contains("docker ps"));
        assert!(orden.contains("grep -i 'abc123'"));
        assert!(orden.ends_with("|| true"), "{orden}");
    }

    #[test]
    fn cuenta_solo_contenedores_arriba() {
        let salida = "abc123-db|Up 2 minutes\n\
                      abc123-app|Up 30 seconds (healthy)\n\
                      abc123-ws|Restarting (1) 5 seconds ago\n\
                      otro|Up 4 hours\n";
        // El contenedor del stack `otro` no cuenta aunque el grep lo devolviera.
        assert_eq!(contenedores_arriba(salida, "abc123"), 2);
        assert_eq!(contenedores_arriba("abc123-app|Exited (0) 2s ago", "abc123"), 0);
        assert_eq!(contenedores_arriba("", "abc123"), 0);
    }

    #[test]
    fn la_imagen_existe_solo_si_el_inspect_devuelve_id() {
        assert!(imagen_cargada("sha256:abc\n"));
        assert!(!imagen_cargada(""));
        assert!(!imagen_cargada("   \n"));
        let orden = comando_imagen("cm-local/app:abc");
        assert!(orden.contains("docker image inspect"));
        assert!(orden.contains("'cm-local/app:abc'"));
    }
}
