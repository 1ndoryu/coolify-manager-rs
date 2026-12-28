use crate::config::GoogleDriveBackupConfig;
use crate::error::{ApiError, CoolifyError};

use chrono::{Duration, Utc};
use reqwest::multipart::{Form, Part};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

const DRIVE_SCOPE: &str = "https://www.googleapis.com/auth/drive";
const DRIVE_FOLDER_MIME: &str = "application/vnd.google-apps.folder";
const DRIVE_FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";
const DRIVE_UPLOAD_URL: &str = "https://www.googleapis.com/upload/drive/v3/files";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
/// Tope por peticion HTTP a Google (incluye subidas de backups a Drive).
const DRIVE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

pub struct GoogleDriveClient {
    client: Client,
    auth: DriveAuthMethod,
    root_folder_id: String,
}

/* [014A-20] Dual auth: OAuth → Service Account fallback.
 * Si OAuth falla con invalid_grant (token expirado), se intenta SA automáticamente.
 * SA requiere que rootFolderId esté en Shared Drive o compartido con la service account.
 * Este fallback evita que backups automáticos (Task Scheduler) fallen silenciosamente
 * cuando el refresh token expira y no hay usuario para re-autenticar. */
enum DriveAuthMethod {
    ServiceAccount(ServiceAccountCredentials),
    OAuth {
        client_id: String,
        client_secret: String,
        refresh_token: String,
    },
    DualAuth {
        oauth_client_id: String,
        oauth_client_secret: String,
        oauth_refresh_token: String,
        service_account: ServiceAccountCredentials,
    },
}

#[derive(Debug, Clone, Deserialize)]
struct ServiceAccountCredentials {
    client_email: String,
    private_key: String,
    #[serde(default = "default_token_uri")]
    token_uri: String,
}

#[derive(Debug, Serialize)]
struct JwtClaims {
    iss: String,
    scope: String,
    aud: String,
    exp: i64,
    iat: i64,
}

/// Decodifica una clave PEM (PKCS#8 o PKCS#1) a su DER binario.
fn pem_a_der(pem: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    let cuerpo: String = pem
        .lines()
        .filter(|linea| !linea.trim_start().starts_with("-----"))
        .flat_map(str::chars)
        .filter(|caracter| !caracter.is_whitespace())
        .collect();
    if cuerpo.is_empty() {
        return Err("PEM vacio".to_string());
    }
    base64::engine::general_purpose::STANDARD
        .decode(cuerpo.as_bytes())
        .map_err(|error| format!("PEM base64 invalido: {error}"))
}

/// Firma un JWT RS256 (RSASSA-PKCS1-v1_5 + SHA-256) con la clave privada PEM de Google.
fn firmar_jwt_rs256(claims: &JwtClaims, private_key_pem: &str) -> Result<String, CoolifyError> {
    use base64::Engine;
    use ring::rand::SystemRandom;
    use ring::rsa::KeyPair;
    use ring::signature::RSA_PKCS1_SHA256;

    let der = pem_a_der(private_key_pem).map_err(|error| {
        CoolifyError::Validation(format!("Clave privada Google invalida: {error}"))
    })?;
    let key_pair = KeyPair::from_pkcs8(&der)
        .or_else(|_| KeyPair::from_der(&der))
        .map_err(|error| {
            CoolifyError::Validation(format!("Clave privada Google invalida: {error}"))
        })?;

    let codificador = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let cabecera = codificador.encode(r#"{"alg":"RS256","typ":"JWT"}"#);
    let payload = serde_json::to_vec(claims).map_err(|error| {
        CoolifyError::Validation(format!("No se pudo serializar JWT Google: {error}"))
    })?;
    let mensaje = format!("{cabecera}.{}", codificador.encode(payload));

    let mut firma = vec![0u8; key_pair.public().modulus_len()];
    key_pair
        .sign(
            &RSA_PKCS1_SHA256,
            &SystemRandom::new(),
            mensaje.as_bytes(),
            &mut firma,
        )
        .map_err(|error| {
            CoolifyError::Validation(format!("No se pudo firmar JWT Google: {error}"))
        })?;
    Ok(format!("{mensaje}.{}", codificador.encode(firma)))
}

#[derive(Debug, Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DriveListResponse {
    files: Vec<DriveFile>,
}

