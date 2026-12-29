/* Tests del contrato CLI: codigos semanticos, JSON compacto y plan determinista. */

use super::*;
use crate::error::{ApiError, ConfigError, CoolifyError, SshError};
use crate::manifest::Manifest;

fn manifiesto() -> Manifest {
    Manifest::parse(
        r#"
version = 1

[[servers]]
name = "principal"
host = "203.0.113.10"
user = "deploy"
ssh_key = "env:PIER_SSH_KEY"

[servers.coolify]
base_url = "http://203.0.113.10:8000"
api_token = "env:TOK"

[[sites]]
name = "blog"
server = "principal"
runtime = "coolify"
domain = "blog.ejemplo.test"

[sites.coolify]
project_uuid = "proj-1"
server_uuid = "srv-1"

[sites.secrets]
DB_PASSWORD = "env:DB_PASS"
"#,
    )
    .unwrap()
}

#[test]
fn codigos_semanticos_tienen_valor_estable() {
    assert_eq!(ExitCode::Ok.as_i32(), 0);
    assert_eq!(ExitCode::Error.as_i32(), 1);
    assert_eq!(ExitCode::Usage.as_i32(), 2);
    assert_eq!(ExitCode::Drift.as_i32(), 3);
    assert_eq!(ExitCode::Blocked.as_i32(), 4);
    assert_eq!(ExitCode::Unavailable.as_i32(), 5);
    assert_eq!(ExitCode::Drift.nombre(), "drift");
}

#[test]
fn errores_de_dominio_se_traducen_a_codigo_semantico() {
    assert_eq!(
        ExitCode::from_error(&CoolifyError::Validation("x".to_string())),
        ExitCode::Usage
    );
    assert_eq!(
        ExitCode::from_error(&CoolifyError::SiteNotFound("blog".to_string())),
        ExitCode::Usage
    );
    assert_eq!(
        ExitCode::from_error(&CoolifyError::Config(ConfigError::FileNotFound {
            path: "settings.json".to_string()
        })),
        ExitCode::Unavailable
    );
    assert_eq!(
        ExitCode::from_error(&CoolifyError::Config(ConfigError::Parse("x".to_string()))),
        ExitCode::Usage
    );
    assert_eq!(
        ExitCode::from_error(&CoolifyError::Ssh(SshError::Disconnected)),
        ExitCode::Unavailable
    );
    assert_eq!(
        ExitCode::from_error(&CoolifyError::Api(ApiError::Timeout { seconds: 5 })),
        ExitCode::Unavailable
    );
    assert_eq!(
        ExitCode::from_error(&CoolifyError::Api(ApiError::HttpError {
            status: 500,
            body: "x".to_string()
        })),
        ExitCode::Error
    );
    assert_eq!(
        ExitCode::from_error(&CoolifyError::Internal("x".to_string())),
        ExitCode::Error
    );
}

