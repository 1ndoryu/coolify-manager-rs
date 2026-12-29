/*
 * Errores del manifiesto `pier.toml` (PR-006).
 *
 * Los mensajes nunca copian valores del archivo: un secreto pegado por error
 * no debe terminar en stderr ni en un log. Los errores de sintaxis reportan
 * solo linea y columna.
 */

use std::fmt;

use serde::Serialize;

/// Problema concreto de validacion del manifiesto.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ManifestIssue {
    /// Ruta del campo (`sites[0].server`, `version`, ...).
    pub path: String,
    /// Motivo legible del rechazo.
    pub message: String,
}

/// Error de carga, parseo o validacion del manifiesto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestError {
    /// Todos los problemas encontrados (nunca incluye valores secretos).
    pub issues: Vec<ManifestIssue>,
}

impl ManifestError {
    /// Error con un unico problema.
    pub fn single(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            issues: vec![ManifestIssue {
                path: path.into(),
                message: message.into(),
            }],
        }
    }

    /// `true` si no hay problemas.
    pub fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }

    /// Cantidad de problemas.
    pub fn len(&self) -> usize {
        self.issues.len()
    }
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let total = self.issues.len();
        let plural = if total == 1 { "problema" } else { "problemas" };
        write!(f, "manifiesto invalido ({total} {plural}):")?;
        for issue in &self.issues {
            write!(f, "\n  - {}: {}", issue.path, issue.message)?;
        }
        Ok(())
    }
}

impl std::error::Error for ManifestError {}

/// Error de sintaxis TOML: solo linea y columna, nunca el texto de la linea.
pub(super) fn error_sintaxis(raw: &str, error: &toml::de::Error) -> ManifestError {
    let (linea, columna) = match error.span() {
        Some(span) => posicion(raw, span.start),
        None => (1, 1),
    };
    ManifestError::single(
        "toml",
        format!("error de sintaxis TOML en linea {linea}, columna {columna}"),
    )
}

/// Error de esquema (campo desconocido, tipo incorrecto, secreto en claro).
pub(super) fn error_esquema(error: &toml::de::Error) -> ManifestError {
    let mensaje = error.message().trim();
    if mensaje.is_empty() {
        ManifestError::single("esquema", "estructura invalida")
    } else {
        ManifestError::single("esquema", mensaje)
    }
}

fn posicion(raw: &str, inicio: usize) -> (usize, usize) {
    let hasta = raw.get(..inicio).unwrap_or("");
    let linea = hasta.bytes().filter(|b| *b == b'\n').count() + 1;
    let columna = hasta
        .rsplit('\n')
        .next()
        .map(|texto| texto.chars().count())
        .unwrap_or(0)
        + 1;
    (linea, columna)
}
