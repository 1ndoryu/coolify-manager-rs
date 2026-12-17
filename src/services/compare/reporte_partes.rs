/* Bloque extraido a modulo propio para mantener el archivo bajo el tope de lineas. */
use super::*;

/// Clasifica una tabla según su diff.
/// `rows_otro == -1` significa "sin referencia" (modo ligero sin baseline):
/// se clasifica SinReferencia y nunca Identica.
pub fn classify(diff: &TableDiff) -> TableState {
    if diff.rows_otro == -1 {
        return TableState::SinReferencia;
    }
    if diff.not_comparable {
        return TableState::NoComparable;
    }
    if diff.rows_vivo > 0 && diff.rows_otro == 0 {
        return TableState::SoloEnVivo;
    }
    if diff.rows_otro > 0 && diff.rows_vivo == 0 {
        return TableState::SoloEnOtro;
    }
    if diff.diffs == 0 {
        TableState::Identica
    } else {
        TableState::ConDiferencia
    }
}

/// Tabla crítica de negocio por motor: si existe en vivo con 0 filas,
/// el sitio está roto aunque el resto coincida (detector negocio-en-cero).
pub fn es_tabla_critica(motor: &str, tabla: &str) -> bool {
    let t = tabla.to_lowercase();
    if motor == "mariadb" {
        /* WordPress: cualquier prefijo (wp_users, xyz_posts, ...) */
        t.ends_with("_users") || t.ends_with("_posts") || t == "users" || t == "posts"
    } else {
        /* Stacks Rust/Postgres: nombres exactos */
        t == "users" || t == "projects" || t == "orders"
    }
}

/// Extrae fecha YYYY-MM-DD del nombre de un dump.
/// Soporta `20260813_030007` (legacy) y `2026-09-09_0100` (rotativo VPS).
/// Devuelve None si el nombre no contiene fecha reconocible.
pub fn fecha_desde_nombre_dump(ruta: &str) -> Option<String> {
    let nombre = ruta.rsplit('/').next().unwrap_or(ruta);
    let pos = nombre.find(|c: char| c.is_ascii_digit())?;
    let resto = &nombre[pos..];
    if let Some(fecha) = fecha_con_guiones(resto) {
        return Some(fecha);
    }
    fecha_compacta(resto)
}

fn fecha_con_guiones(resto: &str) -> Option<String> {
    if resto.len() < 10 { return None; }
    let c: Vec<char> = resto.chars().collect();
    let valido = c[4] == '-' && c[7] == '-'
        && c[0..4].iter().all(|x| x.is_ascii_digit())
        && c[5..7].iter().all(|x| x.is_ascii_digit())
        && c[8..10].iter().all(|x| x.is_ascii_digit());
    if !valido { return None; }
    let (y, m, d) = (
        resto[0..4].parse::<u32>().unwrap_or(0),
        resto[5..7].parse::<u32>().unwrap_or(0),
        resto[8..10].parse::<u32>().unwrap_or(0),
    );
    if (1990..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
        return Some(resto[0..10].to_string());
    }
    None
}

fn fecha_compacta(resto: &str) -> Option<String> {
    let digitos: String = resto.chars().take(8).collect();
    if digitos.len() != 8 || !digitos.chars().all(|x| x.is_ascii_digit()) {
        return None;
    }
    let (y, m, d) = (
        digitos[0..4].parse::<u32>().unwrap_or(0),
        digitos[4..6].parse::<u32>().unwrap_or(0),
        digitos[6..8].parse::<u32>().unwrap_or(0),
    );
    if (1990..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d) {
        return Some(format!("{}-{}-{}", &digitos[0..4], &digitos[4..6], &digitos[6..8]));
    }
    None
}
/// Calcula el veredicto global v2 (función pura, testeable).
/// Orden: ambos-vacíos → negocio-en-cero → sin-baseline → diferencias → verde.
pub fn veredicto(
    motor: &str,
    baseline_fijada: bool,
    diffs: &[TableDiff],
    solo_vivo: usize,
    solo_otro: usize,
    con_diferencia: usize,
    no_comparables: usize,
) -> (Veredicto, String) {
    let total_vivo = diffs.len() + solo_vivo;
    let total_otro = diffs.len() + solo_otro;
    /* 1. Ambos lados sin tablas: posible vaciado doble, nunca "idénticas" */
    if total_vivo == 0 && total_otro == 0 {
        return (
            Veredicto::Rojo,
            "ambos-vacíos: viva y referencia sin tablas; posible vaciado".into(),
        );
    }
    /* 2. Negocio en cero: tabla crítica viva con 0 filas (define roto siempre) */
    for d in diffs {
        if d.rows_vivo == 0 && es_tabla_critica(motor, &d.table) {
            return (
                Veredicto::Rojo,
                format!(
                    "negocio-en-cero: tabla crítica '{}' vacía en vivo (otro={})",
                    d.table, d.rows_otro
                ),
            );
        }
    }
    /* 3. Sin baseline fijada: el reporte informa, no certifica */
    if !baseline_fijada {
        return (
            Veredicto::Gris,
            "sin-baseline fijada: conteos solo-viva; fija --dump o --against para certificar"
                .into(),
        );
    }
    /* 4. Diferencias reales */
    if con_diferencia > 0 || solo_vivo > 0 || solo_otro > 0 {
        return (
            Veredicto::Amarillo,
            format!(
                "diverge: {con_diferencia} con-diferencia, {solo_vivo} solo-vivo, {solo_otro} solo-otro"
            ),
        );
    }
    if no_comparables > 0 {
        return (
            Veredicto::Amarillo,
            format!("sin diferencias comparables pero {no_comparables} tablas no comparables"),
        );
    }
    (Veredicto::Verde, "idéntica contra baseline fijada".into())
}

