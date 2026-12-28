/*
 * Helpers de sync-env: parsing de archivos .env, diff local/remoto,
 * politicas de push (blocklist/allowlist) y rendering de salida.
 * Extraido de sync_env.rs (Fase H): helpers sin I/O remoto para mantener
 * el comando (orquestacion) bajo el limite de lineas.
 */

use pier_core::domain::StackTemplate;
use pier_core::error::CoolifyError;

use pier_core::infra::color::{rojo, verde};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[path = "partes/sync_env_aux.rs"]
mod sync_env_aux;
pub use sync_env_aux::*;

#[derive(Debug, Clone)]
pub enum DiffStatus {
    LocalOnly,
    RemoteOnly,
    Changed,
    Same,
}

#[derive(Clone)]
pub struct EnvDiff {
    pub key: String,
    pub local: Option<String>,
    pub remote: Option<String>,
    pub status: DiffStatus,
}

pub struct LocalEnvBundle {
    pub vars: HashMap<String, String>,
    pub files: Vec<PathBuf>,
    pub derived: Vec<String>,
}

pub struct RequiredEnvStatus {
    pub key: &'static str,
    pub scope: &'static str,
    pub local_present: bool,
    pub remote_present: bool,
}

pub fn resolve_env_path(config_path: &Path, env_file: Option<&Path>) -> PathBuf {
    if let Some(p) = env_file {
        return p.to_path_buf();
    }
    /* Subir dos niveles desde config/settings.json → raiz del proyecto */
    if let Some(parent) = config_path.parent().and_then(|p| p.parent()) {
        let candidate = parent.join(".env");
        if candidate.exists() {
            return candidate;
        }
        let candidate_local = parent.join(".env.local");
        if candidate_local.exists() {
            return candidate_local;
        }
    }
    /* Fallback: cwd */
    if let Ok(cwd) = std::env::current_dir() {
        let candidate = cwd.join(".env");
        if candidate.exists() {
            return candidate;
        }
    }
    /* Retornar ruta por defecto aunque no exista */
    config_path
        .parent()
        .and_then(|p| p.parent())
        .map(|p| p.join(".env"))
        .unwrap_or_else(|| PathBuf::from(".env"))
}

pub fn read_env_bundle(path: &Path) -> std::result::Result<LocalEnvBundle, CoolifyError> {
    let mut vars = read_env_file(path)?;
    let mut files = vec![path.to_path_buf()];
    let mut derived = Vec::new();

    if let Some(project_root) = project_root_for_env(path) {
        for candidate in [
            project_root.join("frontend/.env"),
            project_root.join("frontend/.env.local"),
        ] {
            if candidate.exists() && candidate != path {
                let extra = read_env_file(&candidate)?;
                vars.extend(extra);
                files.push(candidate);
            }
        }
    }

    if !vars.contains_key("VITE_STRIPE_PUBLISHABLE_KEY") {
        if let Some(value) = vars.get("GLORY_STRIPE_PUBLISHABLE_KEY").cloned() {
            vars.insert("VITE_STRIPE_PUBLISHABLE_KEY".to_string(), value);
            derived.push("VITE_STRIPE_PUBLISHABLE_KEY <- GLORY_STRIPE_PUBLISHABLE_KEY".to_string());
        }
    }

    Ok(LocalEnvBundle {
        vars,
        files,
        derived,
    })
}

fn project_root_for_env(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    if parent.file_name().and_then(|n| n.to_str()) == Some("frontend") {
        return parent.parent().map(Path::to_path_buf);
    }
    Some(parent.to_path_buf())
}

pub fn read_env_file(path: &Path) -> std::result::Result<HashMap<String, String>, CoolifyError> {
    if !path.exists() {
        return Err(CoolifyError::Validation(format!(
            "Archivo .env no encontrado: {}",
            path.display()
        )));
    }
    let content = std::fs::read_to_string(path).map_err(|e| {
        CoolifyError::Validation(format!("No se pudo leer {}: {e}", path.display()))
    })?;
    Ok(parse_env_content(&content))
}

pub fn normalize_only_keys(keys: &[String]) -> HashSet<String> {
    keys.iter()
        .flat_map(|key| key.split(','))
        .map(|key| key.trim().trim_start_matches('\u{feff}').to_string())
        .filter(|key| !key.is_empty())
        .collect()
}