#[test]
fn ok_json_es_compacto_y_determinista() {
    #[derive(serde::Serialize)]
    struct Datos {
        version: u32,
        sites: usize,
    }
    let primero = ok_json("validate", Datos { version: 1, sites: 2 }).unwrap();
    let segundo = ok_json("validate", Datos { version: 1, sites: 2 }).unwrap();
    assert_eq!(primero, segundo);
    assert_eq!(primero, r#"{"ok":true,"command":"validate","version":1,"sites":2}"#);
    assert!(!primero.contains('\n'));
    assert!(!primero.contains(": "));
}

#[test]
fn error_json_es_compacto_y_sin_secretos() {
    let error = CoolifyError::Validation("manifiesto invalido".to_string());
    let texto = error_json("validate", &error);
    assert_eq!(
        texto,
        r#"{"ok":false,"command":"validate","error":{"kind":"validation","code":2,"message":"Validacion: manifiesto invalido"}}"#
    );
    assert!(!texto.contains('\n'));
}

#[test]
fn plan_cero_config_es_vacio_y_valido() {
    let plan = Plan::empty(None);
    assert_eq!(plan.version, PLAN_VERSION);
    assert_eq!(plan.kind, "plan");
    assert!(plan.dry_run);
    assert!(plan.manifest.is_none());
    assert!(plan.actions.is_empty());
    assert_eq!(plan.changes, 0);
    assert_eq!(plan.exit_code(), ExitCode::Ok);
    let json = plan.to_json_compact().unwrap();
    assert!(json.starts_with(r#"{"version":1,"kind":"plan","dry_run":true,"actions":[],"changes":0,"plan_hash":""#));
    assert!(!json.contains('\n'));
    assert!(!json.contains("settings.json"));
    let releido: Plan = serde_json::from_str(&json).unwrap();
    assert_eq!(releido, plan);
}

#[test]
fn plan_de_manifiesto_es_determinista_y_ordena_acciones() {
    let manifest = manifiesto();
    let plan = Plan::from_manifest(&manifest, "pier.toml");
    assert_eq!(plan.manifest.as_deref(), Some("pier.toml"));
    assert_eq!(plan.actions.len(), 2);
    assert_eq!(plan.actions[0].id, "server:principal");
    assert_eq!(plan.actions[1].id, "site:blog");
    assert_eq!(plan.changes, 1);
    assert_eq!(plan.exit_code(), ExitCode::Drift);
    assert_eq!(plan.actions[1].runtime.as_deref(), Some("coolify"));
    assert_eq!(plan.actions[1].domain.as_deref(), Some("blog.ejemplo.test"));

    let otra = Plan::from_manifest(&manifest, "pier.toml");
    assert_eq!(plan.plan_hash, otra.plan_hash);
    assert_eq!(plan.to_json_compact().unwrap(), otra.to_json_compact().unwrap());
    assert_eq!(plan.plan_hash.len(), 64);
}

#[test]
fn plan_cambia_de_hash_si_cambia_el_manifiesto() {
    let base = Plan::from_manifest(&manifiesto(), "pier.toml");
    let mut otro = manifiesto();
    otro.sites[0].domain = "tienda.ejemplo.test".to_string();
    let cambiado = Plan::from_manifest(&otro, "pier.toml");
    assert_ne!(base.plan_hash, cambiado.plan_hash);
}

#[test]
fn plan_no_expone_valores_de_secretos() {
    let manifest = manifiesto();
    let plan = Plan::from_manifest(&manifest, "pier.toml");
    let json = plan.to_json_compact().unwrap();
    assert!(!json.contains("DB_PASS"));
    assert!(!json.contains("PIER_SSH_KEY"));
    assert!(!json.contains("env:"));
    assert!(!json.contains("file:"));
}

fn argv(partes: &[&str]) -> Vec<String> {
    partes.iter().map(|p| p.to_string()).collect()
}

#[test]
fn aprobacion_exige_yes_o_plan_hash() {
    let huella = huella_invocacion(&argv(&["purge-docker-host", "--target", "default", "--dry-run"]));
    assert_eq!(huella.len(), 64);
    let error = exigir_aprobacion("purge-docker-host", &huella, &Aprobacion::default()).unwrap_err();
    assert!(matches!(error, CoolifyError::Blocked(_)));
    assert_eq!(ExitCode::from_error(&error), ExitCode::Blocked);
    assert_eq!(error_kind(&error), "blocked");
    assert!(exigir_aprobacion("purge-docker-host", &huella, &Aprobacion::nueva(true, None)).is_ok());
    assert!(exigir_aprobacion(
        "purge-docker-host",
        &huella,
        &Aprobacion::nueva(false, Some(huella.clone()))
    )
    .is_ok());
    let malo = "0".repeat(64);
    let error =
        exigir_aprobacion("purge-docker-host", &huella, &Aprobacion::nueva(false, Some(malo.clone())))
            .unwrap_err();
    assert!(matches!(error, CoolifyError::Blocked(_)));
    /* Un pin de plan viejo no se ignora aunque venga --yes. */
    let error =
        exigir_aprobacion("purge-docker-host", &huella, &Aprobacion::nueva(true, Some(malo)))
            .unwrap_err();
    assert!(matches!(error, CoolifyError::Blocked(_)));
}

#[test]
fn huella_ignora_flags_de_guardrail_y_ui() {
    let dry = argv(&["purge-docker-host", "--target", "default", "--dry-run", "--json"]);
    let apply = argv(&[
        "--json",
        "purge-docker-host",
        "--target",
        "default",
        "--yes",
        "--confirm",
        "default",
        "--plan-hash",
        "abc",
        "--log-level",
        "debug",
    ]);
    assert_eq!(huella_invocacion(&dry), huella_invocacion(&apply));
    let otro = argv(&["purge-docker-host", "--target", "default", "--all-data"]);
    assert_ne!(huella_invocacion(&dry), huella_invocacion(&otro));
    let con_igual = argv(&["purge-docker-host", "--target=default", "--plan-hash=abc"]);
    let base = argv(&["purge-docker-host", "--target=default"]);
    assert_eq!(huella_invocacion(&con_igual), huella_invocacion(&base));
}

#[test]
fn confirmacion_tipada_exige_objetivo_exacto() {
    assert!(exigir_confirmacion("purge-docker-host", "default", Some("default")).is_ok());
    assert!(exigir_confirmacion("purge-docker-host", "default", Some("otro")).is_err());
    assert!(exigir_confirmacion("purge-docker-host", "default", None).is_err());
    assert!(exigir_confirmacion("purge-docker-host", "default", Some("Default")).is_err());
    let error = exigir_confirmacion("purge-docker-host", "default", None).unwrap_err();
    assert!(matches!(error, CoolifyError::Blocked(_)));
    assert!(error.to_string().contains("--confirm default"));
}

#[test]
fn plan_from_actions_ordena_y_hashea_acciones() {
    let accion = |id: &str, mutates: bool| PlanAction {
        id: id.to_string(),
        kind: "compose".to_string(),
        target: "blog".to_string(),
        runtime: Some("compose".to_string()),
        server: Some("default".to_string()),
        domain: Some("blog.ejemplo.test".to_string()),
        mutates,
        description: format!("accion {id}"),
    };
    let plan = Plan::from_actions(None, vec![accion("b", true), accion("a", false)]);
    assert_eq!(plan.actions[0].id, "a");
    assert_eq!(plan.actions[1].id, "b");
    assert_eq!(plan.changes, 1);
    assert_eq!(plan.plan_hash.len(), 64);
    let mismo = Plan::from_actions(None, vec![accion("a", false), accion("b", true)]);
    assert_eq!(plan.plan_hash, mismo.plan_hash);
    let otro = Plan::from_actions(None, vec![accion("a", false), accion("b", false)]);
    assert_ne!(plan.plan_hash, otro.plan_hash);
}
