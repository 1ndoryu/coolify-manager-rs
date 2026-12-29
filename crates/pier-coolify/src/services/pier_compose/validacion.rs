/* Motor pier-compose (PR-010): validacion de entradas y release id determinista.
 *
 * Reglas duras: imagen OCI fijada (nunca `:latest` ni sin tag), dominio y sitio
 * con lista blanca estricta, entorno sin saltos de linea y release id derivado
 * de imagen + dominio + puerto + health path + entorno (hash, sin secretos).
 */

use super::tipos::ComposeDeploySpec;
use pier_core::contract::hash_plan;
use pier_core::error::CoolifyError;

use std::collections::BTreeMap;
use std::path::Path;

/// Version del contrato de release (entra en el hash del release id).
pub const RELEASE_VERSION: &str = "pier-compose-v1";

/// Valida el nombre del sitio y lo devuelve normalizado.
pub fn validar_site(site: &str) -> Result<String, CoolifyError> {
    let site = site.trim();
    let bytes = site.as_bytes();
    let primero_ok = bytes.first().map(u8::is_ascii_lowercase).unwrap_or(false);
    let valido = primero_ok
        && bytes.len() <= 32
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-');
    if !valido {
        return Err(CoolifyError::Validation(format!(
            "Nombre de sitio invalido '{site}': usa [a-z0-9][a-z0-9-]{{0,31}}"
        )));
    }
    Ok(site.to_string())
}

/// Valida un FQDN (al menos dos etiquetas, minusculas, sin guiones en extremos).
pub fn validar_fqdn(fqdn: &str) -> Result<String, CoolifyError> {
    let fqdn = fqdn.trim();
    if fqdn.is_empty() || fqdn.len() > 253 {
        return Err(CoolifyError::Validation(format!(
            "Dominio invalido '{fqdn}': longitud fuera de rango"
        )));
    }
    let etiquetas: Vec<&str> = fqdn.split('.').collect();
    if etiquetas.len() < 2 {
        return Err(CoolifyError::Validation(format!(
            "Dominio invalido '{fqdn}': debe tener al menos dos etiquetas"
        )));
    }
    for etiqueta in &etiquetas {
        let valida = !etiqueta.is_empty()
            && etiqueta.len() <= 63
            && !etiqueta.starts_with('-')
            && !etiqueta.ends_with('-')
            && etiqueta
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !valida {
            return Err(CoolifyError::Validation(format!(
                "Dominio invalido '{fqdn}': etiqueta '{etiqueta}' fuera de la lista blanca"
            )));
        }
    }
    Ok(fqdn.to_string())
}

/// Valida una referencia OCI reproducible: tag fijo distinto de `latest` o digest.
pub fn validar_imagen(image: &str) -> Result<String, CoolifyError> {
    let image = image.trim();
    if image.is_empty() {
        return Err(CoolifyError::Validation(
            "La imagen OCI no puede estar vacia".to_string(),
        ));
    }
    if image.len() > 255 || image.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(CoolifyError::Validation(format!(
            "Imagen OCI invalida '{image}': sin espacios ni caracteres de control"
        )));
    }
    if let Some((repo, digest)) = image.split_once('@') {
        validar_repo_imagen(repo)?;
        validar_digest(digest)?;
        return Ok(image.to_string());
    }
    let (repo, tag) = separar_tag(image)?;
    validar_repo_imagen(repo)?;
    if tag.eq_ignore_ascii_case("latest") {
        return Err(CoolifyError::Validation(format!(
            "Imagen OCI '{image}' usa :latest; fija una etiqueta o un digest @sha256:<64 hex> para un deploy reproducible"
        )));
    }
    if !tag_valido(tag) {
        return Err(CoolifyError::Validation(format!(
            "Tag OCI invalido '{tag}' en '{image}'"
        )));
    }
    Ok(image.to_string())
}

fn separar_tag(image: &str) -> Result<(&str, &str), CoolifyError> {
    let tras_barra = image.rfind('/').map(|pos| pos + 1).unwrap_or(0);
    let Some(colon) = image[tras_barra..].find(':').map(|pos| pos + tras_barra) else {
        return Err(CoolifyError::Validation(format!(
            "Imagen OCI '{image}' sin tag ni digest; usa una etiqueta fija o @sha256:<64 hex>"
        )));
    };
    let repo = &image[..colon];
    let tag = &image[colon + 1..];
    if tag.is_empty() {
        return Err(CoolifyError::Validation(format!(
            "Imagen OCI '{image}' con tag vacio"
        )));
    }
    Ok((repo, tag))
}

