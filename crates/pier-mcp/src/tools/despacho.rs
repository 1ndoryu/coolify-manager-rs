/*
 * MCP Tools — despacho: routers call_tool/despachar_* por dominio.
 * (split 119A-3 de tools.rs; definiciones de wire en definiciones.rs.)
 * (split 119A-5: routers por dominio en despacho/{infra,diagnostico,bd,sitios};
 * helpers de args en despacho/comun. `call_tool` queda como dispatcher fino.)
 * [PR-009] Catalogo pier_*: esquema estricto + guardrail lectura/mutacion
 * planificada antes de despachar; respuestas JSON compactas.
 */

mod bd;
mod comun;
mod diagnostico;
mod infra;
mod sitios;

use bd::despachar_bd;
use diagnostico::despachar_diagnostico;
use infra::despachar_infra;
use sitios::despachar_sitios;

use super::catalogo::{self, Decision};
use super::definiciones;

use pier_core::error::CoolifyError;

use serde_json::Value;
use std::path::Path;

/// Ejecuta una tool por nombre y retorna el resultado como texto JSON compacto.
pub async fn call_tool(
    config_path: &Path,
    name: &str,
    args: Value,
) -> std::result::Result<String, CoolifyError> {
    let schema = definiciones::schema_de(name)
        .ok_or_else(|| CoolifyError::Validation(format!("Tool '{name}' no existe")))?;
    let args = if args.is_null() { serde_json::json!({}) } else { args };
    catalogo::validar_args(name, &args, &schema)?;
    if let Decision::Plan { plan_hash } = catalogo::verificar(name, &args)? {
        return Ok(catalogo::plan_json(name, &args, &plan_hash));
    }
    let config_path = config_path.to_path_buf();

    match name {
        "pier_new_site"
        | "pier_deploy_theme"
        | "pier_list_sites"
        | "pier_restart"
        | "pier_set_domain"
        | "pier_redeploy"
        | "pier_deploy_websocket" => despachar_sitios(&config_path, name, &args).await,

        "pier_import_db"
        | "pier_export_db"
        | "pier_backup"
        | "pier_restore_backup"
        | "pier_migrate"
        | "pier_db_compare" => despachar_bd(&config_path, name, &args).await,

        "pier_audit_vps"
        | "pier_wp_security"
        | "pier_health"
        | "pier_exec"
        | "pier_view_logs"
        | "pier_debug"
        | "pier_cache"
        | "pier_git_status" => despachar_diagnostico(&config_path, name, &args).await,

        "pier_switch_dns"
        | "pier_setup_smtp"
        | "pier_failover"
        | "pier_install_coolify"
        | "pier_run_script" => despachar_infra(&config_path, name, &args).await,

        _ => Err(CoolifyError::Validation(format!("Tool '{name}' no existe"))),
    }
}

#[cfg(test)]
mod tests {
    use super::call_tool;
    use pier_core::error::CoolifyError;
    use serde_json::{json, Value};
    use std::path::PathBuf;

    const SETTINGS: &str = r#"{
  "vps": {"ip": "203.0.113.10", "user": "root", "sshKey": "/home/usuario/.ssh/id_ed25519"},
  "coolify": {"baseUrl": "http://203.0.113.10:8000", "apiToken": "tok-prueba-1", "serverUuid": "srv-1", "projectUuid": "proj-1"},
  "wordpress": {"dbUser": "manager", "dbPassword": "clave-db-1", "defaultAdminEmail": "ops@ejemplo.test"},
  "glory": {"templateRepo": "https://github.com/ejemplo/plantilla.git", "libraryRepo": "https://github.com/ejemplo/libreria.git"},
  "sitios": [{"nombre": "blog", "dominio": "https://blog.ejemplo.test/", "stackUuid": "owck8sww4ogk8gskgwcsk4w0"}]
}"#;

    fn config() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, SETTINGS).unwrap();
        (dir, path)
    }

    #[tokio::test]
    async fn list_sites_devuelve_json_compacto() {
        let (_dir, path) = config();
        let texto = call_tool(&path, "pier_list_sites", json!({})).await.unwrap();
        assert!(!texto.contains('\n'));
        let v: Value = serde_json::from_str(&texto).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["tool"], "pier_list_sites");
        assert_eq!(v["data"]["total"], 1);
        assert_eq!(v["data"]["sites"][0]["name"], "blog");
    }

    #[tokio::test]
    async fn mutacion_sin_aprobacion_es_bloqueada() {
        let (_dir, path) = config();
        let error = call_tool(&path, "pier_restart", json!({"site_name": "blog"}))
            .await
            .unwrap_err();
        assert!(matches!(error, CoolifyError::Blocked(_)));
    }

    #[tokio::test]
    async fn dry_run_devuelve_plan_hash_sin_ejecutar() {
        let (_dir, path) = config();
        let texto = call_tool(&path, "pier_restart", json!({"site_name": "blog", "dry_run": true}))
            .await
            .unwrap();
        let v: Value = serde_json::from_str(&texto).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["dry_run"], true);
        let hash = v["plan_hash"].as_str().unwrap();
        assert_eq!(hash.len(), 64);
        assert_eq!(v["args"], json!({"site_name": "blog"}));
        /* Un hash que no es el del plan se rechaza antes de tocar nada. */
        let malo = call_tool(
            &path,
            "pier_restart",
            json!({"site_name": "blog", "plan_hash": "0".repeat(64)}),
        )
        .await;
        assert!(matches!(malo.unwrap_err(), CoolifyError::Blocked(_)));
        let otro = call_tool(&path, "pier_restart", json!({"site_name": "otro", "dry_run": true}))
            .await
            .unwrap();
        let v2: Value = serde_json::from_str(&otro).unwrap();
        assert_ne!(v2["plan_hash"].as_str().unwrap(), hash);
    }

    #[tokio::test]
    async fn destructiva_exige_confirm_tipado() {
        let (_dir, path) = config();
        let base = json!({"site_name": "blog", "backup_id": "b1", "yes": true});
        let error = call_tool(&path, "pier_restore_backup", base).await.unwrap_err();
        assert!(matches!(error, CoolifyError::Blocked(_)));
        let malo = json!({"site_name": "blog", "backup_id": "b1", "yes": true, "confirm": "otro"});
        let error = call_tool(&path, "pier_restore_backup", malo).await.unwrap_err();
        assert!(matches!(error, CoolifyError::Blocked(_)));
    }

    #[tokio::test]
    async fn esquema_estricto_y_catalogo_pier() {
        let (_dir, path) = config();
        let viejo = call_tool(&path, "coolify_list_sites", json!({})).await.unwrap_err();
        assert!(matches!(viejo, CoolifyError::Validation(_)));
        let desconocido = call_tool(&path, "pier_list_sites", json!({"otro": 1})).await.unwrap_err();
        assert!(matches!(desconocido, CoolifyError::Validation(_)));
        let tipo = call_tool(&path, "pier_list_sites", json!({"detailed": "si"})).await.unwrap_err();
        assert!(matches!(tipo, CoolifyError::Validation(_)));
        let requerido = call_tool(&path, "pier_set_domain", json!({"yes": true})).await.unwrap_err();
        assert!(matches!(requerido, CoolifyError::Validation(_)));
    }
}
