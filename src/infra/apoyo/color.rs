/*
 * color — estilos ANSI para salida de terminal sin dependencias externas.
 *
 * Respeta NO_COLOR y solo pinta cuando stdout es una terminal (mismo criterio
 * que la crate `colored`, retirada por licencia MPL-2.0).
 */

use std::io::IsTerminal;

fn activo() -> bool {
    std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal()
}

fn pintar(texto: &str, codigo: &str) -> String {
    if activo() {
        format!("\x1b[{codigo}m{texto}\x1b[0m")
    } else {
        texto.to_string()
    }
}

pub fn amarillo(texto: &str) -> String {
    pintar(texto, "33")
}

pub fn verde(texto: &str) -> String {
    pintar(texto, "32")
}

pub fn rojo(texto: &str) -> String {
    pintar(texto, "31")
}

pub fn cian(texto: &str) -> String {
    pintar(texto, "36")
}

pub fn negrita(texto: &str) -> String {
    pintar(texto, "1")
}
