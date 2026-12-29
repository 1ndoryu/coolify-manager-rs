/*
 * MCP catalogo — clasificacion lectura/mutacion/destructivo, esquemas
 * estrictos y aprobacion de mutaciones planificadas (PR-009).
 *
 * Toda tool `pier_*` se clasifica frente a la mutacion remota:
 *   - read: corre directo, sin aprobacion.
 *   - mutate: exige `yes: true` o `plan_hash`; con `dry_run: true` devuelve
 *     un plan compacto con `plan_hash` sin tocar nada.
 *   - destructive: igual que mutate y ademas `confirm` igual al site_name.
 * La huella del plan es SHA-256 del JSON canonico de [tool, args normalizados]
 * (sin yes/plan_hash/dry_run/confirm), asi que el hash del dry-run aplica.
 */

use pier_core::contract::{exigir_aprobacion, exigir_confirmacion, hash_plan, Aprobacion};
use pier_core::error::CoolifyError;
use serde_json::{Map, Value};

/// Clase de una tool frente a la mutacion de estado remoto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    /// No muta estado remoto.
    Lectura,
    /// Muta estado remoto: exige `yes` o `plan_hash`.
    Mutacion,
    /// Muta y puede sobrescribir datos: exige ademas `confirm` tipado.
    Destructivo,
}

impl Clase {
    /// Etiqueta estable para el recurso de auditoria.
    pub fn as_str(self) -> &'static str {
        match self {
            Clase::Lectura => "read",
            Clase::Mutacion => "mutate",
            Clase::Destructivo => "destructive",
        }
    }
}

/// Tools que nunca mutan (clase fija de lectura).
const SOLO_LECTURA: [&str; 6] = [
    "pier_list_sites",
    "pier_export_db",
    "pier_db_compare",
    "pier_audit_vps",
    "pier_view_logs",
    "pier_git_status",
];

/// Tools destructivas (pueden sobrescribir datos): exigen `confirm` tipado.
const DESTRUCTIVAS: [&str; 4] = [
    "pier_import_db",
    "pier_restore_backup",
    "pier_migrate",
    "pier_failover",
];

/// True si la tool es siempre de lectura.
pub fn es_solo_lectura(name: &str) -> bool {
    SOLO_LECTURA.contains(&name)
}

/// True si la tool es destructiva (confirmacion tipada).
pub fn es_destructiva(name: &str) -> bool {
    DESTRUCTIVAS.contains(&name)
}

/// Clase efectiva segun la tool y sus argumentos (algunas dependen de flags).
pub fn clase(name: &str, args: &Value) -> Clase {
    if es_solo_lectura(name) {
        return Clase::Lectura;
    }
    if es_destructiva(name) {
        return Clase::Destructivo;
    }
    let flag = |k: &str| args.get(k).and_then(Value::as_bool).unwrap_or(false);
    match name {
        "pier_health" if !flag("repair") => Clase::Lectura,
        "pier_wp_security" if args.get("user").and_then(Value::as_str).is_none() => Clase::Lectura,
        "pier_debug" if !flag("enable") && !flag("disable") => Clase::Lectura,
        "pier_cache" if args.get("action").and_then(Value::as_str) == Some("status") => {
            Clase::Lectura
        }
        "pier_backup" if flag("list") => Clase::Lectura,
        _ => Clase::Mutacion,
    }
}

/// Propiedades de guardrail que se inyectan al esquema de cada tool mutable.
pub fn props_guardrail(name: &str) -> Option<Map<String, Value>> {
    if es_solo_lectura(name) {
        return None;
    }
    let mut props = Map::new();
    props.insert(
        "dry_run".to_string(),
        serde_json::json!({
            "type": "boolean",
            "description": "Plan en seco: devuelve plan_hash sin ejecutar",
            "default": false
        }),
    );
    props.insert(
        "yes".to_string(),
        serde_json::json!({
            "type": "boolean",
            "description": "Aprueba la mutacion sin plan_hash",
            "default": false
        }),
    );
    props.insert(
        "plan_hash".to_string(),
        serde_json::json!({
            "type": "string",
            "description": "Hash del plan devuelto por dry_run"
        }),
    );
    if es_destructiva(name) {
        props.insert(
            "confirm".to_string(),
            serde_json::json!({
                "type": "string",
                "description": "Confirmacion tipada: site_name exacto"
            }),
        );
    }
    Some(props)
}

