/*
 * Codigos de salida semanticos del contrato CLI (PR-007).
 *
 * Un agente distingue exito, uso invalido, drift del plan, bloqueo por
 * guardrail y dependencia no disponible sin parsear texto libre.
 */

use crate::error::{ApiError, ConfigError, CoolifyError};

/// Codigos de salida normalizados para agentes y scripts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ExitCode {
    /// Operacion completada sin cambios pendientes.
    Ok = 0,
    /// Fallo generico de ejecucion.
    Error = 1,
    /// Uso o validacion invalida (argumentos, manifiesto, configuracion).
    Usage = 2,
    /// El plan tiene cambios pendientes (drift).
    Drift = 3,
    /// Operacion bloqueada: requiere confirmacion o guardrail.
    Blocked = 4,
    /// Dependencia o acceso no disponible (config ausente, SSH, red).
    Unavailable = 5,
}

impl ExitCode {
    /// Codigo numerico para `std::process::exit`.
    pub fn as_i32(self) -> i32 {
        self as i32
    }

    /// Nombre estable del codigo (contrato JSON).
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Error => "error",
            Self::Usage => "usage",
            Self::Drift => "drift",
            Self::Blocked => "blocked",
            Self::Unavailable => "unavailable",
        }
    }

    /// Traduce un error de dominio al codigo semantico que le corresponde.
    pub fn from_error(error: &CoolifyError) -> Self {
        match error {
            CoolifyError::Blocked(_) => Self::Blocked,
            CoolifyError::Validation(_) | CoolifyError::SiteNotFound(_) => Self::Usage,
            CoolifyError::Config(ConfigError::FileNotFound { .. }) => Self::Unavailable,
            CoolifyError::Config(_) => Self::Usage,
            CoolifyError::Ssh(_) => Self::Unavailable,
            CoolifyError::Api(ApiError::Timeout { .. } | ApiError::Network(_)) => Self::Unavailable,
            _ => Self::Error,
        }
    }
}
