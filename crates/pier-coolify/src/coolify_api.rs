/*
 * Cliente para la API REST de Coolify v4.
 * Equivale a CoolifyApi.psm1 del PowerShell original.
 */

use pier_core::config::CoolifyConfig;
use pier_core::domain::{ServiceInfo, StackCreationResult};
use pier_core::error::{ApiError, CoolifyError};

use base64::{engine::general_purpose, Engine as _};
use reqwest::Client;
use serde_json::Value;
use std::time::Duration;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub struct CoolifyApiClient {
    client: Client,
    base_url: String,
    token: String,
}


fn mapear_error_red(e: reqwest::Error) -> ApiError {
    if e.is_timeout() {
        ApiError::Timeout { seconds: REQUEST_TIMEOUT.as_secs() }
    } else {
        ApiError::Network(e.to_string())
    }
}

impl CoolifyApiClient {
    pub fn new(config: &CoolifyConfig) -> std::result::Result<Self, CoolifyError> {
        let client = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|e| ApiError::Network(e.to_string()))?;

        Ok(Self {
            client,
            base_url: config.base_url.trim_end_matches('/').to_string(),
            token: config.api_token.clone(),
        })
    }

    async fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
    ) -> std::result::Result<Value, CoolifyError> {
        let url = format!("{}{}", self.base_url, path);

        let mut req = self
            .client
            .request(method, &url)
            .header("Authorization", format!("Bearer {}", self.token))
            .header("Accept", "application/json")
            .header("Content-Type", "application/json");

        if let Some(b) = body {
            req = req.json(b);
        }

        let response = req.send().await.map_err(mapear_error_red)?;

        let status = response.status();
        let body_text = response
            .text()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;

        if !status.is_success() {
            return Err(ApiError::HttpError {
                status: status.as_u16(),
                body: body_text,
            }
            .into());
        }

        if body_text.is_empty() {
            return Ok(Value::Null);
        }

        serde_json::from_str(&body_text)
            .map_err(|e| ApiError::InvalidResponse(e.to_string()).into())
    }

    /// Lista todos los servidores en Coolify.
    pub async fn get_servers(&self) -> std::result::Result<Vec<Value>, CoolifyError> {
        let resp = self
            .request(reqwest::Method::GET, "/api/v1/servers", None)
            .await?;
        Ok(resp.as_array().cloned().unwrap_or_default())
    }

    /// Lista todos los proyectos.
    pub async fn get_projects(&self) -> std::result::Result<Vec<Value>, CoolifyError> {
        let resp = self
            .request(reqwest::Method::GET, "/api/v1/projects", None)
            .await?;
        Ok(resp.as_array().cloned().unwrap_or_default())
    }

    /// Lista todos los servicios (stacks).
    pub async fn get_services(&self) -> std::result::Result<Vec<ServiceInfo>, CoolifyError> {
        let resp = self
            .request(reqwest::Method::GET, "/api/v1/services", None)
            .await?;
        let arr = resp.as_array().cloned().unwrap_or_default();

        let services = arr
            .into_iter()
            .filter_map(|v| {
                Some(ServiceInfo {
                    uuid: v.get("uuid")?.as_str()?.to_string(),
                    name: v.get("name")?.as_str()?.to_string(),
                    status: v
                        .get("status")
                        .and_then(|s| s.as_str())
                        .unwrap_or("unknown")
                        .to_string(),
                    fqdn: v
                        .get("fqdn")
                        .and_then(|s| s.as_str())
                        .map(|s| s.to_string()),
                })
            })
            .collect();

        Ok(services)
    }

    /// Obtiene un servicio por UUID.
    pub async fn get_service(&self, uuid: &str) -> std::result::Result<Value, CoolifyError> {
        let path = format!("/api/v1/services/{uuid}");
        self.request(reqwest::Method::GET, &path, None).await
    }

    /// Crea un nuevo stack (WordPress/MariaDB, Rust, Kamples).
    /// [268A-5] El compose se sanea a ASCII antes de encodear: Coolify hasta
    /// beta.460 valida el decodificado con mb_detect_encoding(..., 'ASCII', true)
    /// y devuelve 422 "should be base64 encoded" (engañoso) ante bytes >127.
    /// [268A-5] `instant_deploy` lo decide el llamador: los stacks que referencian
    /// un Dockerfile EXTERNO en disco (p. ej. Rust con `dockerfile: Dockerfile.rust`)
    /// NO pueden desplegarse en caliente al crearse, porque el Dockerfile aún no
    /// está en /data/coolify/services/{uuid} (lo sube `deploy-service`). Para esos
    /// se crea con instant_deploy=false y luego se ejecuta `deploy-service`.
    pub async fn create_stack(
        &self,
        name: &str,
        server_uuid: &str,
        project_uuid: &str,
        environment_name: &str,
        docker_compose: &str,
        instant_deploy: bool,
    ) -> std::result::Result<StackCreationResult, CoolifyError> {
        let ascii_compose = pier_core::infra::template_engine::to_ascii_safe(docker_compose);
        let compose_b64 = general_purpose::STANDARD.encode(ascii_compose.as_bytes());
        let body = serde_json::json!({
            "name": name,
            "server_uuid": server_uuid,
            "project_uuid": project_uuid,
            "environment_name": environment_name,
            "docker_compose_raw": compose_b64,
            "instant_deploy": instant_deploy,
        });

        let resp = self
            .request(reqwest::Method::POST, "/api/v1/services", Some(&body))
            .await?;

        let uuid = resp
            .get("uuid")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ApiError::InvalidResponse("Respuesta sin uuid".into()))?
            .to_string();

        let result_name = resp
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .to_string();

        Ok(StackCreationResult {
            uuid,
            name: result_name,
        })
    }

    /// Inicia (deploy) un servicio.
    pub async fn start_service(&self, uuid: &str) -> std::result::Result<(), CoolifyError> {
        let path = format!("/api/v1/services/{uuid}/start");
        self.request(reqwest::Method::POST, &path, None).await?;
        Ok(())
    }

    /// Detiene un servicio.
    pub async fn stop_service(&self, uuid: &str) -> std::result::Result<(), CoolifyError> {
        let path = format!("/api/v1/services/{uuid}/stop");
        self.request(reqwest::Method::POST, &path, None).await?;
        Ok(())
    }

    /// Reinicia un servicio.
    pub async fn restart_service(&self, uuid: &str) -> std::result::Result<(), CoolifyError> {
        let path = format!("/api/v1/services/{uuid}/restart");
        self.request(reqwest::Method::POST, &path, None).await?;
        Ok(())
    }

    /// Actualiza el docker-compose de un stack existente.
    /// [268A-5] Mismo saneo ASCII que create_stack (ver comentario allí).
    pub async fn update_stack_compose(
        &self,
        uuid: &str,
        docker_compose: &str,
    ) -> std::result::Result<(), CoolifyError> {
        let ascii_compose = pier_core::infra::template_engine::to_ascii_safe(docker_compose);
        let compose_b64 = general_purpose::STANDARD.encode(ascii_compose.as_bytes());
        let body = serde_json::json!({
            "docker_compose_raw": compose_b64,
        });
        let path = format!("/api/v1/services/{uuid}");
        self.request(reqwest::Method::PATCH, &path, Some(&body))
            .await?;
        tracing::info!("Docker-compose actualizado para stack {uuid}");
        Ok(())
    }

    /* [B4-5] Ruta y cuerpo del endpoint oficial de deploy.
     * La referencia de Coolify NO tiene `POST /api/v1/services/{uuid}/deploy`
     * (esa ruta devolvía 404 `{"message":"Not found."}` y hacía fallar el
     * último recurso del rollback); el deploy es `POST /api/v1/deploy` con
     * `uuid` en query o cuerpo JSON (+ `force` opcional). Verificado contra
     * https://coolify.io/docs/api/endpoints/deployments/deploy-by-tag-or-uuid
     * (respuesta `{"deployments":[{"message","resource_uuid","deployment_uuid"}]}`). */
    pub(crate) const DEPLOY_PATH: &'static str = "/api/v1/deploy";

    pub(crate) fn deploy_stack_body(uuid: &str) -> Value {
        serde_json::json!({ "uuid": uuid })
    }

    /// Dispara un deploy completo via Coolify API (git pull + rebuild + swap).
    /// Usado como último recurso en rollback cuando docker compose up local falla.
    pub async fn deploy_stack(&self, uuid: &str) -> std::result::Result<(), CoolifyError> {
        let body = Self::deploy_stack_body(uuid);
        let resp = self
            .request(reqwest::Method::POST, Self::DEPLOY_PATH, Some(&body))
            .await?;
        tracing::info!(
            "Deploy disparado via Coolify API para stack {uuid}: {}",
            resp.get("deployments")
                .map(std::string::ToString::to_string)
                .unwrap_or_else(|| resp.to_string())
        );
        Ok(())
    }

    /// Elimina un stack via Coolify API (capacidad usada por `delete-site`).
    /// [119A-2] Banderas conservadoras fijadas por diseño, verificadas contra
    /// la referencia oficial (DELETE /api/v1/services/{uuid}):
    /// - delete_configurations=true, delete_volumes=true: no deja basura del stack.
    /// - docker_cleanup=false: jamás un prune global (podría purgar layers de otros sitios).
    /// - delete_connected_networks=false: jamás toca redes compartidas (p. ej. `coolify`,
    ///   que usa Traefik para todos los sitios). La red propia del stack se elimina
    ///   vía `docker compose down` en el host, acotada a su service_dir.
    pub async fn delete_stack(&self, uuid: &str) -> std::result::Result<(), CoolifyError> {
        let path = format!(
            "/api/v1/services/{uuid}?delete_configurations=true&delete_volumes=true&docker_cleanup=false&delete_connected_networks=false"
        );
        self.request(reqwest::Method::DELETE, &path, None).await?;
        tracing::info!(
            "Stack {uuid} eliminado via Coolify API (redes compartidas y prune global excluidos)"
        );
        Ok(())
    }

    /// Prueba la conexion a la API.
    pub async fn test_connection(&self) -> std::result::Result<bool, CoolifyError> {
        match self.get_servers().await {
            Ok(_) => Ok(true),
            Err(e) => {
                tracing::warn!("Test de conexion API fallo: {e}");
                Ok(false)
            }
        }
    }

    /// Obtiene las variables de entorno de un servicio.
    pub async fn get_service_envs(
        &self,
        uuid: &str,
    ) -> std::result::Result<Vec<serde_json::Value>, CoolifyError> {
        let path = format!("/api/v1/services/{uuid}/envs");
        let resp = self.request(reqwest::Method::GET, &path, None).await?;
        Ok(resp.as_array().cloned().unwrap_or_default())
    }

    /// Actualiza o crea variables de entorno de un servicio.
    pub async fn push_service_envs(
        &self,
        uuid: &str,
        envs: &[(String, String)],
    ) -> std::result::Result<(), CoolifyError> {
        let path = format!("/api/v1/services/{uuid}/envs");
        for (k, v) in envs {
            self.upsert_env(&path, k, v).await?;
        }
        tracing::info!("Variables de entorno actualizadas para stack {uuid}");
        Ok(())
    }

    async fn upsert_env(
        &self,
        path: &str,
        k: &str,
        v: &str,
    ) -> std::result::Result<(), CoolifyError> {
        let body = serde_json::json!({
            "key": k,
            "value": v,
        });
        match self.request(reqwest::Method::POST, path, Some(&body)).await {
            Ok(_) => tracing::debug!("Env var {} create success", k),
            Err(CoolifyError::Api(ApiError::HttpError { status: 409, .. })) => {
                self.request(reqwest::Method::PATCH, path, Some(&body)).await?;
                tracing::debug!("Env var {} update success", k);
            }
            Err(e) => return Err(e),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let config = CoolifyConfig {
            base_url: "http://localhost:8000".into(),
            api_token: "test-token".into(),
            server_uuid: "srv-1".into(),
            project_uuid: "proj-1".into(),
            environment_name: "production".into(),
        };

        let client = CoolifyApiClient::new(&config);
        assert!(client.is_ok());
    }

    #[test]
    fn test_base_url_trailing_slash_stripped() {
        let config = CoolifyConfig {
            base_url: "http://localhost:8000/".into(),
            api_token: "tok".into(),
            server_uuid: "s".into(),
            project_uuid: "p".into(),
            environment_name: "prod".into(),
        };

        let client = CoolifyApiClient::new(&config).unwrap();
        assert_eq!(client.base_url, "http://localhost:8000");
    }

    /* [B4-5] Regresión: el deploy oficial es POST /api/v1/deploy con uuid en
     * cuerpo; la ruta antigua /services/{uuid}/deploy daba 404 y rompía el
     * último recurso del rollback. */
    #[test]
    fn deploy_usa_endpoint_oficial() {
        assert_eq!(CoolifyApiClient::DEPLOY_PATH, "/api/v1/deploy");
        let body = CoolifyApiClient::deploy_stack_body("abc-123");
        assert_eq!(body.get("uuid").and_then(|v| v.as_str()), Some("abc-123"));
        assert!(body.get("force").is_none());
    }
}
