/* Bloque extraido a modulo propio. */
use super::*;

/* Defaults para serde */
pub fn default_branch() -> String {
    "main".to_string()
}

pub fn default_theme_name() -> String {
    "glory".to_string()
}

pub fn default_app_bin() -> String {
    "glory-backend".to_string()
}

pub fn default_frontend_dir() -> String {
    "frontend".to_string()
}

pub fn default_template() -> StackTemplate {
    StackTemplate::Wordpress
}