fn validar_repo_imagen(repo: &str) -> Result<(), CoolifyError> {
    let valido = !repo.is_empty()
        && !repo.starts_with('/')
        && !repo.ends_with('/')
        && !repo.contains("//")
        && repo.bytes().all(|b| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || matches!(b, b'.' | b'_' | b'-' | b'/' | b':')
        });
    if !valido {
        return Err(CoolifyError::Validation(format!(
            "Repositorio OCI invalido '{repo}': usa minusculas, digitos y . _ - / :"
        )));
    }
    Ok(())
}

fn validar_digest(digest: &str) -> Result<(), CoolifyError> {
    let Some(hex) = digest.strip_prefix("sha256:") else {
        return Err(CoolifyError::Validation(format!(
            "Digest OCI invalido '{digest}': solo se admite sha256:<64 hex>"
        )));
    };
    let valido = hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
    if !valido {
        return Err(CoolifyError::Validation(format!(
            "Digest OCI invalido '{digest}': se esperaban 64 hex minusculas"
        )));
    }
    Ok(())
}

fn tag_valido(tag: &str) -> bool {
    let bytes = tag.as_bytes();
    let primero = bytes
        .first()
        .map(|b| b.is_ascii_alphanumeric() || *b == b'_')
        .unwrap_or(false);
    primero
        && bytes.len() <= 128
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

/// Valida la ruta del healthcheck (lista blanca de URL path).
pub fn validar_health_path(path: &str) -> Result<String, CoolifyError> {
    let path = path.trim();
    let valido = path.starts_with('/')
        && path.len() <= 128
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'.' | b'~' | b'-'));
    if !valido {
        return Err(CoolifyError::Validation(format!(
            "health_path invalido '{path}': debe empezar por / y usar [A-Za-z0-9/_.~-]"
        )));
    }
    Ok(path.to_string())
}

/// Valida el destino del volumen `data/` dentro del contenedor (ruta absoluta simple).
pub fn validar_data_mount(mount: &str) -> Result<String, CoolifyError> {
    let mount = mount.trim();
    let valido = mount.starts_with('/')
        && mount.len() > 1
        && mount.len() <= 128
        && !mount.contains("..")
        && mount
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'.' | b'~' | b'-'));
    if !valido {
        return Err(CoolifyError::Validation(format!(
            "data_mount invalido '{mount}': ruta absoluta dentro del contenedor sin '..' ([A-Za-z0-9/_.~-])"
        )));
    }
    Ok(mount.to_string())
}

/// Valida el puerto interno del contenedor.
pub fn validar_container_port(port: u16) -> Result<u16, CoolifyError> {
    if port == 0 {
        return Err(CoolifyError::Validation(
            "El puerto del contenedor debe ser 1..65535".to_string(),
        ));
    }
    Ok(port)
}

/// Valida una clave de variable de entorno.
pub fn validar_env_key(key: &str) -> Result<(), CoolifyError> {
    let bytes = key.as_bytes();
    let primero = bytes
        .first()
        .map(|b| b.is_ascii_alphabetic() || *b == b'_')
        .unwrap_or(false);
    let valida = primero
        && bytes.len() <= 128
        && bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    if !valida {
        return Err(CoolifyError::Validation(format!(
            "Clave de entorno invalida '{key}': usa [A-Za-z_][A-Za-z0-9_]*"
        )));
    }
    Ok(())
}

/// Valida un valor de variable de entorno (sin controles ni saltos de linea).
pub fn validar_env_valor(key: &str, value: &str) -> Result<(), CoolifyError> {
    let valido = value.len() <= 2048
        && !value
            .chars()
            .any(|c| c == '\n' || c == '\r' || c == '\0' || c.is_control());
    if !valido {
        return Err(CoolifyError::Validation(format!(
            "Valor de entorno invalido para '{key}': sin saltos de linea ni caracteres de control"
        )));
    }
    Ok(())
}

/// Formatea un valor para `.env` de Docker Compose (comillas si hace falta).
pub fn formatear_env_valor(value: &str) -> String {
    let necesita_comillas = value.is_empty()
        || value
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '#' | '$' | '"' | '\'' | '\\'));
    if !necesita_comillas {
        return value.to_string();
    }
    if value.contains('\'') {
        let escapado = value.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escapado}\"")
    } else {
        format!("'{value}'")
    }
}

