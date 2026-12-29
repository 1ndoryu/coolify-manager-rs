/*
 * Operaciones Docker sobre SSH.
 * Encuentra contenedores, ejecuta comandos dentro de ellos y transfiere archivos.
 */

use pier_core::domain::{CommandOutput, ContainerFilter};
use pier_core::error::{CoolifyError, SshError};
use crate::ssh_client::SshClient;

pub use crate::docker_exacto::{es_id_exacto, find_container_exacto, seleccionar_contenedor_exacto};

/// Ejecuta un comando dentro de un contenedor Docker via SSH.
pub async fn docker_exec(
    ssh: &SshClient,
    container_id: &str,
    command: &str,
) -> std::result::Result<CommandOutput, CoolifyError> {
    docker_exec_with_shell_fallback(ssh, container_id, command, None).await
}

/// Ejecuta un comando como usuario www-data dentro del contenedor.
pub async fn docker_exec_as_www(
    ssh: &SshClient,
    container_id: &str,
    command: &str,
) -> std::result::Result<CommandOutput, CoolifyError> {
    docker_exec_with_shell_fallback(ssh, container_id, command, Some("www-data")).await
}

async fn docker_exec_with_shell_fallback(
    ssh: &SshClient,
    container_id: &str,
    command: &str,
    user: Option<&str>,
) -> std::result::Result<CommandOutput, CoolifyError> {
    let escaped_command = escape_single_quotes(command);

    for shell in ["bash", "sh"] { // sentinela-ok(shell-interpolado): shell fijo bash/sh; el comando va escapado con escape_single_quotes
        let cmd = match user {
            Some(user) => format!(
                "docker exec -u {} {} {} -c '{}'",
                user, container_id, shell, escaped_command
            ),
            None => format!(
                "docker exec {} {} -c '{}'",
                container_id, shell, escaped_command
            ),
        };

        let result = ssh.execute(&cmd).await?;
        let shell_missing_output = format!("{}\n{}", result.stdout, result.stderr);
        if shell == "bash"
            && !result.success()
            && shell_missing_output.contains("executable file not found in $PATH")
        {
            continue;
        }

        return Ok(result);
    }

    Err(CoolifyError::Validation("docker exec: shells bash/sh no disponibles".into()))
}

/// Busca un contenedor Docker por filtro (UUID del stack, nombre, imagen).
pub async fn find_container(
    ssh: &SshClient,
    filter: &ContainerFilter,
) -> std::result::Result<String, CoolifyError> {
    /* Combinar UUID + nombre/imagen cuando ambos estan disponibles (busqueda precisa) */
    if let Some(ref uuid) = filter.stack_uuid {
        if let Some(ref name) = filter.name_contains {
            let cmd = format!(
                "docker ps --format '{{{{.ID}}}} {{{{.Names}}}} {{{{.Image}}}}' | grep -i '{}' | grep -i '{}' | head -1 | awk '{{print $1}}'",
                uuid, name
            );
            let result = ssh.execute(&cmd).await?;
            let id = result.stdout.trim().to_string();
            if !id.is_empty() {
                return Ok(id);
            }
        }
        if let Some(ref image) = filter.image_contains {
            let cmd = format!(
                "docker ps --format '{{{{.ID}}}} {{{{.Names}}}} {{{{.Image}}}}' | grep -i '{}' | grep -i '{}' | head -1 | awk '{{print $1}}'",
                uuid, image
            );
            let result = ssh.execute(&cmd).await?;
            let id = result.stdout.trim().to_string();
            if !id.is_empty() {
                return Ok(id);
            }
        }

        /* Fallback: UUID solo (cuando no hay filtros adicionales) */
        if filter.name_contains.is_none() && filter.image_contains.is_none() {
            let cmd = format!(
                "docker ps --format '{{{{.ID}}}} {{{{.Names}}}} {{{{.Image}}}}' | grep -i '{}' | head -1 | awk '{{print $1}}'",
                uuid
            );
            let result = ssh.execute(&cmd).await?;
            let id = result.stdout.trim().to_string();
            if !id.is_empty() {
                return Ok(id);
            }
        }

        return Err(SshError::ContainerNotFound {
            filter: format!("{:?}", filter),
        }
        .into());
    }

    /* Buscar por nombre */
    if let Some(ref name) = filter.name_contains {
        let cmd = format!(
            "docker ps --format '{{{{.ID}}}} {{{{.Names}}}}' | grep -i '{}' | head -1 | awk '{{print $1}}'",
            name
        );
        let result = ssh.execute(&cmd).await?;
        let id = result.stdout.trim().to_string();
        if !id.is_empty() {
            return Ok(id);
        }
    }

    /* Buscar por imagen */
    if let Some(ref image) = filter.image_contains {
        let cmd = format!(
            "docker ps --format '{{{{.ID}}}} {{{{.Image}}}}' | grep -i '{}' | head -1 | awk '{{print $1}}'",
            image
        );
        let result = ssh.execute(&cmd).await?;
        let id = result.stdout.trim().to_string();
        if !id.is_empty() {
            return Ok(id);
        }
    }

    Err(SshError::ContainerNotFound {
        filter: format!("{:?}", filter),
    }
    .into())
}

