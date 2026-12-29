/*
 * Guardrails de mutacion del contrato CLI (PR-008).
 *
 * Separa lectura de mutacion: un comando que cambia estado remoto exige
 * aprobacion explicita (`--yes`) o el `plan_hash` que anuncio su `--dry-run`.
 * Las operaciones destructivas exigen ademas confirmacion tipada con el
 * objetivo exacto (`--confirm <objetivo>`). Todo rechazo es `Blocked` (4).
 */

use crate::error::CoolifyError;

use super::plan::sha256_hex;

/// Aprobacion explicita de una mutacion: `--yes` o el `plan_hash` del dry-run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Aprobacion {
    /// `--yes`: el operador aprueba la mutacion sin comparar plan.
    pub yes: bool,
    /// `--plan-hash <hex>`: aprueba solo si el plan coincide con esta huella.
    pub plan_hash: Option<String>,
}

impl Aprobacion {
    /// Construye la aprobacion desde los flags globales.
    pub fn nueva(yes: bool, plan_hash: Option<String>) -> Self {
        Self { yes, plan_hash }
    }
}

/// Hash SHA-256 hex de una lista de partes (JSON canonico).
pub fn hash_plan(partes: &[String]) -> String {
    let canonico = serde_json::to_string(partes).unwrap_or_else(|_| "[]".to_string());
    sha256_hex(&canonico)
}

/// Normaliza `argv` quitando los flags de guardrail/UI que no cambian el plan.
///
/// Se quitan `--yes`, `--json`, `--dry-run`, `--mcp`, `--plan-hash <v>`,
/// `--confirm <v>`, `--log-level <v>` y `--log-dir <v>` (con o sin `=`).
/// `--config`/`-c` se conservan porque cambian el objetivo del plan.
pub fn normalizar_argv(argv: &[String]) -> Vec<String> {
    let mut salida = Vec::new();
    let mut i = 0;
    while i < argv.len() {
        let arg = &argv[i];
        let nombre = arg.split('=').next().unwrap_or(arg.as_str());
        match nombre {
            "--yes" | "--json" | "--dry-run" | "--mcp" => i += 1,
            "--plan-hash" | "--confirm" | "--log-level" | "--log-dir" => {
                i += if arg.contains('=') { 1 } else { 2 };
            }
            _ => {
                salida.push(arg.clone());
                i += 1;
            }
        }
    }
    salida
}

/// Huella del plan de una invocacion: hash del `argv` normalizado.
pub fn huella_invocacion(argv: &[String]) -> String {
    hash_plan(&normalizar_argv(argv))
}

/// Exige aprobacion explicita para un comando mutante.
///
/// Si se pasa `--plan-hash`, manda el hash aunque venga tambien `--yes`: un
/// pin viejo nunca se ignora en silencio.
pub fn exigir_aprobacion(
    comando: &str,
    huella: &str,
    aprobacion: &Aprobacion,
) -> Result<(), CoolifyError> {
    if let Some(recibido) = aprobacion.plan_hash.as_deref() {
        if recibido.eq_ignore_ascii_case(huella) {
            return Ok(());
        }
        return Err(CoolifyError::Blocked(format!(
            "plan_hash no coincide para '{comando}': el plan cambio o los argumentos no son los mismos. Repite --dry-run y usa el plan_hash nuevo."
        )));
    }
    if aprobacion.yes {
        return Ok(());
    }
    Err(CoolifyError::Blocked(format!(
        "comando mutante '{comando}': requiere aprobacion explicita. Usa --dry-run para ver el plan y su plan_hash, y aplica con --yes o --plan-hash <hash>."
    )))
}

/// Exige confirmacion tipada: `--confirm` debe igualar el objetivo exacto.
pub fn exigir_confirmacion(
    comando: &str,
    objetivo: &str,
    confirm: Option<&str>,
) -> Result<(), CoolifyError> {
    match confirm {
        Some(valor) if valor == objetivo => Ok(()),
        Some(valor) => Err(CoolifyError::Blocked(format!(
            "confirmacion tipada invalida para '{comando}': '{valor}' no coincide con '{objetivo}'. Repite con --confirm {objetivo} si realmente quieres continuar."
        ))),
        None => Err(CoolifyError::Blocked(format!(
            "confirmacion tipada requerida para '{comando}': repite con --confirm {objetivo} (o usa --dry-run para previsualizar)."
        ))),
    }
}
