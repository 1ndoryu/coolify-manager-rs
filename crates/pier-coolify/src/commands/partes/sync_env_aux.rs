/* Bloque extraido a modulo propio para mantener el archivo bajo el tope de lineas. */
use super::*;
use pier_core::infra::color::{amarillo, cian, negrita, rojo, verde};

pub(super) fn is_prefixed_coolify_target_key(key: &str) -> bool {
    let Some(rest) = key.strip_prefix("COOLIFY_VPS") else {
        return false;
    };
    let Some((index, suffix)) = rest.split_once('_') else {
        return false;
    };

    !index.is_empty()
        && index.chars().all(|ch| ch.is_ascii_digit())
        && matches!(
            suffix,
            "API_TOKEN" | "BASE_URL" | "PROJECT_UUID" | "SERVER_IP" | "SERVER_UUID" /* [235A-2] SSH_KEY_PATH ya no se empuja al compose: son paths locales (Windows)
                                                                                     * que no existen en el contenedor Linux. El template provee el path correcto. */
        )
}

pub(super) const RUST_PUSH_ALLOWLIST: &[&str] = &[
    "AI_API_URL",
    "AI_MODEL",
    "AI_RELEVANCE_ENABLED",
    "AI_ROTATION_ENABLED",
    "ALLOW_DUPLICATE_UPLOADS",
    "APP_URL",
    "BDP_BASE_URL",
    "BDP_BOOTSTRAP_USER_EMAIL",
    "BDP_DEFAULT_ARTICLE_CODE",
    "BDP_DEFAULT_ARTICLE_NAME",
    "BDP_EMPLOYEE_ID",
    "BDP_INTEGRATOR_CODE",
    "BDP_ITEMS_PROFILE_ID",
    "BDP_LOGIN",
    "BDP_PASSWORD",
    "BDP_POS_ID",
    "CHAT_WHATSAPP_DELIVERY_ENABLED",
    "CONTABO_API_PASSWORD",
    "CONTABO_API_USER",
    "CONTABO_CLIENT_ID",
    "CONTABO_CLIENT_SECRET",
    "CONTABO_DEFAULT_IMAGE_ID",
    "COOLIFY_API_TOKEN",
    "COOLIFY_BASE_URL",
    "COOLIFY_PROJECT_UUID",
    "COOLIFY_SERVER_IP",
    "COOLIFY_SERVER_UUID",
    /* [235A-2] COOLIFY_SSH_KEY_PATH no se empuja: es path local Windows. */
    "DEEPSEEK_API",
    "DEEPSEEK_API_KEY",
    "DEEPSEEK_API_URL",
    "DEEPSEEK_MODEL",
    "ERROR_REPORT_EMAIL",
    "FFMPEG_PATH",
    "FFPROBE_PATH",
    "FIXTURES_SYNC",
    "GEMINI_API_URL",
    "GLORY_ALERT_GATEWAY_URL",
    "GLORY_ALLOWED_ORIGINS",
    "GLORY_ADMIN_EMAILS",
    "GLORY_INTERNAL_ALERT_SECRET",
    "GLORY_PUBLIC_URL",
    "GLORY_SMTP_HOST",
    "GLORY_SMTP_PASSWORD",
    "GLORY_SMTP_PORT",
    "GLORY_SMTP_USER",
    "GLORY_STRIPE_HOSTING_PRICE_BASICO",
    "GLORY_STRIPE_HOSTING_PRICE_ECOMMERCE",
    "GLORY_STRIPE_HOSTING_PRICE_PRO",
    "GLORY_STRIPE_PRICE_PRO",
    "GLORY_STRIPE_PUBLISHABLE_KEY",
    "GLORY_STRIPE_SECRET_KEY",
    "GLORY_STRIPE_WEBHOOK_SECRET",
    "GLORY_TEST_CHECKOUT_EMAILS",
    "GOOGLE_GEMINI_API",
    "GROQ_API",
    "GROQ_API_1",
    "GROQ_API_2",
    "GROQ_API_3",
    "IMAGES_BASE_URL",
    "IMAGES_STORE_PATH",
    "KAMPLES_CRON_SECRET",
    "KAMPLES_PG_DBNAME",
    "KAMPLES_PG_HOST",
    "KAMPLES_PG_PASSWORD",
    "KAMPLES_PG_PORT",
    "KAMPLES_PG_USER",
    "KAMPLES_SISTEMA_USUARIO_ID",
    "META_ACCESS_TOKEN",
    "META_BUSINESS_APP_ID",
    "META_PHONE_NUMBER_ID",
    "META_WABA_ID",
    "META_WHATSAPP_NUMBER",
    "PUBLIC_URL",
    /* [299A-12] Token del agente glory-pulse (stack no-glory sin Stripe). */
    "PULSE_TOKEN",
    "SITE_URL",
    "SMTP_BCC",
    "SMTP_FROM",
    "SMTP_FROM_NAME",
    "SMTP_HOST",
    "SMTP_PASS",
    "SMTP_PASSWORD",
    "SMTP_PORT",
    "SMTP_USER",
    "SOUNDCLOUD_OAUTH_TOKEN",
    "STRIPE_SECRET_KEY",
    "STRIPE_WEBHOOK_SECRET",
    "VITE_API_URL",
    "VITE_STRIPE_PUBLISHABLE_KEY",
];

