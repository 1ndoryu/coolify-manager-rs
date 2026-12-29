/* Motor pier-migrate (PR-012): validacion, manifiesto `pier.toml` y parseo.
 *
 * Reglas duras: referencia de contenedor con lista blanca, IP literal para el
 * corte DNS, destino obligatorio (`--image` para compose, `--artifact` para
 * nativo) y manifiesto generado con secretos solo por referencia (`env:VAR`).
 */

use super::tipos::{
    DestinoSpec, MigrateOutput, MigrateParams, MigrateSpec, RuntimeDestino, RuntimeOrigen,
};
use crate::services::pier_compose::validacion::validar_site;
use crate::services::pier_compose::ComposeDeploySpec;
use crate::services::pier_native::NativeDeploySpec;
use pier_core::error::CoolifyError;

/// Valida el nombre del contenedor origen (`[A-Za-z0-9][A-Za-z0-9._-]{0,63}` sin `..`).
pub fn validar_source_ref(valor: &str) -> Result<String, CoolifyError> {
    let valor = valor.trim();
    let bytes = valor.as_bytes();
    let primero_ok = bytes.first().map(u8::is_ascii_alphanumeric).unwrap_or(false);
    let valido = primero_ok
        && bytes.len() <= 64
        && !valor.contains("..")
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if !valido {
        return Err(CoolifyError::Validation(format!(
            "Referencia de origen invalida '{valor}': usa [A-Za-z0-9][A-Za-z0-9._-]{{0,63}} sin '..'"
        )));
    }
    Ok(valor.to_string())
}

/// Valida una IP literal (IPv4 o IPv6) para el corte DNS.
pub fn validar_ip(valor: &str) -> Result<String, CoolifyError> {
    let valor = valor.trim();
    valor
        .parse::<std::net::IpAddr>()
        .map(|ip| ip.to_string())
        .map_err(|_| {
            CoolifyError::Validation(format!(
                "IP invalida '{valor}': usa una direccion IPv4 o IPv6 literal"
            ))
        })
}

fn resolver_source(origen: RuntimeOrigen, p: &MigrateParams<'_>) -> Result<Option<String>, CoolifyError> {
    if origen == RuntimeOrigen::Nativo {
        if p.source.is_some() {
            return Err(CoolifyError::Validation(
                "El origen nativo lee el release activo del sitio; quita --source".to_string(),
            ));
        }
        return Ok(None);
    }
    let base = validar_site(p.site)?;
    let referencia = p.source.unwrap_or(&base);
    Ok(Some(validar_source_ref(referencia)?))
}

fn construir_destino(
    p: &MigrateParams<'_>,
    site: &str,
    destino: RuntimeDestino,
) -> Result<DestinoSpec, CoolifyError> {
    match destino {
        RuntimeDestino::Compose => {
            let Some(image) = p.image else {
                return Err(CoolifyError::Validation(
                    "El destino compose exige --image (referencia OCI fijada)".to_string(),
                ));
            };
            if p.artifact.is_some() || p.binary.is_some() {
                return Err(CoolifyError::Validation(
                    "--artifact/--binary solo aplican al destino nativo".to_string(),
                ));
            }
            let compose = ComposeDeploySpec::build(
                site,
                p.fqdn,
                image,
                p.container_port,
                p.health_path,
                p.env,
                p.env_file,
            )?
            .con_data_mount(Some("/data"))?;
            Ok(DestinoSpec::Compose(compose))
        }
        RuntimeDestino::Nativo => {
            if p.image.is_some() {
                return Err(CoolifyError::Validation(
                    "--image solo aplica al destino compose".to_string(),
                ));
            }
            let Some(artifact) = p.artifact else {
                return Err(CoolifyError::Validation(
                    "El destino nativo exige --artifact (binario a desplegar)".to_string(),
                ));
            };
            let native = NativeDeploySpec::build(
                site,
                p.fqdn,
                p.binary,
                artifact,
                p.health_path,
                p.env,
                p.env_file,
            )?;
            Ok(DestinoSpec::Nativo(native))
        }
    }
}

impl MigrateSpec {
    /// Construye y valida la especificacion desde los parametros del CLI.
    pub fn build(p: &MigrateParams<'_>) -> Result<Self, CoolifyError> {
        let origen = RuntimeOrigen::parse(p.origen)?;
        let destino = RuntimeDestino::parse(p.destino)?;
        let site = validar_site(p.site)?;
        let source = resolver_source(origen, p)?;
        let dns_ip = match p.dns_ip {
            Some(valor) => Some(validar_ip(valor)?),
            None => None,
        };
        let spec = construir_destino(p, &site, destino)?;
        Ok(Self {
            origen,
            destino,
            source,
            dns_ip,
            spec,
        })
    }
}

