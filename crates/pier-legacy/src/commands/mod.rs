/*
 * Commands — handlers de comandos (pier-legacy).
 */

#[path = "sitios/cache_site.rs"]
pub mod cache_site;
#[path = "sitios/db_compare.rs"]
pub mod db_compare;
#[path = "sitios/debug_site.rs"]
pub mod debug_site;
pub mod deploy_theme;
#[path = "red/git_status.rs"]
pub mod git_status;
#[path = "respaldos/import_database.rs"]
pub mod import_database;
pub mod new_site;
#[path = "red/set_domain.rs"]
pub mod set_domain;
pub mod wordpress_security;
