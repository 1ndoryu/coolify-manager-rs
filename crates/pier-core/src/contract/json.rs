/*
 * Salida JSON compacta y determinista del contrato CLI (PR-007).
 *
 * Todo JSON del contrato es una sola linea (`serde_json::to_string`), sin
 * espacios ni saltos de linea, con campos en orden fijo (structs) o
 * alfabetico (mapas de `serde_json`). Los errores nunca incluyen valores de
 * secretos: solo el mensaje del error de dominio.
 */

use serde::Serialize;

use crate::error::{ApiError, CoolifyError};

use super::exit::ExitCode;

/// Cuerpo de error del contrato JSON.
#[derive(Debug, Clone, Serialize)]
pub struct ErrorBody {
    /// Categoria estable: `validation`, `config`, `unavailable` o `error`.
    pub kind: &'static str,
    /// Codigo de salida numerico asociado.
    pub code: i32,
    /// Mensaje legible del error de dominio.
    pub message: String,
}

impl ErrorBody {
    /// Construye un cuerpo de error explicito.
    pub fn new(kind: &'static str, code: ExitCode, message: impl Into<String>) -> Self {
        Self {
            kind,
            code: code.as_i32(),
            message: message.into(),
        }
    }

    /// Deriva el cuerpo del error de dominio (sin ecoar secretos).
    pub fn from_error(error: &CoolifyError) -> Self {
        Self {
            kind: error_kind(error),
            code: ExitCode::from_error(error).as_i32(),
            message: error.to_string(),
        }
    }
}

/// Categoria estable de un error de dominio.
pub fn error_kind(error: &CoolifyError) -> &'static str {
    match error {
        CoolifyError::Blocked(_) => "blocked",
        CoolifyError::Validation(_) | CoolifyError::SiteNotFound(_) => "validation",
        CoolifyError::Config(_) => "config",
        CoolifyError::Ssh(_) => "unavailable",
        CoolifyError::Api(ApiError::Timeout { .. } | ApiError::Network(_)) => "unavailable",
        _ => "error",
    }
}

/// Serializa a JSON compacto (una linea, sin espacios).
pub fn to_json_compact<T: Serialize>(value: &T) -> Result<String, CoolifyError> {
    serde_json::to_string(value).map_err(|error| CoolifyError::Internal(format!("json: {error}")))
}

/// Sobre de exito: `{"ok":true,"command":"...", ...data}`.
pub fn ok_json<T: Serialize>(command: &'static str, data: T) -> Result<String, CoolifyError> {
    #[derive(Serialize)]
    struct Envelope<T: Serialize> {
        ok: bool,
        command: &'static str,
        #[serde(flatten)]
        data: T,
    }
    to_json_compact(&Envelope {
        ok: true,
        command,
        data,
    })
}

/// Sobre de error: `{"ok":false,"command":"...","error":{...}}`.
pub fn error_json(command: &'static str, error: &CoolifyError) -> String {
    #[derive(Serialize)]
    struct Envelope<'a> {
        ok: bool,
        command: &'a str,
        error: ErrorBody,
    }
    let envelope = Envelope {
        ok: false,
        command,
        error: ErrorBody::from_error(error),
    };
    serde_json::to_string(&envelope).unwrap_or_else(|_| {
        "{\"ok\":false,\"error\":{\"kind\":\"error\",\"code\":1,\"message\":\"error de serializacion\"}}"
            .to_string()
    })
}
