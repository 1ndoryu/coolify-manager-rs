/*
 * home — carpeta home del usuario actual sin dependencias externas.
 *
 * Sustituye a `dirs::home_dir()` (la crate `dirs` arrastra `option-ext`, MPL-2.0).
 */

use std::path::PathBuf;

/// Carpeta home del usuario: `USERPROFILE` en Windows, `HOME` en Unix.
pub fn home_dir() -> Option<PathBuf> {
    let candidatos: [&str; 2] = if cfg!(windows) {
        ["USERPROFILE", "HOME"]
    } else {
        ["HOME", "USERPROFILE"]
    };
    candidatos
        .iter()
        .filter_map(|clave| std::env::var_os(clave))
        .find(|valor| !valor.is_empty())
        .map(PathBuf::from)
}