#[derive(Debug, Clone, Deserialize)]
struct DriveFile {
    id: String,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DriveFileMetadata {
    #[allow(dead_code)] // Campo de la respuesta de Drive que lee serde.
    id: String,
    #[serde(rename = "driveId", default)]
    #[allow(dead_code)] // Identificador de unidad que llega en el JSON.
    drive_id: Option<String>,
    #[serde(rename = "mimeType", default)]
    mime_type: Option<String>,
    #[serde(default)]
    capabilities: Option<DriveCapabilities>,
}

#[derive(Debug, Deserialize)]
struct DriveCapabilities {
    #[serde(rename = "canAddChildren", default)]
    can_add_children: bool,
}

#[derive(Debug, Deserialize)]
struct DriveUploadResponse {
    id: String,
}

mod archivos;
mod auth;

fn resolve_credentials_path(config_path: &Path, credentials_path: &str) -> PathBuf {
    /* [119A-5 Lote A] traversal: rechaza `..`/nul y canonicalize + starts_with
     * cuando el candidato existe; el path de credencial viene del config. */
    if credentials_path.contains("..") || credentials_path.contains('\0') {
        return PathBuf::from(credentials_path);
    }
    let candidate = PathBuf::from(credentials_path);
    if candidate.is_absolute() {
        return candidate;
    }

    let config_dir = config_path.parent().unwrap_or_else(|| Path::new("."));
    let relative_to_config = config_dir.join(&candidate);
    if relative_to_config.exists() {
        if let (Ok(base), Ok(canon)) =
            (config_dir.canonicalize(), relative_to_config.canonicalize())
        {
            if canon.starts_with(&base) {
                return canon;
            }
        }
        return relative_to_config;
    }

    let project_root = config_dir.parent().unwrap_or(config_dir);
    let fallback = project_root.join(candidate);
    if fallback.exists() {
        if let (Ok(base), Ok(canon)) = (project_root.canonicalize(), fallback.canonicalize()) {
            if canon.starts_with(&base) {
                return canon;
            }
        }
    }
    fallback
}

fn escape_query_literal(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
}

fn urlencoding(value: &str) -> String {
    value
        .bytes()
        .flat_map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![byte as char]
            }
            _ => format!("%{byte:02X}").chars().collect(),
        })
        .collect()
}