/// Escapa un valor para cadena basica TOML.
fn escapar_toml(valor: &str) -> String {
    valor.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Manifiesto `pier.toml` del sitio migrado (secretos solo por referencia `env:VAR`).
pub fn build_pier_toml(spec: &MigrateSpec, target_name: &str, host: &str, user: &str) -> String {
    let mut out = String::new();
    out.push_str("# pier.toml generado por pier-migrate (PR-012)\n");
    out.push_str(&format!(
        "# origen: {} -> destino: {} (release {})\n",
        spec.origen.as_str(),
        spec.destino.as_str(),
        spec.release_id()
    ));
    out.push_str("version = 1\n\n[[servers]]\n");
    out.push_str(&format!("name = \"{}\"\n", escapar_toml(target_name)));
    out.push_str(&format!("host = \"{}\"\n", escapar_toml(host)));
    out.push_str(&format!("user = \"{}\"\n", escapar_toml(user)));
    out.push_str("ssh_key = \"env:PIER_SSH_KEY\"\n\n[[sites]]\n");
    out.push_str(&format!("name = \"{}\"\n", escapar_toml(spec.site())));
    out.push_str(&format!("server = \"{}\"\n", escapar_toml(target_name)));
    let runtime = match spec.destino {
        RuntimeDestino::Compose => "compose",
        RuntimeDestino::Nativo => "native",
    };
    out.push_str(&format!("runtime = \"{runtime}\"\n"));
    out.push_str(&format!("domain = \"{}\"\n", escapar_toml(spec.fqdn())));
    out.push_str("\n[sites.healthcheck]\n");
    out.push_str(&format!("path = \"{}\"\n", escapar_toml(spec.health_path())));
    if !spec.env().is_empty() {
        out.push_str("\n[sites.secrets]\n");
        for (clave, _) in spec.env() {
            out.push_str(&format!("{clave} = \"env:{clave}\"\n"));
        }
    }
    out.push_str("\n[[sites.volumes]]\nsource = \"data\"\ntarget = \"/data\"\n");
    match &spec.spec {
        DestinoSpec::Compose(compose) => {
            out.push_str("\n[sites.compose]\n");
            out.push_str(&format!("image = \"{}\"\n", escapar_toml(&compose.image)));
        }
        DestinoSpec::Nativo(native) => {
            out.push_str("\n[sites.native]\n");
            out.push_str(&format!(
                "service_name = \"pier-{}@.service\"\n",
                native.site
            ));
            out.push_str(&format!(
                "release_dir = \"/srv/native/{}/releases\"\n",
                native.site
            ));
            out.push_str(&format!("binary = \"{}\"\n", escapar_toml(&native.binary)));
            out.push_str(&format!("user = \"pier-{}\"\n", native.site));
        }
    }
    out
}

/// Parsea las lineas `CLAVE=valor` que emite el script de migracion.
pub fn parse_migrate_output(raw: &str) -> MigrateOutput {
    let mut salida = MigrateOutput::default();
    for linea in raw.lines() {
        let Some((clave, valor)) = linea.trim().split_once('=') else {
            continue;
        };
        let valor = valor.trim();
        match clave {
            "MIGRATE_STATUS" => salida.status = valor.to_string(),
            "REASON" => salida.reason = (!valor.is_empty()).then(|| valor.to_string()),
            "FALTAN" => {
                salida.faltan = valor
                    .split_whitespace()
                    .map(str::to_string)
                    .collect::<Vec<_>>();
            }
            "RELEASE_ID" => salida.release_id = valor.to_string(),
            "PREVIOUS_RELEASE" => {
                salida.previous_release = (!valor.is_empty()).then(|| valor.to_string());
            }
            "PORT" => salida.port = valor.parse::<u16>().ok(),
            "HEALTH" => salida.health = valor.to_string(),
            "PARALLEL_OK" => salida.parallel_ok = valor == "1",
            "SOURCE_STOPPED" => salida.source_stopped = valor == "1",
            "DNS_CUT" => salida.dns_cut = valor == "1",
            "DATA_SHA256" => salida.data_sha256 = valor.to_string(),
            "DATA_DB" => salida.data_db = valor.to_string(),
            "SOURCE_REFERENCE" => salida.source_reference = valor.to_string(),
            "SOURCE_IMAGE" => {
                salida.source_image = (!valor.is_empty()).then(|| valor.to_string());
            }
            "SOURCE_ENV_KEYS" => {
                salida.source_env_keys = valor
                    .split_whitespace()
                    .map(str::to_string)
                    .collect::<Vec<_>>();
            }
            "ROLLED_BACK" => salida.rolled_back = valor == "1",
            _ => {}
        }
    }
    salida
}
