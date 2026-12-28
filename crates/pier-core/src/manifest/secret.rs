/*
 * Referencias de secreto del manifiesto `pier.toml` (PR-006).
 *
 * Un secreto nunca se escribe en claro en el manifiesto: se referencia por
 * variable de entorno (`env:VAR`) o por archivo (`file:RUTA`). Cualquier otro
 * formato se rechaza sin ecoar el valor recibido, para que un secreto pegado
 * por error no termine en un mensaje de error ni en un log.
 */

use std::fmt;

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize, Serializer};

/// Prefijo de una referencia a variable de entorno.
pub const PREFIJO_ENV: &str = "env:";
/// Prefijo de una referencia a archivo local.
pub const PREFIJO_FILE: &str = "file:";

/// Referencia a un secreto: `env:VAR` o `file:RUTA`.
///
/// La construccion siempre pasa por `parse`, asi que una instancia existente
/// es por definicion una referencia valida (nunca un valor en claro).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SecretRef {
    raw: String,
}

impl SecretRef {
    /// Parsea una referencia `env:VAR` o `file:RUTA`.
    pub fn parse(raw: &str) -> Result<Self, SecretRefError> {
        let trimmed = raw.trim();
        if let Some(var) = trimmed.strip_prefix(PREFIJO_ENV) {
            return Self::desde_env(trimmed, var);
        }
        if let Some(path) = trimmed.strip_prefix(PREFIJO_FILE) {
            return Self::desde_file(trimmed, path);
        }
        Err(SecretRefError::Formato)
    }

    fn desde_env(trimmed: &str, var: &str) -> Result<Self, SecretRefError> {
        if !es_variable_entorno(var) {
            return Err(SecretRefError::VariableInvalida);
        }
        Ok(Self {
            raw: trimmed.to_string(),
        })
    }

    fn desde_file(trimmed: &str, path: &str) -> Result<Self, SecretRefError> {
        if !es_ruta_archivo(path) {
            return Err(SecretRefError::RutaInvalida);
        }
        Ok(Self {
            raw: trimmed.to_string(),
        })
    }

    /// Construye `env:VAR`.
    pub fn env(var: &str) -> Result<Self, SecretRefError> {
        Self::parse(&format!("{PREFIJO_ENV}{var}"))
    }

    /// Construye `file:RUTA`.
    pub fn file(path: &str) -> Result<Self, SecretRefError> {
        Self::parse(&format!("{PREFIJO_FILE}{path}"))
    }

    /// Construye `env:VAR` saneando el nombre a `[A-Z_][A-Z0-9_]*`.
    ///
    /// Lo usa el importador con nombres derivados de sitios y targets, donde
    /// el resultado solo depende de un slug ya validado.
    pub(super) fn env_saneado(var: &str) -> Self {
        let mut nombre: String = var
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect();
        if nombre.is_empty() || nombre.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            nombre.insert(0, '_');
        }
        Self {
            raw: format!("{PREFIJO_ENV}{nombre}"),
        }
    }

    /// Texto canonico de la referencia (`env:VAR` o `file:RUTA`).
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Nombre de la variable si la referencia es `env:`.
    pub fn env_var(&self) -> Option<&str> {
        self.raw.strip_prefix(PREFIJO_ENV)
    }

    /// Ruta si la referencia es `file:`.
    pub fn file_path(&self) -> Option<&str> {
        self.raw.strip_prefix(PREFIJO_FILE)
    }

    /// `true` si la referencia apunta a una variable de entorno.
    pub fn is_env(&self) -> bool {
        self.env_var().is_some()
    }

    /// Representacion segura para logs: `env:VAR` se conserva (el nombre no es
    /// el secreto); `file:RUTA` se redacta a `file:***`.
    pub fn redacted(&self) -> String {
        match self.env_var() {
            Some(var) => format!("{PREFIJO_ENV}{var}"),
            None => format!("{PREFIJO_FILE}***"),
        }
    }
}

impl fmt::Display for SecretRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

impl Serialize for SecretRef {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.raw)
    }
}

impl<'de> Deserialize<'de> for SecretRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(|error| de::Error::custom(error.to_string()))
    }
}

