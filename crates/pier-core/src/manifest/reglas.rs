/*
 * Reglas de formato del manifiesto `pier.toml` (PR-006).
 *
 * Funciones puras de validacion: slugs, hostnames, URLs, correos y rutas
 * portables (sin unidad Windows, sin `..`, sin `\`).
 */

/// `[a-z0-9][a-z0-9_-]*`, hasta 63 caracteres.
pub(super) fn es_slug(nombre: &str) -> bool {
    if nombre.is_empty() || nombre.len() > 63 {
        return false;
    }
    let mut chars = nombre.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Id de tenant: `[a-z0-9][a-z0-9-]{1,23}` sin guion final (sufijo de usuario y red).
pub fn es_id_tenant(id: &str) -> bool {
    let bytes = id.as_bytes();
    if !(2..=24).contains(&bytes.len()) {
        return false;
    }
    let (primero, ultimo) = (bytes[0], bytes[bytes.len() - 1]);
    let borde_ok = (primero.is_ascii_lowercase() || primero.is_ascii_digit()) && ultimo != b'-';
    borde_ok && bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// Hostname DNS en minusculas: etiquetas `[a-z0-9-]`, al menos un punto.
pub(super) fn es_hostname(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 || host.ends_with('.') {
        return false;
    }
    if host == "localhost" {
        return true;
    }
    let etiquetas: Vec<&str> = host.split('.').collect();
    if etiquetas.len() < 2 {
        return false;
    }
    etiquetas.iter().all(|etiqueta| es_etiqueta(etiqueta))
}

fn es_etiqueta(etiqueta: &str) -> bool {
    if etiqueta.is_empty() || etiqueta.len() > 63 {
        return false;
    }
    if etiqueta.starts_with('-') || etiqueta.ends_with('-') {
        return false;
    }
    etiqueta
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// IP o nombre de servidor: sin esquema, espacios, rutas ni credenciales.
pub(super) fn es_direccion_host(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 {
        return false;
    }
    host.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '[' | ']'))
}

/// URL HTTP(S) con host: `http://...` o `https://...`, sin espacios.
pub(super) fn es_url_http(url: &str) -> bool {
    if url.chars().any(char::is_whitespace) {
        return false;
    }
    let resto = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    match resto {
        Some(resto) => !resto.is_empty() && !resto.starts_with('/'),
        None => false,
    }
}

/// Correo ACME basico: `local@dominio.con.punto`, sin espacios.
pub(super) fn es_email(email: &str) -> bool {
    if email.is_empty() || email.chars().any(char::is_whitespace) {
        return false;
    }
    match email.split_once('@') {
        Some((local, dominio)) => {
            !local.is_empty()
                && dominio.contains('.')
                && !dominio.starts_with('.')
                && !dominio.ends_with('.')
        }
        None => false,
    }
}

/// Ruta relativa portable: sin `/` inicial, sin `\`, sin `..`, sin unidad Windows.
pub(super) fn es_ruta_relativa(ruta: &str) -> bool {
    if ruta.is_empty() || ruta.starts_with('/') || ruta.starts_with('\\') {
        return false;
    }
    if ruta.contains('\\') || ruta.chars().any(char::is_whitespace) {
        return false;
    }
    if tiene_prefijo_unidad(ruta) {
        return false;
    }
    !ruta.split('/').any(|segmento| segmento == "..")
}

/// Ruta absoluta POSIX (servidor o contenedor): empieza con `/`, sin `..`.
pub(super) fn es_ruta_absoluta(ruta: &str) -> bool {
    if !ruta.starts_with('/') || ruta.starts_with("//") {
        return false;
    }
    if ruta.contains('\\') || ruta.chars().any(char::is_whitespace) {
        return false;
    }
    if tiene_prefijo_unidad(ruta) {
        return false;
    }
    !ruta.split('/').any(|segmento| segmento == "..")
}

fn tiene_prefijo_unidad(ruta: &str) -> bool {
    let bytes = ruta.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}
