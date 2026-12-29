/*
 * Servidor MCP con transporte stdio (JSON-RPC 2.0).
 * Atiende peticiones de VS Code Copilot via stdin/stdout.
 */

use pier_core::error::CoolifyError;
use crate::{resources, tools};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, BufRead, Write};
use std::path::Path;

const MCP_VERSION: &str = "2024-11-05";

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)] // Campo requerido por JSON-RPC; lo lee serde al deserializar.
    jsonrpc: String,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: String,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i32,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
}

impl JsonRpcResponse {
    fn success(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(result),
            error: None,
        }
    }

    fn error(id: Value, code: i32, message: String) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message,
                data: None,
            }),
        }
    }
}

pub async fn run(config_path: &Path) -> std::result::Result<(), CoolifyError> {
    tracing::info!("Servidor MCP iniciado (stdio)");

    let stdin = io::stdin();
    let stdout = io::stdout();
    let config = config_path.to_path_buf();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                tracing::error!("Error leyendo stdin: {e}");
                break;
            }
        };

        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let parseado: std::result::Result<JsonRpcRequest, serde_json::Error> =
            serde_json::from_str(line);
        let Ok(request) = parseado else {
            let detalle = parseado.err().map(|e| e.to_string()).unwrap_or_default();
            let err_response = JsonRpcResponse::error(
                Value::Null,
                -32700,
                format!("Error parseando JSON: {detalle}"),
            );
            if !send_response(&stdout, &err_response) {
                break;
            }
            continue;
        };

        let id = request.id.clone().unwrap_or(Value::Null);
        let response = handle_request(request, &config).await;

        /* Solo responder si tiene id (no es notificacion) */
        if id != Value::Null && !send_response(&stdout, &response) {
            break;
        }
    }

    tracing::info!("Servidor MCP finalizado");
    Ok(())
}

/// Escribe respuesta JSON-RPC a stdout. Retorna false si stdout se cerro.
fn send_response(stdout: &io::Stdout, response: &JsonRpcResponse) -> bool {
    let json = match serde_json::to_string(response) {
        Ok(j) => j,
        Err(e) => {
            tracing::error!("Error serializando respuesta: {e}");
            return true; /* serializacion fallo, pero stdout sigue vivo */
        }
    };

    let mut out = stdout.lock();
    if writeln!(out, "{json}").is_err() || out.flush().is_err() {
        tracing::error!("Error escribiendo a stdout — cliente desconectado");
        return false;
    }
    true
}

async fn handle_request(request: JsonRpcRequest, config_path: &Path) -> JsonRpcResponse {
    let id = request.id.clone().unwrap_or(Value::Null);

    match request.method.as_str() {
        "initialize" => handle_initialize(id),
        "initialized" => JsonRpcResponse::success(id, Value::Null),
        "tools/list" => handle_tools_list(id),
        "tools/call" => handle_tools_call(id, request.params, config_path).await,
        "resources/list" => handle_resources_list(id),
        "resources/read" => handle_resources_read(id, request.params, config_path).await,
        "ping" => JsonRpcResponse::success(id, serde_json::json!({})),
        _ => JsonRpcResponse::error(
            id,
            -32601,
            format!("Metodo no soportado: {}", request.method),
        ),
    }
}

fn handle_initialize(id: Value) -> JsonRpcResponse {
    JsonRpcResponse::success(
        id,
        serde_json::json!({
            "protocolVersion": MCP_VERSION,
            "capabilities": {
                "tools": {},
                "resources": {}
            },
            "serverInfo": {
                "name": "pier",
                "version": env!("CARGO_PKG_VERSION")
            }
        }),
    )
}

fn handle_tools_list(id: Value) -> JsonRpcResponse {
    JsonRpcResponse::success(id, serde_json::json!({ "tools": tools::list_tools() }))
}

async fn handle_tools_call(id: Value, params: Value, config_path: &Path) -> JsonRpcResponse {
    let tool_name = match params.get("name").and_then(|v| v.as_str()) {
        Some(name) => name,
        None => {
            return JsonRpcResponse::error(
                id,
                -32602,
                "Parametro 'name' requerido y debe ser string".to_string(),
            );
        }
    };

    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or(serde_json::json!({}));

    match tools::call_tool(config_path, tool_name, arguments).await {
        Ok(result) => JsonRpcResponse::success(
            id,
            serde_json::json!({
                "content": [{
                    "type": "text",
                    "text": result
                }]
            }),
        ),
        Err(e) => JsonRpcResponse::success(
            id,
            serde_json::json!({
                "content": [{
                    "type": "text",
                    "text": format!("Error: {e}")
                }],
                "isError": true
            }),
        ),
    }
}

fn handle_resources_list(id: Value) -> JsonRpcResponse {
    JsonRpcResponse::success(
        id,
        serde_json::json!({ "resources": resources::list_resources() }),
    )
}

async fn handle_resources_read(id: Value, params: Value, config_path: &Path) -> JsonRpcResponse {
    let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");

    match resources::read_resource(uri, config_path).await {
        Ok(content) => JsonRpcResponse::success(
            id,
            serde_json::json!({
                "contents": [{
                    "uri": uri,
                    "mimeType": "application/json",
                    "text": content
                }]
            }),
        ),
        Err(e) => JsonRpcResponse::error(id, -32002, format!("Error leyendo recurso: {e}")),
    }
}
