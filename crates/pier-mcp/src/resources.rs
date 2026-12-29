/*
 * MCP Resources — recursos expuestos via MCP (PR-009: esquema pier://).
 * Provee acceso de lectura a configuracion, sitios, templates, estado y
 * auditoria del catalogo, siempre en JSON compacto y sin secretos.
 */

use pier_core::config::Settings;
use pier_core::error::CoolifyError;

use serde_json::Value;
use std::path::Path;

use crate::tools::catalogo;

/// Retorna la lista de recursos disponibles.
pub fn list_resources() -> Vec<Value> {
    vec![
        serde_json::json!({
            "uri": "pier://config",
            "name": "Configuracion",
            "description": "Configuracion actual de Pier (sin secretos)",
            "mimeType": "application/json"
        }),
        serde_json::json!({
            "uri": "pier://sites",
            "name": "Sitios",
            "description": "Lista de todos los sitios configurados",
            "mimeType": "application/json"
        }),
        serde_json::json!({
            "uri": "pier://templates",
            "name": "Templates",
            "description": "Templates de Docker Compose disponibles",
            "mimeType": "application/json"
        }),
        serde_json::json!({
            "uri": "pier://status",
            "name": "Estado",
            "description": "Estado del servidor MCP y de la configuracion",
            "mimeType": "application/json"
        }),
        serde_json::json!({
            "uri": "pier://audit",
            "name": "Auditoria",
            "description": "Catalogo de tools con su clase read/mutate/destructive",
            "mimeType": "application/json"
        }),
    ]
}

/// Lee el contenido de un recurso por URI (JSON compacto).
pub async fn read_resource(uri: &str, config_path: &Path) -> std::result::Result<String, CoolifyError> {
    match uri {
        "pier://config" => recurso_config(config_path),
        "pier://sites" => recurso_sites(config_path),
        "pier://templates" => recurso_templates(config_path),
        "pier://status" => recurso_status(config_path),
        "pier://audit" => Ok(catalogo::resumen_catalogo().to_string()),
        _ => Err(CoolifyError::Validation(format!(
            "Recurso desconocido: {uri}"
        ))),
    }
}

fn recurso_sites(config_path: &Path) -> std::result::Result<String, CoolifyError> {
    let settings = Settings::load(config_path)?;
    let sites: Vec<Value> = settings
        .sitios
        .iter()
        .map(|s| {
            serde_json::json!({
                "name": s.nombre,
                "domain": s.dominio,
                "target": s.target.as_deref().unwrap_or("default"),
                "stackUuid": s.stack_uuid,
                "gloryBranch": s.glory_branch,
                "libraryBranch": s.library_branch,
                "themeName": s.theme_name,
                "skipReact": s.skip_react,
                "template": s.template.to_string()
            })
        })
        .collect();
    Ok(Value::Array(sites).to_string())
}

fn recurso_templates(config_path: &Path) -> std::result::Result<String, CoolifyError> {
    let templates_dir = config_path
        .parent()
        .unwrap_or(Path::new("."))
        .join("templates");
    let templates: Vec<String> = if templates_dir.exists() {
        std::fs::read_dir(&templates_dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .filter(|e| matches!(e.path().extension().and_then(|ext| ext.to_str()), Some("yaml" | "yml")))
            .filter_map(|e| e.file_name().into_string().ok())
            .collect()
    } else {
        vec![]
    };
    Ok(Value::Array(templates.into_iter().map(Value::String).collect()).to_string())
}

fn recurso_status(config_path: &Path) -> std::result::Result<String, CoolifyError> {
    let tools = crate::tools::list_tools().len();
    let resources = list_resources().len();
    let version = env!("CARGO_PKG_VERSION");
    let ruta = config_path.display().to_string();
    let estado = match Settings::load(config_path) {
        Ok(settings) => serde_json::json!({
            "version": version,
            "configPath": ruta,
            "configLoaded": true,
            "sites": settings.sitios.len(),
            "targets": settings.targets.iter().map(|t| t.name.clone()).collect::<Vec<_>>(),
            "tools": tools,
            "resources": resources,
        }),
        Err(_) => serde_json::json!({
            "version": version,
            "configPath": ruta,
            "configLoaded": false,
            "tools": tools,
            "resources": resources,
        }),
    };
    Ok(estado.to_string())
}

fn recurso_config(config_path: &Path) -> std::result::Result<String, CoolifyError> {
    let settings = Settings::load(config_path)?;
    /* Sanitizar: no exponer tokens ni passwords */
    let safe = serde_json::json!({
        "vps": {
            "ip": settings.vps.ip,
            "user": settings.vps.user
        },
        "coolify": {
            "baseUrl": settings.coolify.base_url,
            "serverUuid": settings.coolify.server_uuid,
            "projectUuid": settings.coolify.project_uuid,
            "environmentName": settings.coolify.environment_name,
            "apiToken": "***"
        },
        "wordpress": {
            "dbUser": settings.wordpress.db_user,
            "dbPassword": "***",
            "defaultAdminEmail": settings.wordpress.default_admin_email
        },
        "glory": settings.glory,
        "totalSitios": settings.sitios.len()
    });
    Ok(safe.to_string())
}

#[cfg(test)]
mod tests {
    use super::{list_resources, read_resource};
    use serde_json::Value;
    use std::path::Path;

    #[test]
    fn recursos_pier_con_estado_y_auditoria() {
        let recursos = list_resources();
        assert_eq!(recursos.len(), 5);
        let uris: Vec<&str> = recursos
            .iter()
            .filter_map(|r| r.get("uri").and_then(Value::as_str))
            .collect();
        assert!(uris.iter().all(|u| u.starts_with("pier://")));
        assert!(uris.contains(&"pier://status"));
        assert!(uris.contains(&"pier://audit"));
    }

    #[tokio::test]
    async fn auditoria_lista_tools_y_clases() {
        let texto = read_resource("pier://audit", Path::new("inexistente.json"))
            .await
            .unwrap();
        assert!(!texto.contains('\n'));
        let v: Value = serde_json::from_str(&texto).unwrap();
        assert_eq!(v["counts"]["destructive"], 4);
        let tools = v["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 26);
        assert!(tools.iter().all(|t| t["name"].as_str().unwrap().starts_with("pier_")));
    }

    #[tokio::test]
    async fn estado_sin_config_no_falla() {
        let texto = read_resource("pier://status", Path::new("no-existe-settings.json"))
            .await
            .unwrap();
        let v: Value = serde_json::from_str(&texto).unwrap();
        assert_eq!(v["configLoaded"], false);
        assert_eq!(v["tools"], 26);
        assert_eq!(v["resources"], 5);
    }

    #[tokio::test]
    async fn uri_desconocida_es_error() {
        assert!(read_resource("coolify://config", Path::new("x.json")).await.is_err());
    }
}