/// Busca el contenedor WordPress de un stack.
pub async fn find_wordpress_container(
    ssh: &SshClient,
    stack_uuid: &str,
) -> std::result::Result<String, CoolifyError> {
    find_container(
        ssh,
        &ContainerFilter {
            stack_uuid: Some(stack_uuid.to_string()),
            name_contains: Some("wordpress".to_string()),
            image_contains: Some("wordpress".to_string()),
        },
    )
    .await
}

/// Busca el contenedor site (Nginx estatico) de un stack.
pub async fn find_site_container(
    ssh: &SshClient,
    stack_uuid: &str,
) -> std::result::Result<String, CoolifyError> {
    find_container(
        ssh,
        &ContainerFilter {
            stack_uuid: Some(stack_uuid.to_string()),
            name_contains: Some("site".to_string()),
            image_contains: Some("nginx".to_string()),
        },
    )
    .await
}

/// Busca el contenedor MariaDB de un stack.
pub async fn find_mariadb_container(
    ssh: &SshClient,
    stack_uuid: &str,
) -> std::result::Result<String, CoolifyError> {
    find_container(
        ssh,
        &ContainerFilter {
            stack_uuid: Some(stack_uuid.to_string()),
            name_contains: Some("mariadb".to_string()),
            image_contains: Some("mariadb".to_string()),
        },
    )
    .await
}

/// Busca el contenedor PostgreSQL de un stack.
pub async fn find_postgres_container(
    ssh: &SshClient,
    stack_uuid: &str,
) -> std::result::Result<String, CoolifyError> {
    find_container(
        ssh,
        &ContainerFilter {
            stack_uuid: Some(stack_uuid.to_string()),
            name_contains: Some("postgres".to_string()),
            image_contains: Some("postgres".to_string()),
        },
    )
    .await
}

/// Busca el contenedor app (Rust/glory) de un stack.
pub async fn find_app_container(
    ssh: &SshClient,
    stack_uuid: &str,
) -> std::result::Result<String, CoolifyError> {
    find_container(
        ssh,
        &ContainerFilter {
            stack_uuid: Some(stack_uuid.to_string()),
            name_contains: Some("app".to_string()),
            image_contains: Some("glory".to_string()),
        },
    )
    .await
}

/// Busca el contenedor WebSocket (Bun) de un stack.
pub async fn find_websocket_container(
    ssh: &SshClient,
    stack_uuid: &str,
) -> std::result::Result<String, CoolifyError> {
    find_container(
        ssh,
        &ContainerFilter {
            stack_uuid: Some(stack_uuid.to_string()),
            name_contains: Some("websocket".to_string()),
            image_contains: Some("bun".to_string()),
        },
    )
    .await
}

/// Copia un archivo local a un contenedor Docker.
pub async fn copy_to_container(
    ssh: &SshClient,
    local_path: &std::path::Path,
    container_id: &str,
    container_path: &str,
) -> std::result::Result<(), CoolifyError> {
    /* Subir archivo al host primero, luego copiar al contenedor */
    /* Usar streamed para soportar archivos grandes (>2MB) sin bloqueo por base64 */
    let tmp_remote = format!("/tmp/cm_upload_{}", uuid::Uuid::new_v4());
    ssh.upload_file_streamed(local_path, &tmp_remote).await?;

    let cmd = format!(
        "docker cp {} {}:{}",
        tmp_remote, container_id, container_path
    );
    let result = ssh.execute(&cmd).await?;

    /* Limpiar archivo temporal */
    let _ = ssh.execute(&format!("rm -f {}", tmp_remote)).await;

    if !result.success() {
        return Err(SshError::CommandFailed {
            exit_code: result.exit_code,
            stderr: result.stderr,
        }
        .into());
    }

    Ok(())
}