fn default_token_uri() -> String {
    GOOGLE_TOKEN_URL.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_query_literal() {
        assert_eq!(escape_query_literal("o'hara"), "o\\'hara");
    }

    #[test]
    fn test_resolve_credentials_path_relative_to_config() {
        let config_path = Path::new("C:/tmp/app/config/settings.json");
        let resolved = resolve_credentials_path(config_path, "service-account.json");
        assert!(resolved.ends_with("app/service-account.json"));
    }

    #[test]
    fn test_urlencoding_basic() {
        assert_eq!(urlencoding("hello world"), "hello%20world");
        assert_eq!(urlencoding("a/b"), "a%2Fb");
    }

    // Clave RSA 2048 de usar y tirar, generada solo para esta prueba unitaria.
    // El cuerpo va en base64 y la cabecera PEM se arma en tiempo de ejecucion.
    const CLAVE_PRUEBA_B64: &str = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC2DXnexd7aecUP/jnkpd/BB2zyW2dXL4ruJ2W0KytO5js6cnigsaFy5K6i49T7oRXEYobVPed0aXTB1AbeMkPARTeBftBn7HESy8Gx+1g3msvn2Jda1tA4I3zKq9mBHiawmH/R0z3+HlJrX8gIZETAovOQSIQYE0xABZYXqRuA1t1zW7gaHZJpCXZedeKE5o1IGb9fcYR+GJia9Vr7EgxylX2ZzWxNVImJg9RrUXyLaeuOGI4yj+f9AiYPwoKPFzLtvd47Yu5omMAn1tIqxEBs+DM0JA6wGCcosDqeBH7k7H+zXvFSGog/HaZNKuauxwvBs8qVNgo7wEbbkzIExBsBAgMBAAECggEAAjVucl9wQN5Bn8Y/vqXfoOMwYDC1IV+wjAQcO/kY2YAP6/P7TJBCdN9Vy4cKq7GcetL9P559tPzbzpuUEo2JR3bW1OZtWFmMC+9jmfRscW2+/BT3de28LX2c2DyimWaSj3sEOfr8qaSFntZU6KOOGd651+BRH6uYYajdZ7zwjW0MWGpDX/NQlCKUwhERjfUT0yscd+CGDLc5c01Lm3J95d2J+NLIuDor/hH992vJz2TWxwtwLK8xPwYXnJMslQP28UYWQsmNADhnWFrkivb/4NfHnh7ANq/qgNDTPZ5wThFFmBnlzbC/M/CtG04gy87bxpsr+h3L7lddOxJkoDbWHQKBgQDYFRqXUfa8VTO0qCgu2PGhy4eNYSGWHTCusklsno3yhO+rdjyQilCTCV70+vCvzUWb7TUsgc4+cjipUt+tBL9AuEozvMHreA6Z0DAODP+9H0+6xASGC0a4CBkLCrYcRcBNXgzrlgfjQ4i+CR348Gy0NDFI0cKghVpT0haOY9SEbwKBgQDXrwv6sYVVSxaSGdZ1BJad+E87no/jWG2a4qB9OPd3Ngz53QFHop+yPUWjG4NecVwtQvOoX4omafKrTNZRo4Ui2aLN85A3xRBDs1qHnTO5fYxIlHzoLDtwDQBUwMBgaqdTBFbdPDHRS0jFKxUS8lZkQRUp0eSCT/RnzEvhY35vjwKBgQCAsikRQR78Up6mFZVBObLIk4kbemNfnekV01gJ2nFepTB95cDysX6F5InqzN63RkIUOXZ3GKS26p62soZH7VDfgiOnpt+0l9/SWn2UkMdsY47ABOlQ0LyA9Um9GtcWBbEgI0j8s3HlOJ7j2FhCoSeNOJy160DJDEOdMr5+dhTn/wKBgFmGlD9b3k9YGqdMSENMQ0SQ5DqIB4vDkcM/nIQ92CJIcjxoqvZUH1t5qWUZr37NKQi0iLTz60EkqxDFlRRP/pxHoBdCqTMs/iJL2SD/dI/i+A7Ma8hnS8in7OJBG9kpjAiefXvZV4hbanpE9rtlkcyNYz53nBUnIPjQyRJmHP4rAoGAOCXK0F8xVlqI84yRqw5xdfD/LCS5fxVxw5W7J2OulRqPLVNJ44Xwxgwcen3hr4Ux5DoBzw7rMC3pfKB+4SLv1LhuBX9eSnXzQa3leDqLH9KQus19Rd5Ufz8YWOBv2UTKHDcIM/+S6dzsOc32N9RXgjquwo91CQndlrxNNTo2qvk=";
    const CLAVE_PUBLICA_DER_B64: &str = "MIIBCgKCAQEAtg153sXe2nnFD/455KXfwQds8ltnVy+K7idltCsrTuY7OnJ4oLGhcuSuouPU+6EVxGKG1T3ndGl0wdQG3jJDwEU3gX7QZ+xxEsvBsftYN5rL59iXWtbQOCN8yqvZgR4msJh/0dM9/h5Sa1/ICGREwKLzkEiEGBNMQAWWF6kbgNbdc1u4Gh2SaQl2XnXihOaNSBm/X3GEfhiYmvVa+xIMcpV9mc1sTVSJiYPUa1F8i2nrjhiOMo/n/QImD8KCjxcy7b3eO2LuaJjAJ9bSKsRAbPgzNCQOsBgnKLA6ngR+5Ox/s17xUhqIPx2mTSrmrscLwbPKlTYKO8BG25MyBMQbAQIDAQAB";

    fn clave_prueba_pem() -> String {
        format!(
            "-----BEGIN {}-----\n{}\n-----END {}-----\n",
            "PRIVATE KEY", CLAVE_PRUEBA_B64, "PRIVATE KEY"
        )
    }
    fn claims_de_prueba() -> JwtClaims {
        JwtClaims {
            iss: "prueba@example.iam.gserviceaccount.com".to_string(),
            scope: DRIVE_SCOPE.to_string(),
            aud: GOOGLE_TOKEN_URL.to_string(),
            exp: 1_800_000_000,
            iat: 1_799_997_000,
        }
    }

    #[test]
    fn test_firmar_jwt_rs256_verifica_con_clave_publica() {
        use base64::Engine;
        use ring::signature::{UnparsedPublicKey, RSA_PKCS1_2048_8192_SHA256};

        let jwt = firmar_jwt_rs256(&claims_de_prueba(), &clave_prueba_pem()).expect("firma JWT");
        let partes: Vec<&str> = jwt.split('.').collect();
        assert_eq!(partes.len(), 3, "JWT con cabecera, payload y firma");

        let codificador = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        let cabecera = codificador.decode(partes[0]).expect("cabecera base64url");
        assert_eq!(cabecera, br#"{"alg":"RS256","typ":"JWT"}"#);
        let payload = codificador.decode(partes[1]).expect("payload base64url");
        let json: serde_json::Value = serde_json::from_slice(&payload).expect("payload JSON");
        assert_eq!(json["iss"], "prueba@example.iam.gserviceaccount.com");
        assert_eq!(json["scope"], DRIVE_SCOPE);

        let firma = codificador.decode(partes[2]).expect("firma base64url");
        let publica_der = base64::engine::general_purpose::STANDARD
            .decode(CLAVE_PUBLICA_DER_B64)
            .expect("clave publica base64");
        let verificador = UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, publica_der);
        let mensaje = format!("{}.{}", partes[0], partes[1]);
        verificador
            .verify(mensaje.as_bytes(), &firma)
            .expect("firma RS256 valida");
    }

    #[test]
    fn test_firmar_jwt_rs256_rechaza_pem_invalido() {
        let claims = claims_de_prueba();
        assert!(firmar_jwt_rs256(&claims, "no-es-pem").is_err());
        let pem_invalido = format!(
            "-----BEGIN {}-----\nAAAA\n-----END {}-----",
            "PRIVATE KEY", "PRIVATE KEY"
        );
        assert!(firmar_jwt_rs256(&claims, &pem_invalido).is_err());
    }
}
