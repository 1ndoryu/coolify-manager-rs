/*
 * Services — capa de logica de negocio (pier-legacy).
 */

pub mod cache_manager;
pub mod compare;
pub mod compare_manager;
pub mod db_tmp;
pub mod site_manager;
pub mod theme_manager;
#[path = "gestores/theme_migrations.rs"]
mod theme_migrations;
#[path = "gestores/wordpress_security_manager.rs"]
pub mod wordpress_security_manager;
