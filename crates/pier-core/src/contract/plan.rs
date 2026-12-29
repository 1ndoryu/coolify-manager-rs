/*
 * Plan verificable antes de mutar (PR-007).
 *
 * `pier plan` deriva del manifiesto `pier.toml` una lista determinista de
 * acciones (servidores y sitios) con un `plan_hash` SHA-256 del JSON canonico
 * de las acciones. Sin manifiesto el plan es vacio y valido (cero-config).
 * El plan nunca incluye valores de secretos: solo referencias y conteos.
 */

use ring::digest;
use serde::{Deserialize, Serialize};

use crate::error::CoolifyError;
use crate::manifest::Manifest;

use super::exit::ExitCode;
use super::json::to_json_compact;

/// Version del contrato de plan.
pub const PLAN_VERSION: u32 = 1;

/// Plan completo listo para imprimir o comparar por hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// Version del contrato (`1`).
    pub version: u32,
    /// Tipo de documento (`plan`).
    pub kind: String,
    /// El plan nunca muta: siempre es un dry-run.
    pub dry_run: bool,
    /// Nombre del manifiesto de origen (solo nombre, nunca ruta absoluta).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifest: Option<String>,
    /// Acciones ordenadas por `id`.
    pub actions: Vec<PlanAction>,
    /// Acciones que mutarian estado remoto.
    pub changes: usize,
    /// SHA-256 hex del JSON canonico de `actions`.
    pub plan_hash: String,
}

/// Una accion del plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanAction {
    /// Identificador estable (`site:blog`, `server:principal`).
    pub id: String,
    /// Tipo de accion (`site` o `server`).
    pub kind: String,
    /// Nombre del sitio o servidor.
    pub target: String,
    /// Runtime del sitio (`compose`, `native`, `coolify`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub runtime: Option<String>,
    /// Servidor donde vive el sitio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    /// Dominio principal del sitio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    /// `true` si aplicar la accion cambiaria estado remoto.
    pub mutates: bool,
    /// Descripcion legible y determinista.
    pub description: String,
}

impl Plan {
    /// Plan vacio (cero-config: sin `pier.toml`).
    pub fn empty(manifest: Option<String>) -> Self {
        Self::build(manifest, Vec::new())
    }

    /// Deriva el plan de un manifiesto validado.
    pub fn from_manifest(manifest: &Manifest, manifest_name: &str) -> Self {
        let mut actions = Vec::new();
        for server in &manifest.servers {
            actions.push(PlanAction {
                id: format!("server:{}", server.name),
                kind: "server".to_string(),
                target: server.name.clone(),
                runtime: None,
                server: Some(server.name.clone()),
                domain: None,
                mutates: false,
                description: format!(
                    "inventario {}@{}:{}",
                    server.user, server.host, server.port
                ),
            });
        }
        for site in &manifest.sites {
            actions.push(PlanAction {
                id: format!("site:{}", site.name),
                kind: "site".to_string(),
                target: site.name.clone(),
                runtime: Some(site.runtime.to_string()),
                server: Some(site.server.clone()),
                domain: Some(site.domain.clone()),
                mutates: true,
                description: format!(
                    "aplicar runtime {} en {} para {}",
                    site.runtime, site.server, site.domain
                ),
            });
        }
        actions.sort_by(|a, b| a.id.cmp(&b.id));
        Self::build(Some(manifest_name.to_string()), actions)
    }

    /// Construye un plan a partir de acciones explicitas (ordenadas por `id`).
    ///
    /// Lo usan los motores que no derivan de `pier.toml` (por ejemplo
    /// `pier-compose`, PR-010) pero comparten el contrato de plan verificable.
    pub fn from_actions(manifest: Option<String>, mut actions: Vec<PlanAction>) -> Self {
        actions.sort_by(|a, b| a.id.cmp(&b.id));
        Self::build(manifest, actions)
    }

    fn build(manifest: Option<String>, actions: Vec<PlanAction>) -> Self {
        let changes = actions.iter().filter(|action| action.mutates).count();
        let plan_hash = hash_acciones(&actions);
        Self {
            version: PLAN_VERSION,
            kind: "plan".to_string(),
            dry_run: true,
            manifest,
            actions,
            changes,
            plan_hash,
        }
    }

    /// JSON compacto del plan (una linea).
    pub fn to_json_compact(&self) -> Result<String, CoolifyError> {
        to_json_compact(self)
    }

    /// Codigo semantico: `Ok` sin cambios, `Drift` con cambios pendientes.
    pub fn exit_code(&self) -> ExitCode {
        if self.changes == 0 {
            ExitCode::Ok
        } else {
            ExitCode::Drift
        }
    }
}

fn hash_acciones(actions: &[PlanAction]) -> String {
    let canonico = serde_json::to_string(actions).unwrap_or_else(|_| "[]".to_string());
    sha256_hex(&canonico)
}

/// SHA-256 en hexadecimal minuscula de un texto (compartido con `guard`).
pub(super) fn sha256_hex(texto: &str) -> String {
    let resumen = digest::digest(&digest::SHA256, texto.as_bytes());
    let mut hex = String::with_capacity(resumen.as_ref().len() * 2);
    for byte in resumen.as_ref() {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}