/// Combina `--env-file` (si existe) con `--env` repetibles; `--env` gana.
pub fn parsear_env(
    items: &[String],
    archivo: Option<&Path>,
) -> Result<Vec<(String, String)>, CoolifyError> {
    let mut mapa: BTreeMap<String, String> = BTreeMap::new();
    if let Some(ruta) = archivo {
        let texto = std::fs::read_to_string(ruta).map_err(|error| {
            CoolifyError::Validation(format!(
                "No se pudo leer env-file '{}': {error}",
                ruta.display()
            ))
        })?;
        for (numero, linea) in texto.lines().enumerate() {
            let linea = linea.trim();
            if linea.is_empty() || linea.starts_with('#') {
                continue;
            }
            let (clave, valor) = parsear_par_env(linea, numero + 1)?;
            mapa.insert(clave, valor);
        }
    }
    for item in items {
        let (clave, valor) = parsear_par_env(item.trim(), 0)?;
        mapa.insert(clave, valor);
    }
    Ok(mapa.into_iter().collect())
}

fn parsear_par_env(linea: &str, numero: usize) -> Result<(String, String), CoolifyError> {
    let Some((clave, valor)) = linea.split_once('=') else {
        let origen = if numero > 0 {
            format!("linea {numero} del env-file")
        } else {
            "argumento --env".to_string()
        };
        return Err(CoolifyError::Validation(format!(
            "Entrada de entorno invalida en {origen}: usa CLAVE=VALOR"
        )));
    };
    let clave = clave.trim();
    validar_env_key(clave)?;
    validar_env_valor(clave, valor)?;
    Ok((clave.to_string(), valor.to_string()))
}

/// Directorio base del sitio en el host (`/srv/tenants/<id>/sites/<site>` si hay tenant).
pub fn site_root_dir(spec: &ComposeDeploySpec) -> String {
    match &spec.tenant {
        Some(tenant) => format!("/srv/tenants/{tenant}/sites/{}", spec.site),
        None => format!("/srv/hosting/{}", spec.site),
    }
}

/// Directorio de datos del sitio (`/srv/tenants/<id>/data/<site>` si hay tenant).
pub fn data_dir(spec: &ComposeDeploySpec) -> String {
    match &spec.tenant {
        Some(tenant) => format!("/srv/tenants/{tenant}/data/{}", spec.site),
        None => format!("/srv/hosting/{}/data", spec.site),
    }
}

/// Release id determinista (12 hex) de la especificacion completa.
pub fn release_id(spec: &ComposeDeploySpec) -> String {
    let mut entorno: Vec<String> = spec
        .env
        .iter()
        .map(|(clave, valor)| format!("{clave}={valor}"))
        .collect();
    entorno.sort();
    let mut partes = vec![
        RELEASE_VERSION.to_string(),
        spec.image.clone(),
        spec.fqdn.clone(),
        spec.container_port.to_string(),
        spec.health_path.clone(),
        entorno.join("\n"),
    ];
    if let Some(mount) = &spec.data_mount {
        partes.push(mount.clone());
    }
    if let Some(tenant) = &spec.tenant {
        partes.push(format!("tenant:{tenant}"));
    }
    let completo = hash_plan(&partes);
    completo[..12].to_string()
}

impl ComposeDeploySpec {
    /// Construye y valida la especificacion desde los argumentos del CLI.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        site: &str,
        fqdn: &str,
        image: &str,
        container_port: u16,
        health_path: &str,
        env_items: &[String],
        env_file: Option<&Path>,
    ) -> Result<Self, CoolifyError> {
        Ok(Self {
            site: validar_site(site)?,
            fqdn: validar_fqdn(fqdn)?,
            image: validar_imagen(image)?,
            container_port: validar_container_port(container_port)?,
            health_path: validar_health_path(health_path)?,
            env: parsear_env(env_items, env_file)?,
            data_mount: None,
            tenant: None,
        })
    }

    /// Monta el directorio `data/` del sitio en `mount` dentro del contenedor.
    pub fn con_data_mount(mut self, mount: Option<&str>) -> Result<Self, CoolifyError> {
        self.data_mount = match mount {
            Some(ruta) => Some(validar_data_mount(ruta)?),
            None => None,
        };
        Ok(self)
    }

    /// Vincula el sitio a un tenant (PR-013): arbol propio, red aislada y cuotas.
    pub fn con_tenant(mut self, tenant: Option<&str>) -> Result<Self, CoolifyError> {
        self.tenant = match tenant {
            Some(id) => Some(crate::services::pier_tenant::validar_tenant_id(id)?),
            None => None,
        };
        Ok(self)
    }
}
