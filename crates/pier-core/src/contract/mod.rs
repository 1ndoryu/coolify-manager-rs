/*
 * Contrato CLI para agentes (PR-007).
 *
 * Tres piezas compartidas por todos los comandos:
 * - `ExitCode`: codigos de salida semanticos (0 ok, 1 error, 2 uso, 3 drift,
 *   4 bloqueado, 5 no disponible).
 * - `json`: sobres compactos y deterministas (`ok_json`, `error_json`).
 * - `Plan`: plan verificable con `plan_hash` antes de mutar (`pier plan`).
 */

mod exit;
mod guard;
mod json;
mod plan;

#[cfg(test)]
mod tests;

pub use exit::ExitCode;
pub use guard::{
    exigir_aprobacion, exigir_confirmacion, hash_plan, huella_invocacion, normalizar_argv,
    Aprobacion,
};
pub use json::{error_json, error_kind, ok_json, to_json_compact, ErrorBody};
pub use plan::{Plan, PlanAction, PLAN_VERSION};