/// Definicion de wire de una tool con esquema estricto (`additionalProperties: false`).
pub fn tool_def(name: &str, description: &str, mut input_schema: Value) -> Value {
    if let Some(obj) = input_schema.as_object_mut() {
        obj.insert("additionalProperties".to_string(), Value::Bool(false));
    }
    inyectar_guardrail(&mut input_schema, name);
    serde_json::json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema
    })
}

/* Inyecta dry_run/yes/plan_hash (y confirm en destructivas) al esquema. */
fn inyectar_guardrail(schema: &mut Value, name: &str) {
    let Some(extra) = props_guardrail(name) else {
        return;
    };
    let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) else {
        return;
    };
    for (clave, valor) in extra {
        props.insert(clave, valor);
    }
}

/// Argumentos normalizados para la huella: sin flags de guardrail.
pub fn normalizar_args(args: &Value) -> Value {
    let mut salida = Map::new();
    if let Some(obj) = args.as_object() {
        for (clave, valor) in obj {
            if matches!(clave.as_str(), "yes" | "plan_hash" | "dry_run" | "confirm") {
                continue;
            }
            salida.insert(clave.clone(), valor.clone());
        }
    }
    Value::Object(salida)
}

/// Huella del plan: SHA-256 de [tool, JSON canonico de args normalizados].
pub fn huella(name: &str, args: &Value) -> String {
    let canonico = serde_json::to_string(&normalizar_args(args)).unwrap_or_else(|_| "{}".to_string());
    hash_plan(&[name.to_string(), canonico])
}

/// Decision del guardrail antes de ejecutar una tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Ejecutar el handler.
    Ejecutar,
    /// Devolver el plan con su hash sin ejecutar.
    Plan { plan_hash: String },
}

/// Aplica el guardrail: lectura pasa; mutacion/destructivo exige aprobacion
/// o devuelve el plan si `dry_run` es true.
pub fn verificar(name: &str, args: &Value) -> Result<Decision, CoolifyError> {
    let clase = clase(name, args);
    if clase == Clase::Lectura {
        return Ok(Decision::Ejecutar);
    }
    let huella = huella(name, args);
    if args.get("dry_run").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(Decision::Plan { plan_hash: huella });
    }
    let aprobacion = Aprobacion::nueva(
        args.get("yes").and_then(Value::as_bool).unwrap_or(false),
        args.get("plan_hash").and_then(Value::as_str).map(str::to_string),
    );
    exigir_aprobacion(name, &huella, &aprobacion)?;
    if clase == Clase::Destructivo {
        let objetivo = args.get("site_name").and_then(Value::as_str).unwrap_or("");
        exigir_confirmacion(name, objetivo, args.get("confirm").and_then(Value::as_str))?;
    }
    Ok(Decision::Ejecutar)
}

/// Plan compacto de una mutacion en seco.
pub fn plan_json(name: &str, args: &Value, plan_hash: &str) -> String {
    serde_json::json!({
        "ok": true,
        "tool": name,
        "dry_run": true,
        "plan_hash": plan_hash,
        "args": normalizar_args(args),
    })
    .to_string()
}

/// Sobre compacto de exito con mensaje.
pub fn ok(tool: &str, message: &str) -> String {
    serde_json::json!({ "ok": true, "tool": tool, "message": message }).to_string()
}

/// Sobre compacto de exito con datos estructurados.
pub fn ok_data(tool: &str, data: Value) -> String {
    serde_json::json!({ "ok": true, "tool": tool, "data": data }).to_string()
}

