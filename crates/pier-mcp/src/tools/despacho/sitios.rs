/*
 * MCP Tools — despacho/sitios: routers de sitios (vida y config).
 * (split 119A-5 de despacho.rs para bajar del limite de 500 lineas;
 * codigo verbatim del original.)
 * [PR-009] Tools pier_* y respuestas JSON compactas.
 */

use super::comun::{get_bool, get_opt_str, get_str, get_str_or};
use super::super::catalogo;
use pier_core::error::CoolifyError;

use serde_json::Value;
use std::path::Path;

/* [119A-3] Despacho por dominio: cada grupo contiene sus brazos del match
 * movidos verbatim desde `call_tool`. `call_tool` queda como dispatcher fino. */
pub(crate) async fn despachar_sitios(
    config_path: &Path,
    name: &str,
    args: &Value,
) -> std::result::Result<String, CoolifyError> {
    match name {
        "pier_new_site" | "pier_deploy_theme" | "pier_list_sites" | "pier_restart" => {
            despachar_sitios_vida(config_path, name, args).await
        }
        _ => despachar_sitios_config(config_path, name, args).await,
    }
}

/* Sitios vida: crear, tema, listar y reiniciar. */
async fn despachar_sitios_vida(
    config_path: &Path,
    name: &str,
    args: &Value,
) -> std::result::Result<String, CoolifyError> {
    match name {
        "pier_new_site" => {
            let site_name = get_str(args, "site_name")?;
            let domain = get_str(args, "domain")?;
            let glory_branch = get_str_or(args, "glory_branch", "main");
            let library_branch = get_str_or(args, "library_branch", "main");
            let template = get_str_or(args, "template", "wordpress");
            let target = get_opt_str(args, "target");
            /* [268A-5] Parámetros opcionales del stack Rust para proyectos no-glory */
            let repo_url = args.get("repo_url").and_then(|v| v.as_str());
            let app_bin = args.get("app_bin").and_then(|v| v.as_str());
            let frontend_dir = args.get("frontend_dir").and_then(|v| v.as_str());
            /* [119A-4] Imagen precompilada opcional (registry/owner/app:tag) */
            let image = args.get("image").and_then(|v| v.as_str());
            let skip_theme = get_bool(args, "skip_theme");
            let skip_cache = get_bool(args, "skip_cache");
            /* [01AA-3] Modo de build opcional; por defecto laptop para sitios nuevos. */
            let build_mode = get_str_or(args, "build_mode", "laptop");

            pier_legacy::commands::new_site::execute(&pier_legacy::commands::new_site::ParamsNewSite {
                config_path,
                site_name: &site_name,
                domain: &domain,
                glory_branch: &glory_branch,
                library_branch: &library_branch,
                template: &template,
                target_name: target.as_deref(),
                repo_url,
                app_bin,
                frontend_dir,
                image,
                skip_theme,
                skip_cache,
                build_mode: &build_mode,
            })
            .await?;
            Ok(catalogo::ok(
                "pier_new_site",
                &format!("Sitio '{site_name}' creado exitosamente en {domain}"),
            ))
        }

        "pier_deploy_theme" => {
            let site_name = get_str(args, "site_name")?;
            let glory_branch = get_opt_str(args, "glory_branch");
            let library_branch = get_opt_str(args, "library_branch");
            let update = get_bool(args, "update");
            let skip_react = get_bool(args, "skip_react");
            let force = get_bool(args, "force");
            let skip_backup = get_bool(args, "skip_backup");

            pier_legacy::commands::deploy_theme::execute(
                &pier_legacy::commands::deploy_theme::ParamsDeployTheme {
                    config_path,
                    site_name: &site_name,
                    glory_branch: glory_branch.as_deref(),
                    library_branch: library_branch.as_deref(),
                    update,
                    skip_react,
                    force,
                    skip_backup,
                },
            )
            .await?;
            Ok(catalogo::ok(
                "pier_deploy_theme",
                &format!("Tema desplegado en '{site_name}'"),
            ))
        }

        "pier_list_sites" => {
            let detailed = get_bool(args, "detailed");
            let json = pier_coolify::commands::list_sites::listar_json(config_path, detailed).await?;
            let data: Value = serde_json::from_str(&json)
                .map_err(|e| CoolifyError::Internal(format!("list_sites json: {e}")))?;
            Ok(catalogo::ok_data("pier_list_sites", data))
        }

        "pier_restart" => {
            let site_name = get_opt_str(args, "site_name");
            let all = get_bool(args, "all");
            let only_db = get_bool(args, "only_db");
            let only_wordpress = get_bool(args, "only_wordpress");
            pier_coolify::commands::restart_site::execute(
                config_path,
                site_name.as_deref(),
                all,
                only_db,
                only_wordpress,
            )
            .await?;
            Ok(catalogo::ok("pier_restart", "Servicio(s) reiniciado(s)"))
        }

        _ => Err(CoolifyError::Validation(format!(
            "Tool '{name}' no es de sitios vida"
        ))),
    }
}

/* Sitios config: dominio, redeploy y websocket. */
async fn despachar_sitios_config(
    config_path: &Path,
    name: &str,
    args: &Value,
) -> std::result::Result<String, CoolifyError> {
    match name {
        "pier_set_domain" => {
            let site_name = get_str(args, "site_name")?;
            let new_domain = get_str(args, "new_domain")?;
            pier_legacy::commands::set_domain::execute(config_path, &site_name, &new_domain).await?;
            Ok(catalogo::ok(
                "pier_set_domain",
                &format!("Dominio actualizado a '{new_domain}'"),
            ))
        }

        "pier_redeploy" => {
            let site_name = get_str(args, "site_name")?;
            pier_coolify::commands::redeploy::execute(config_path, &site_name, false).await?;
            Ok(catalogo::ok(
                "pier_redeploy",
                &format!("Redeploy iniciado para '{site_name}'"),
            ))
        }

        "pier_deploy_websocket" => {
            let site_name = get_str(args, "site_name")?;
            pier_coolify::commands::deploy_websocket::execute(config_path, &site_name).await?;
            Ok(catalogo::ok(
                "pier_deploy_websocket",
                &format!("WebSocket desplegado en '{site_name}'"),
            ))
        }

        _ => Err(CoolifyError::Validation(format!(
            "Tool '{name}' no es de sitios"
        ))),
    }
}