pub fn filter_diffs(diffs: &[EnvDiff], only_filter: &HashSet<String>) -> Vec<EnvDiff> {
    diffs
        .iter()
        .filter(|diff| only_filter.is_empty() || only_filter.contains(&diff.key))
        .cloned()
        .collect()
}

pub fn required_env_status(
    template: &StackTemplate,
    local: &HashMap<String, String>,
    remote: &HashMap<String, String>,
) -> Vec<RequiredEnvStatus> {
    required_env_keys(template)
        .into_iter()
        .map(|(key, scope)| RequiredEnvStatus {
            key,
            scope,
            local_present: local.get(key).is_some_and(|v| !v.trim().is_empty()),
            remote_present: remote.get(key).is_some_and(|v| !v.trim().is_empty()),
        })
        .collect()
}

fn required_env_keys(template: &StackTemplate) -> Vec<(&'static str, &'static str)> {
    match template {
        StackTemplate::Rust => vec![
            ("VITE_STRIPE_PUBLISHABLE_KEY", "frontend build"),
            ("GLORY_STRIPE_SECRET_KEY", "backend runtime"),
            ("GLORY_STRIPE_WEBHOOK_SECRET", "backend runtime"),
        ],
        _ => Vec::new(),
    }
}

pub fn print_required_env_status(statuses: &[RequiredEnvStatus]) {
    if statuses.is_empty() {
        return;
    }
    println!("Variables requeridas:");
    for status in statuses {
        let local = if status.local_present {
            verde("local OK")
        } else {
            rojo("local FALTA")
        };
        let remote = if status.remote_present {
            verde("Coolify OK")
        } else {
            rojo("Coolify FALTA")
        };
        println!(
            "  - {} ({}) — {}, {}",
            status.key, status.scope, local, remote
        );
    }
    println!();
}

pub fn is_blocked_push_key(key: &str) -> bool {
    key.starts_with("SERVICE_")
        || matches!(
            key,
            "DATABASE_URL" | "JWT_SECRET" | "HOST" | "PORT" | "STATIC_DIR" | "SQLX_OFFLINE"
        )
}

pub fn is_allowed_push_key(template: &StackTemplate, key: &str) -> bool {
    match template {
        StackTemplate::Rust => {
            RUST_PUSH_ALLOWLIST.contains(&key) || is_prefixed_coolify_target_key(key)
        }
        _ => true,
    }
}

/* Una clave nombrada con --only es intencion explicita: se salta la lista
 * blanca (pensada contra pushes masivos accidentales del .env), pero nunca las
 * claves gestionadas por Coolify. Asi subir un secreto nuevo no obliga a
 * editar el tool. */
pub fn permitida_en_push(
    template: &StackTemplate,
    key: &str,
    only_filter: &HashSet<String>,
) -> bool {
    !is_blocked_push_key(key) && (is_allowed_push_key(template, key) || only_filter.contains(key))
}

/* Un push acotado (--only) con claves permitidas NO exige el trio requerido
 * en local: un upsert de claves nombradas no puede eliminar requeridas, y
 * bloquearlo deja sitios sin Stripe (p. ej. inmobiliarias) sin poder
 * sincronizar NADA — ni siquiera VITE_API_URL. El gate completo sigue vigente
 * en pushes sin filtro, y el diff siempre reporta el estado. */
pub fn push_acotado_exime_requeridas(
    template: &StackTemplate,
    only_filter: &HashSet<String>,
) -> bool {
    !only_filter.is_empty()
        && only_filter
            .iter()
            .all(|k| permitida_en_push(template, k, only_filter))
}