pub fn parse_env_content(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        /* ignorar comentarios y lineas vacias */
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(eq_pos) = trimmed.find('=') {
            let key = trimmed[..eq_pos]
                .trim()
                .trim_start_matches('\u{feff}')
                .to_string();
            let raw_val = trimmed[eq_pos + 1..].trim();
            /* quitar comillas opcionales alrededor del valor */
            let value = strip_quotes(raw_val).to_string();
            if !key.is_empty() {
                map.insert(key, value);
            }
        }
    }
    map
}

pub(super) fn strip_quotes(s: &str) -> &str {
    if (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')) {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

pub fn parse_coolify_envs(raw: &[serde_json::Value]) -> HashMap<String, String> {
    raw.iter()
        .filter_map(|v| {
            let key = v.get("key")?.as_str()?.to_string();
            /* usar real_value si existe (sin mascara), fallback a value */
            let value = v
                .get("real_value")
                .and_then(|v| v.as_str())
                .or_else(|| v.get("value")?.as_str())
                .unwrap_or("")
                .to_string();
            Some((key, value))
        })
        .collect()
}

pub fn compute_diff(
    local: &HashMap<String, String>,
    remote: &HashMap<String, String>,
) -> Vec<EnvDiff> {
    let mut keys: Vec<String> = local
        .keys()
        .chain(remote.keys())
        .cloned()
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    keys.sort();

    keys.into_iter()
        .filter_map(|key| {
            let local_val = local.get(&key).cloned();
            let remote_val = remote.get(&key).cloned();
            let status = match (&local_val, &remote_val) {
                (Some(l), Some(r)) if l == r => DiffStatus::Same,
                (Some(_), Some(_)) => DiffStatus::Changed,
                (Some(_), None) => DiffStatus::LocalOnly,
                (None, Some(_)) => DiffStatus::RemoteOnly,
                (None, None) => return None,
            };
            Some(EnvDiff {
                key,
                local: local_val,
                remote: remote_val,
                status,
            })
        })
        .collect()
}

pub(super) fn mask_value(v: &str) -> String {
    /* Mostrar solo los primeros 4 chars para vars con aspecto de secret */
    if v.len() > 8 {
        format!("{}****", &v[..4])
    } else {
        "****".to_string()
    }
}

pub(super) fn looks_secret(key: &str) -> bool {
    let k = key.to_uppercase();
    k.contains("SECRET")
        || k.contains("PASSWORD")
        || k.contains("LOGIN")
        || k.contains("TOKEN")
        || k.contains("KEY")
        || k.contains("PASS")
        || k == "USER"
        || k.ends_with("_USER")
        || k.contains("_USER_")
        || k.ends_with("_API")
        || k.contains("_API_")
        || k.starts_with("API_")
}


fn mostrar_valor(valor: &str, es_secreto: bool) -> String {
    if es_secreto { mask_value(valor) } else { valor.to_string() }
}

pub fn print_diff(diffs: &[EnvDiff]) {
    let changed: Vec<_> = diffs
        .iter()
        .filter(|d| !matches!(d.status, DiffStatus::Same))
        .collect();

    if changed.is_empty() {
        println!("{}", negrita(&verde("Local y remoto estan sincronizados.")));
        return;
    }

    let same_count = diffs
        .iter()
        .filter(|d| matches!(d.status, DiffStatus::Same))
        .count();
    println!(
        "  {} identicas, {} con diferencias:\n",
        same_count,
        changed.len()
    );

    for d in &changed {
        let is_secret = looks_secret(&d.key);
        match d.status {
            DiffStatus::LocalOnly => {
                let val = d.local.as_deref().unwrap_or("");
                let display = mostrar_valor(val, is_secret);
                println!(
                    "  {} {} = {}",
                    negrita(&verde("+")),
                    verde(&d.key),
                    verde(&display)
                );
                println!("    {} (solo local — no existe en Coolify)", amarillo("?"));
            }
            DiffStatus::RemoteOnly => {
                let val = d.remote.as_deref().unwrap_or("");
                let display = mostrar_valor(val, is_secret);
                println!("  {} {} = {}", negrita(&rojo("-")), rojo(&d.key), rojo(&display));
                println!("    {} (solo remoto — no existe localmente)", amarillo("?"));
            }
            DiffStatus::Changed => {
                let lv = d.local.as_deref().unwrap_or("");
                let rv = d.remote.as_deref().unwrap_or("");
                let (dl, dr) = (mostrar_valor(lv, is_secret), mostrar_valor(rv, is_secret));
                println!("  {} {}", negrita(&amarillo("~")), amarillo(&d.key));
                println!("    local:  {}", amarillo(&dl));
                println!("    remoto: {}", cian(&dr));
            }
            DiffStatus::Same => {}
        }
    }
    println!();
}

pub fn write_env_file(
    path: &Path,
    vars: &HashMap<String, String>,
) -> std::result::Result<(), CoolifyError> {
    let mut keys: Vec<&String> = vars.keys().collect();
    keys.sort();

    let mut content = String::from("# Generado por coolify-manager sync-env pull\n");
    for k in keys {
        let v = &vars[k];
        /* Envolver en comillas si el valor contiene espacios o caracteres especiales */
        if v.contains(' ') || v.contains('#') || v.contains('"') {
            content.push_str(&format!("{k}=\"{}\"\n", v.replace('"', "\\\"")));
        } else {
            content.push_str(&format!("{k}={v}\n"));
        }
    }

    std::fs::write(path, content).map_err(|e| {
        CoolifyError::Validation(format!("No se pudo escribir {}: {e}", path.display()))
    })?;
    Ok(())
}