/// Valida `args` contra el `inputSchema` de la tool: objeto, sin claves
/// desconocidas, requeridos presentes, tipos y enums exactos.
pub fn validar_args(name: &str, args: &Value, schema: &Value) -> Result<(), CoolifyError> {
    let Some(objeto) = args.as_object() else {
        return Err(CoolifyError::Validation(format!(
            "argumentos de '{name}' deben ser un objeto JSON"
        )));
    };
    let Some(props) = schema.get("properties").and_then(Value::as_object) else {
        return Err(CoolifyError::Internal(format!(
            "schema de '{name}' sin properties"
        )));
    };
    for (clave, valor) in objeto {
        let Some(prop) = props.get(clave) else {
            return Err(CoolifyError::Validation(format!(
                "parametro desconocido '{clave}' para '{name}'"
            )));
        };
        validar_tipo(name, clave, valor, prop)?;
    }
    if let Some(req) = schema.get("required").and_then(Value::as_array) {
        for r in req {
            let clave = r.as_str().unwrap_or("");
            let ausente = !objeto.contains_key(clave) || objeto.get(clave).is_some_and(Value::is_null);
            if ausente {
                return Err(CoolifyError::Validation(format!(
                    "parametro requerido: '{clave}'"
                )));
            }
        }
    }
    Ok(())
}

/* Tipo y enum de un parametro; null solo se admite en opcionales. */
fn validar_tipo(name: &str, clave: &str, valor: &Value, prop: &Value) -> Result<(), CoolifyError> {
    if valor.is_null() {
        return Ok(());
    }
    let tipo = prop.get("type").and_then(Value::as_str).unwrap_or("");
    let coincide = match tipo {
        "string" => valor.is_string(),
        "boolean" => valor.is_boolean(),
        "integer" => valor.is_i64() || valor.is_u64(),
        "number" => valor.is_number(),
        "object" => valor.is_object(),
        "array" => valor.is_array(),
        _ => true,
    };
    if !coincide {
        return Err(CoolifyError::Validation(format!(
            "parametro '{clave}' de '{name}' debe ser {tipo}"
        )));
    }
    if let Some(permitidos) = prop.get("enum").and_then(Value::as_array) {
        if !permitidos.iter().any(|v| v == valor) {
            return Err(CoolifyError::Validation(format!(
                "parametro '{clave}' de '{name}' fuera de enum"
            )));
        }
    }
    Ok(())
}

/// Resumen del catalogo para el recurso de auditoria (`pier://audit`).
pub fn resumen_catalogo() -> Value {
    let tools = crate::tools::list_tools();
    let mut lista = Vec::new();
    let (mut read, mut mutate, mut destructive) = (0usize, 0usize, 0usize);
    for tool in &tools {
        let name = tool.get("name").and_then(Value::as_str).unwrap_or("");
        let clase = if es_solo_lectura(name) {
            Clase::Lectura
        } else if es_destructiva(name) {
            Clase::Destructivo
        } else {
            Clase::Mutacion
        };
        match clase {
            Clase::Lectura => read += 1,
            Clase::Mutacion => mutate += 1,
            Clase::Destructivo => destructive += 1,
        }
        lista.push(serde_json::json!({ "name": name, "class": clase.as_str() }));
    }
    serde_json::json!({
        "tools": lista,
        "counts": { "read": read, "mutate": mutate, "destructive": destructive }
    })
}

#[cfg(test)]
mod tests {
    use super::{
        clase, huella, normalizar_args, plan_json, resumen_catalogo, validar_args, verificar, Clase,
        Decision,
    };
    use pier_core::error::CoolifyError;
    use serde_json::json;

    fn schema() -> serde_json::Value {
        json!({
            "type": "object",
            "required": ["site_name"],
            "additionalProperties": false,
            "properties": {
                "site_name": { "type": "string" },
                "lines": { "type": "integer" },
                "action": { "type": "string", "enum": ["status", "enable"] },
                "yes": { "type": "boolean" }
            }
        })
    }

    #[test]
    fn clasifica_lectura_mutacion_y_destructivo() {
        assert_eq!(clase("pier_list_sites", &json!({})), Clase::Lectura);
        assert_eq!(clase("pier_restart", &json!({"site_name": "blog"})), Clase::Mutacion);
        assert_eq!(clase("pier_health", &json!({"site_name": "blog"})), Clase::Lectura);
        assert_eq!(clase("pier_health", &json!({"site_name": "blog", "repair": true})), Clase::Mutacion);
        assert_eq!(clase("pier_cache", &json!({"action": "status"})), Clase::Lectura);
        assert_eq!(clase("pier_cache", &json!({"action": "enable"})), Clase::Mutacion);
        assert_eq!(clase("pier_backup", &json!({"site_name": "blog", "list": true})), Clase::Lectura);
        assert_eq!(clase("pier_restore_backup", &json!({"site_name": "blog"})), Clase::Destructivo);
        assert_eq!(clase("pier_migrate", &json!({"site_name": "blog"})), Clase::Destructivo);
    }