/* [225A-5] El panel de infraestructura necesita COOLIFY_VPSn_* completos en runtime.
 * Mantener esto generico evita repetir la deuda VPS1/VPS2 cuando se agregue otra VPS. */
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_env_content_basic() {
        let content = "KEY=value\nOTHER = val2 \n# comment\n\nEMPTY=";
        let map = parse_env_content(content);
        assert_eq!(map["KEY"], "value");
        assert_eq!(map["OTHER"], "val2");
        assert!(map.contains_key("EMPTY"));
        assert!(!map.contains_key("comment"));
    }

    #[test]
    fn test_parse_env_content_quotes() {
        let content = "QUOTED=\"hello world\"\nSINGLE='value'";
        let map = parse_env_content(content);
        assert_eq!(map["QUOTED"], "hello world");
        assert_eq!(map["SINGLE"], "value");
    }

    #[test]
    fn test_diff_same() {
        let mut local = HashMap::new();
        let mut remote = HashMap::new();
        local.insert("A".into(), "1".into());
        remote.insert("A".into(), "1".into());
        let diffs = compute_diff(&local, &remote);
        assert!(matches!(diffs[0].status, DiffStatus::Same));
    }

    #[test]
    fn derives_vite_stripe_from_public_backend_key() {
        let temp = tempfile::tempdir().unwrap();
        let env_path = temp.path().join(".env");
        std::fs::write(&env_path, "GLORY_STRIPE_PUBLISHABLE_KEY=pk_live_test\n").unwrap();

        let bundle = read_env_bundle(&env_path).unwrap();
        let local = bundle.vars;
        let remote = HashMap::new();

        let status = required_env_status(&StackTemplate::Rust, &local, &remote);
        let vite = status
            .iter()
            .find(|s| s.key == "VITE_STRIPE_PUBLISHABLE_KEY")
            .unwrap();
        assert!(vite.local_present);
        assert!(!vite.remote_present);
    }

    #[test]
    fn rust_policy_blocks_runtime_infra_and_allows_vite_stripe() {
        assert!(is_blocked_push_key("DATABASE_URL"));
        assert!(is_blocked_push_key("SERVICE_PASSWORD_POSTGRES"));
        assert!(!is_allowed_push_key(
            &StackTemplate::Rust,
            "CLIENT_SECRET_CONTABO"
        ));
        assert!(is_allowed_push_key(
            &StackTemplate::Rust,
            "VITE_STRIPE_PUBLISHABLE_KEY"
        ));
        assert!(is_allowed_push_key(
            &StackTemplate::Rust,
            "GLORY_STRIPE_SECRET_KEY"
        ));
    }

    #[test]
    fn rust_policy_allows_nakomi_whatsapp_gateway_keys() {
        for key in [
            "CHAT_WHATSAPP_DELIVERY_ENABLED",
            "GLORY_ALERT_GATEWAY_URL",
            "GLORY_INTERNAL_ALERT_SECRET",
        ] {
            assert!(
                is_allowed_push_key(&StackTemplate::Rust, key),
                "{key} debe permitirse para configurar el gateway interno de WhatsApp"
            );
        }
    }

    #[test]
    fn push_acotado_con_claves_permitidas_exime_trio_requerido() {
        let solo_vite: HashSet<String> = ["VITE_API_URL".to_string()].into_iter().collect();
        assert!(push_acotado_exime_requeridas(
            &StackTemplate::Rust,
            &solo_vite
        ));
        /* Sin filtro el gate completo sigue vigente. */
        assert!(!push_acotado_exime_requeridas(
            &StackTemplate::Rust,
            &HashSet::new()
        ));
        /* Una clave gestionada por Coolify no exime aunque se nombre. */
        let mixto: HashSet<String> = ["VITE_API_URL".to_string(), "DATABASE_URL".to_string()]
            .into_iter()
            .collect();
        assert!(!push_acotado_exime_requeridas(&StackTemplate::Rust, &mixto));
    }

    #[test]
    fn clave_nombrada_con_only_salta_la_lista_blanca() {
        let nombrada: HashSet<String> = ["WA_WEBHOOK_SECRETO".to_string()].into_iter().collect();
        /* Fuera de la lista blanca: solo pasa si la nombra --only. */
        assert!(!is_allowed_push_key(
            &StackTemplate::Rust,
            "WA_WEBHOOK_SECRETO"
        ));
        assert!(permitida_en_push(
            &StackTemplate::Rust,
            "WA_WEBHOOK_SECRETO",
            &nombrada
        ));
        assert!(!permitida_en_push(
            &StackTemplate::Rust,
            "WA_WEBHOOK_SECRETO",
            &HashSet::new()
        ));
        /* Y exime el trio requerido, como cualquier push acotado permitido. */
        assert!(push_acotado_exime_requeridas(
            &StackTemplate::Rust,
            &nombrada
        ));
    }

    #[test]
    fn clave_gestionada_por_coolify_sigue_bloqueada_aunque_se_nombre() {
        let nombrada: HashSet<String> = ["DATABASE_URL".to_string()].into_iter().collect();
        assert!(!permitida_en_push(
            &StackTemplate::Rust,
            "DATABASE_URL",
            &nombrada
        ));
    }
}