/// Motivo por el que una referencia de secreto no es valida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretRefError {
    /// No empieza por `env:` ni por `file:`.
    Formato,
    /// `env:` sin un nombre de variable valido.
    VariableInvalida,
    /// `file:` sin una ruta valida.
    RutaInvalida,
}

impl fmt::Display for SecretRefError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let detalle = match self {
            Self::Formato => "referencia de secreto invalida: usa env:VAR o file:RUTA (sin valores en claro)",
            Self::VariableInvalida => {
                "env: requiere un nombre de variable valido ([A-Za-z_][A-Za-z0-9_]*)"
            }
            Self::RutaInvalida => "file: requiere una ruta no vacia, sin espacios, '\\' ni '..'",
        };
        f.write_str(detalle)
    }
}

impl std::error::Error for SecretRefError {}

/// `[A-Za-z_][A-Za-z0-9_]*` — nombre de variable de entorno o clave de secreto.
pub fn es_variable_entorno(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn es_ruta_archivo(path: &str) -> bool {
    if path.is_empty() || path.chars().any(|c| c.is_whitespace() || c == '\0') {
        return false;
    }
    if path.contains('\\') {
        return false;
    }
    !path.split('/').any(|segmento| segmento == "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_acepta_env_y_file() {
        let env = SecretRef::parse("env:COOLIFY_API_TOKEN").unwrap();
        assert_eq!(env.env_var(), Some("COOLIFY_API_TOKEN"));
        assert_eq!(env.file_path(), None);
        assert!(env.is_env());
        assert_eq!(env.to_string(), "env:COOLIFY_API_TOKEN");

        let file = SecretRef::parse("file:/run/secrets/db_password").unwrap();
        assert_eq!(file.file_path(), Some("/run/secrets/db_password"));
        assert_eq!(file.env_var(), None);
        assert!(!file.is_env());
    }

    #[test]
    fn parse_rechaza_valor_en_claro_sin_ecoado() {
        let error = SecretRef::parse("sup3r-s3creto-real").unwrap_err();
        assert_eq!(error, SecretRefError::Formato);
        assert!(!error.to_string().contains("sup3r"));
    }

    #[test]
    fn parse_rechaza_variable_invalida() {
        assert_eq!(
            SecretRef::parse("env:1MAL").unwrap_err(),
            SecretRefError::VariableInvalida
        );
        assert_eq!(
            SecretRef::parse("env:").unwrap_err(),
            SecretRefError::VariableInvalida
        );
        assert_eq!(
            SecretRef::parse("env:CON-ESPACIO").unwrap_err(),
            SecretRefError::VariableInvalida
        );
    }

    #[test]
    fn parse_rechaza_ruta_invalida() {
        assert_eq!(
            SecretRef::parse("file:").unwrap_err(),
            SecretRefError::RutaInvalida
        );
        assert_eq!(
            SecretRef::parse("file:../fuera").unwrap_err(),
            SecretRefError::RutaInvalida
        );
        assert_eq!(
            SecretRef::parse("file:C:\\datos\\clave").unwrap_err(),
            SecretRefError::RutaInvalida
        );
        assert_eq!(
            SecretRef::parse("file:/run/secrets/con espacio").unwrap_err(),
            SecretRefError::RutaInvalida
        );
    }

    #[test]
    fn redacted_oculta_la_ruta_de_archivo() {
        let env = SecretRef::env("DB_PASSWORD").unwrap();
        assert_eq!(env.redacted(), "env:DB_PASSWORD");
        let file = SecretRef::file("/run/secrets/db").unwrap();
        assert_eq!(file.redacted(), "file:***");
    }

    #[test]
    fn env_saneado_normaliza_nombres() {
        assert_eq!(SecretRef::env_saneado("vps-2").as_str(), "env:VPS_2");
        assert_eq!(SecretRef::env_saneado("2fast").as_str(), "env:_2FAST");
        assert_eq!(SecretRef::env_saneado("").as_str(), "env:_");
    }

    #[test]
    fn es_variable_entorno_valida_nombres() {
        assert!(es_variable_entorno("_PRIVADA"));
        assert!(es_variable_entorno("DB_PASSWORD_2"));
        assert!(!es_variable_entorno(""));
        assert!(!es_variable_entorno("2FA"));
        assert!(!es_variable_entorno("CON-GUION"));
    }
}
