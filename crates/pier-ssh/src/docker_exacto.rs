/*
 * docker_exacto — seleccion exacta de contenedor por ID (PR-008).
 *
 * exec exige coincidencia exacta: ID Docker de 64 hex en minusculas, nombre
 * del stack por token exacto del uuid y rol esperado. Sin `head -1`: cero
 * candidatos es ContainerNotFound y varios es Validation.
 */

use pier_core::error::{CoolifyError, SshError};
use crate::ssh_client::SshClient;

/// ID exacto de Docker: 64 caracteres hexadecimales en minusculas (PR-008).
pub fn es_id_exacto(id: &str) -> bool {
    id.len() == 64 && id.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// El nombre del contenedor pertenece al stack por token exacto del uuid.
fn pertenece_al_stack(nombre: &str, stack_uuid: &str) -> bool {
    if stack_uuid.is_empty() {
        return false;
    }
    nombre == stack_uuid
        || nombre.starts_with(&format!("{stack_uuid}-"))
        || nombre.ends_with(&format!("-{stack_uuid}"))
        || nombre.contains(&format!("-{stack_uuid}-"))
}

/// El contenedor cumple el rol pedido por nombre o imagen (mismas claves que find_*).
fn coincide_rol(nombres: &str, imagen: &str, rol: &str) -> bool {
    let (claves_nombre, claves_imagen): (&[&str], &[&str]) = match rol {
        "wordpress" => (&["wordpress"], &["wordpress"]),
        "site" => (&["site"], &["nginx"]),
        "mariadb" => (&["mariadb", "mysql"], &["mariadb", "mysql"]),
        "postgres" => (&["postgres"], &["postgres"]),
        "app" => (&["app"], &["glory"]),
        "websocket" => (&["websocket"], &["bun"]),
        _ => return false,
    };
    let nombre_min = nombres.to_ascii_lowercase();
    let imagen_min = imagen.to_ascii_lowercase();
    claves_nombre.iter().any(|c| nombre_min.contains(c))
        || claves_imagen.iter().any(|c| imagen_min.contains(c))
}

/// Elige el contenedor del stack por ID exacto (64 hex) y rol, sin `head -1`.
///
/// `salida` es la salida de `docker ps --no-trunc --format '{{.ID}}|{{.Names}}|{{.Image}}'`.
/// Exige exactamente un candidato: cero es `ContainerNotFound` y varios es `Validation`.
pub fn seleccionar_contenedor_exacto(
    salida: &str,
    stack_uuid: &str,
    rol: &str,
) -> std::result::Result<String, CoolifyError> {
    let mut candidatos: Vec<String> = Vec::new();
    for linea in salida.lines() {
        let mut partes = linea.split('|');
        let id = partes.next().unwrap_or("").trim();
        let nombres = partes.next().unwrap_or("").trim();
        let imagen = partes.next().unwrap_or("").trim();
        if !es_id_exacto(id) {
            continue;
        }
        let del_stack = nombres
            .split(',')
            .any(|nombre| pertenece_al_stack(nombre.trim(), stack_uuid));
        if !del_stack || !coincide_rol(nombres, imagen, rol) {
            continue;
        }
        candidatos.push(id.to_string());
    }
    match candidatos.len() {
        1 => Ok(candidatos.remove(0)),
        0 => Err(SshError::ContainerNotFound {
            filter: format!("stack={stack_uuid} rol={rol}"),
        }
        .into()),
        _ => Err(CoolifyError::Validation(format!(
            "varios contenedores ({}) coinciden con stack {stack_uuid} y rol {rol}; exec exige coincidencia exacta por ID",
            candidatos.len()
        ))),
    }
}

/// Resuelve el contenedor del stack por ID exacto (64 hex) y rol (PR-008).
pub async fn find_container_exacto(
    ssh: &SshClient,
    stack_uuid: &str,
    rol: &str,
) -> std::result::Result<String, CoolifyError> {
    let cmd = "docker ps --no-trunc --format '{{.ID}}|{{.Names}}|{{.Image}}'";
    let result = ssh.execute(cmd).await?;
    seleccionar_contenedor_exacto(&result.stdout, stack_uuid, rol)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const ID_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const UUID: &str = "owck8sww4ogk8gskgwcsk4w0";

    #[test]
    fn id_exacto_solo_hex_minusculas_de_64() {
        assert!(es_id_exacto(ID_A));
        assert!(!es_id_exacto("aaaa"));
        assert!(!es_id_exacto(&ID_A.to_uppercase()));
        assert!(!es_id_exacto(&format!("{ID_A}0")));
    }

    #[test]
    fn contenedor_exacto_por_id_y_rol() {
        let salida = format!(
            "{ID_A}|wordpress-{UUID}|wordpress:6\n{ID_B}|mariadb-{UUID}|mariadb:10.11\n"
        );
        assert_eq!(
            seleccionar_contenedor_exacto(&salida, UUID, "wordpress").unwrap(),
            ID_A
        );
        assert_eq!(
            seleccionar_contenedor_exacto(&salida, UUID, "mariadb").unwrap(),
            ID_B
        );
    }

    #[test]
    fn contenedor_exacto_rechaza_id_corto_o_ajeno() {
        let corto = format!("aaaa|wordpress-{UUID}|wordpress:6\n");
        assert!(seleccionar_contenedor_exacto(&corto, UUID, "wordpress").is_err());
        let otro = format!("{ID_A}|wordpress-otrostack|wordpress:6\n");
        assert!(seleccionar_contenedor_exacto(&otro, UUID, "wordpress").is_err());
    }

    #[test]
    fn contenedor_exacto_rechaza_ambiguedad() {
        let salida = format!(
            "{ID_A}|wordpress-{UUID}|wordpress:6\n{ID_B}|wordpress-{UUID}-2|wordpress:6\n"
        );
        let error = seleccionar_contenedor_exacto(&salida, UUID, "wordpress").unwrap_err();
        assert!(matches!(error, CoolifyError::Validation(_)));
    }
}