    #[test]
    fn validacion_estricta_rechaza_desconocidos_tipos_y_requeridos() {
        let s = schema();
        assert!(validar_args("pier_x", &json!({"site_name": "blog", "lines": 10}), &s).is_ok());
        let desconocido = validar_args("pier_x", &json!({"site_name": "blog", "otro": 1}), &s).unwrap_err();
        assert!(matches!(desconocido, CoolifyError::Validation(_)));
        assert!(validar_args("pier_x", &json!({"lines": 10}), &s).is_err());
        assert!(validar_args("pier_x", &json!({"site_name": 7}), &s).is_err());
        assert!(validar_args("pier_x", &json!({"site_name": "blog", "action": "otra"}), &s).is_err());
        assert!(validar_args("pier_x", &json!(["no", "objeto"]), &s).is_err());
    }

    #[test]
    fn huella_ignora_flags_de_guardrail() {
        let plan = json!({"site_name": "blog", "dry_run": true});
        let real = json!({"site_name": "blog", "yes": true, "confirm": "blog", "plan_hash": "abc"});
        assert_eq!(huella("pier_restart", &plan), huella("pier_restart", &real));
        assert_eq!(normalizar_args(&real), json!({"site_name": "blog"}));
        assert_eq!(huella("pier_restart", &plan).len(), 64);
    }

    #[test]
    fn mutacion_exige_aprobacion_o_plan() {
        let args = json!({"site_name": "blog"});
        let error = verificar("pier_restart", &args).unwrap_err();
        assert!(matches!(error, CoolifyError::Blocked(_)));
        assert_eq!(verificar("pier_restart", &json!({"site_name": "blog", "yes": true})).unwrap(), Decision::Ejecutar);
        let plan = verificar("pier_restart", &json!({"site_name": "blog", "dry_run": true})).unwrap();
        let Decision::Plan { plan_hash } = plan else {
            panic!("se esperaba plan");
        };
        assert_eq!(plan_hash.len(), 64);
        let con_hash = json!({"site_name": "blog", "plan_hash": plan_hash});
        assert_eq!(verificar("pier_restart", &con_hash).unwrap(), Decision::Ejecutar);
        let malo = json!({"site_name": "blog", "plan_hash": "0".repeat(64)});
        assert!(verificar("pier_restart", &malo).is_err());
        let texto = plan_json("pier_restart", &json!({"site_name": "blog", "dry_run": true}), &plan_hash);
        assert!(texto.contains("\"dry_run\":true"));
        assert!(!texto.contains('\n'));
    }

    #[test]
    fn destructivo_exige_confirmacion_tipada() {
        let base = json!({"site_name": "blog", "yes": true});
        assert!(verificar("pier_restore_backup", &base).is_err());
        let malo = json!({"site_name": "blog", "yes": true, "confirm": "otro"});
        assert!(verificar("pier_restore_backup", &malo).is_err());
        let bueno = json!({"site_name": "blog", "yes": true, "confirm": "blog"});
        assert_eq!(verificar("pier_restore_backup", &bueno).unwrap(), Decision::Ejecutar);
        let lectura = verificar("pier_list_sites", &json!({})).unwrap();
        assert_eq!(lectura, Decision::Ejecutar);
    }

    #[test]
    fn resumen_catalogo_cuenta_clases() {
        let resumen = resumen_catalogo();
        let counts = resumen.get("counts").unwrap();
        let total = counts["read"].as_u64().unwrap() + counts["mutate"].as_u64().unwrap() + counts["destructive"].as_u64().unwrap();
        assert_eq!(total, 26);
        assert_eq!(counts["destructive"].as_u64().unwrap(), 4);
    }
}