/// Copia un archivo desde un contenedor Docker al host local.
pub async fn copy_from_container(
    ssh: &SshClient,
    container_id: &str,
    container_path: &str,
    local_path: &std::path::Path,
) -> std::result::Result<(), CoolifyError> {
    let tmp_remote = format!("/tmp/cm_download_{}", uuid::Uuid::new_v4());

    let cmd = format!(
        "docker cp {}:{} {}",
        container_id, container_path, tmp_remote
    );
    let result = ssh.execute(&cmd).await?;

    if !result.success() {
        return Err(SshError::CommandFailed {
            exit_code: result.exit_code,
            stderr: result.stderr,
        }
        .into());
    }

    /* Usar streamed para soportar archivos grandes (>2MB) sin bloqueo por base64 */
    ssh.download_file_streamed(&tmp_remote, local_path).await?;

    /* Limpiar archivo temporal */
    let _ = ssh.execute(&format!("rm -f {}", tmp_remote)).await;

    Ok(())
}

/* [DIRECT-TRANSFER] Copia archivo del contenedor al host VPS1 sin descargar a local.
 * Usado en flujo server-side donde todo el staging ocurre en VPS1.
 * Ahorra transferir 400+ MB por internet domestico. */
pub async fn copy_from_container_to_host(
    ssh: &SshClient,
    container_id: &str,
    container_path: &str,
    host_path: &str,
) -> std::result::Result<(), CoolifyError> {
    let cmd = format!(
        "docker cp '{}:{}' '{}'",
        container_id, container_path, host_path
    );
    let result = ssh.execute(&cmd).await?;

    if !result.success() {
        return Err(SshError::CommandFailed {
            exit_code: result.exit_code,
            stderr: format!(
                "copy_from_container_to_host fallo ({} → {}): {}",
                container_path, host_path, result.stderr
            ),
        }
        .into());
    }

    Ok(())
}

/// Lista contenedores Docker con formato estructurado.
pub async fn list_containers(
    ssh: &SshClient,
) -> std::result::Result<Vec<ContainerInfo>, CoolifyError> {
    let cmd = "docker ps --format '{{.ID}}|{{.Names}}|{{.Image}}|{{.Status}}'";
    let result = ssh.execute(cmd).await?;

    let containers = result
        .stdout
        .lines()
        .filter(|l| !l.is_empty())
        .filter_map(|line| {
            let parts: Vec<&str> = line.splitn(4, '|').collect();
            if parts.len() >= 4 {
                Some(ContainerInfo {
                    id: parts[0].to_string(),
                    name: parts[1].to_string(),
                    image: parts[2].to_string(),
                    status: parts[3].to_string(),
                })
            } else {
                None
            }
        })
        .collect();

    Ok(containers)
}

#[derive(Debug, Clone)]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
}

/// Escapa comillas simples para uso seguro en bash -c '...'.
fn escape_single_quotes(input: &str) -> String {
    input.replace('\'', "'\\''")
}

/// Espera hasta que al menos un contenedor del stack este corriendo.
/// Sondea cada `interval` segundos hasta un maximo de `timeout` segundos.
pub async fn wait_for_stack_container(
    ssh: &SshClient,
    stack_uuid: &str,
    timeout_secs: u64,
    interval_secs: u64,
) -> std::result::Result<(), CoolifyError> {
    let start = std::time::Instant::now();
    let timeout = std::time::Duration::from_secs(timeout_secs);
    let interval = std::time::Duration::from_secs(interval_secs);

    loop {
        let cmd = format!(
            "docker ps --format '{{{{.Names}}}}' | grep -ci '{}'",
            stack_uuid
        );
        if let Ok(result) = ssh.execute(&cmd).await {
            let count: u32 = result.stdout.trim().parse().unwrap_or(0);
            if count > 0 {
                return Ok(());
            }
        }

        if start.elapsed() >= timeout {
            return Err(CoolifyError::Validation(format!(
                "Timeout esperando contenedores del stack '{}' ({}s)",
                stack_uuid, timeout_secs
            )));
        }

        tokio::time::sleep(interval).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_single_quotes() {
        assert_eq!(escape_single_quotes("hello"), "hello");
        assert_eq!(escape_single_quotes("it's"), "it'\\''s");
        assert_eq!(escape_single_quotes("a'b'c"), "a'\\''b'\\''c");
    }

}
