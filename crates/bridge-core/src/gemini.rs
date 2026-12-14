use crate::config::BridgeConfig;
use crate::sanitizer::ToolNameCodec;
use crate::translator::normalize_call_id;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

/// Bounded thread-safe cache storing Gemini 3/4 `thoughtSignature` strings keyed by tool call ID.
/// Ensures multi-turn function calling loops with Claude Code / OpenAI clients never fail 400
/// due to stripped opaque thought signatures.
#[derive(Clone, Default)]
pub struct ThoughtSignatureCache {
    inner: Arc<Mutex<SigCacheInner>>,
}

#[derive(Default)]
struct SigCacheInner {
    map: HashMap<String, String>,
    order: VecDeque<String>,
}

impl ThoughtSignatureCache {
    const MAX_ENTRIES: usize = 2048;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&self, call_id: &str, signature: &str) {
        if call_id.is_empty() || signature.is_empty() {
            return;
        }
        let mut g = self.inner.lock().unwrap();
        if !g.map.contains_key(call_id) {
            g.order.push_back(call_id.to_string());
        }
        g.map.insert(call_id.to_string(), signature.to_string());
        while g.order.len() > Self::MAX_ENTRIES {
            if let Some(old) = g.order.pop_front() {
                g.map.remove(&old);
            }
        }
    }

    pub fn get(&self, call_id: &str) -> Option<String> {
        self.inner.lock().unwrap().map.get(call_id).cloned()
    }
}

const GEMINI_DISALLOWED_SCHEMA_KEYS: &[&str] = &[
    "$schema",
    "$id",
    "$ref",
    "$defs",
    "definitions",
    "$comment",
    "additionalProperties",
    "unevaluatedProperties",
    "propertyNames",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "const",
    "default",
    "examples",
    "example",
    "title",
    "defer_loading",
    "cache_control",
    "eager_input_streaming",
    "minLength",
    "maxLength",
    "pattern",
    "minItems",
    "maxItems",
    "uniqueItems",
    "multipleOf",
];

/// Sanitizes arbitrary JSON Schema (draft-07 / 2020-12 / MCP tools) into strict Google Gemini Schema.
pub fn sanitize_gemini_schema(schema: &Value) -> Value {
    match schema {
        Value::Null => json!({ "type": "OBJECT", "properties": {} }),
        Value::Array(items) => Value::Array(items.iter().map(sanitize_gemini_schema).collect()),
        Value::Object(map) => {
            // Handle anyOf / oneOf with null union: pick primary non-null variant + nullable: true
            if let Some(variants) = map
                .get("anyOf")
                .or_else(|| map.get("oneOf"))
                .and_then(Value::as_array)
            {
                let mut nullable = false;
                let mut chosen: Option<&Value> = None;
                for v in variants {
                    if v.get("type").and_then(Value::as_str) == Some("null") {
                        nullable = true;
                    } else if chosen.is_none() {
                        chosen = Some(v);
                    }
                }
                if let Some(primary) = chosen {
                    let mut clean = sanitize_gemini_schema(primary);
                    if let Some(obj) = clean.as_object_mut() {
                        if nullable {
                            obj.insert("nullable".to_string(), Value::Bool(true));
                        }
                        if !obj.contains_key("description") {
                            if let Some(d) = map.get("description") {
                                obj.insert("description".to_string(), d.clone());
                            }
                        }
                    }
                    return clean;
                }
            }

            let mut out = Map::new();
            for (k, v) in map {
                if GEMINI_DISALLOWED_SCHEMA_KEYS.contains(&k.as_str())
                    || k == "anyOf"
                    || k == "oneOf"
                    || k == "allOf"
                    || k == "not"
                {
                    continue;
                }
                if k == "type" {
                    match v {
                        Value::String(s) => {
                            let norm = normalize_gemini_type(s);
                            if norm == "NULL" {
                                out.insert("type".to_string(), Value::String("STRING".to_string()));
                                out.insert("nullable".to_string(), Value::Bool(true));
                            } else {
                                out.insert("type".to_string(), Value::String(norm.to_string()));
                            }
                        }
                        Value::Array(types) => {
                            let mut nullable = false;
                            let mut first_type = "STRING";
                            for t in types {
                                if let Some(ts) = t.as_str() {
                                    if ts.eq_ignore_ascii_case("null") {
                                        nullable = true;
                                    } else {
                                        first_type = normalize_gemini_type(ts);
                                    }
                                }
                            }
                            out.insert("type".to_string(), Value::String(first_type.to_string()));
                            if nullable {
                                out.insert("nullable".to_string(), Value::Bool(true));
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                if k == "format" {
                    if let Some(fmt) = v.as_str() {
                        if matches!(fmt, "enum" | "date-time") {
                            out.insert("format".to_string(), Value::String(fmt.to_string()));
                        }
                    }
                    continue;
                }
                if k == "enum" {
                    if let Value::Array(arr) = v {
                        let str_vals: Vec<Value> = arr
                            .iter()
                            .filter(|x| !x.is_null())
                            .map(|x| match x {
                                Value::String(s) => Value::String(s.clone()),
                                other => Value::String(other.to_string()),
                            })
                            .collect();
                        if !str_vals.is_empty() {
                            out.insert("enum".to_string(), Value::Array(str_vals));
                            out.entry("type".to_string())
                                .or_insert_with(|| Value::String("STRING".to_string()));
                        }
                    }
                    continue;
                }
                if k == "properties" {
                    if let Value::Object(props) = v {
                        let mut clean_props = Map::new();
                        for (pn, pv) in props {
                            clean_props.insert(pn.clone(), sanitize_gemini_schema(pv));
                        }
                        out.insert("properties".to_string(), Value::Object(clean_props));
                    }
                    continue;
                }
                if k == "items" {
                    out.insert("items".to_string(), sanitize_gemini_schema(v));
                    continue;
                }
                if k == "required" {
                    if let Value::Array(req) = v {
                        let clean_req: Vec<Value> = req
                            .iter()
                            .filter_map(|x| x.as_str().map(|s| Value::String(s.to_string())))
                            .collect();
                        if !clean_req.is_empty() {
                            out.insert("required".to_string(), Value::Array(clean_req));
                        }
                    }
                    continue;
                }
                if v.is_object() || v.is_array() {
                    out.insert(k.clone(), sanitize_gemini_schema(v));
                } else {
                    out.insert(k.clone(), v.clone());
                }
            }

            // Ensure object schemas have valid structure and required keys exist in properties
            if !out.contains_key("type") {
                if out.contains_key("properties") {
                    out.insert("type".to_string(), Value::String("OBJECT".to_string()));
                } else if out.contains_key("items") {
                    out.insert("type".to_string(), Value::String("ARRAY".to_string()));
                } else {
                    out.insert("type".to_string(), Value::String("STRING".to_string()));
                }
            }

            if out.get("type").and_then(Value::as_str) == Some("ARRAY") && !out.contains_key("items")
            {
                out.insert("items".to_string(), json!({ "type": "STRING" }));
            }

            if out.get("type").and_then(Value::as_str) == Some("OBJECT") {
                let prop_keys: Vec<String> = out
                    .get("properties")
                    .and_then(Value::as_object)
                    .map(|p| p.keys().cloned().collect())
                    .unwrap_or_default();
                if let Some(Value::Array(req)) = out.get_mut("required") {
                    req.retain(|r| r.as_str().is_some_and(|s| prop_keys.iter().any(|pk| pk == s)));
                    if req.is_empty() {
                        out.remove("required");
                    }
                }
            }

            Value::Object(out)
        }
        other => other.clone(),
    }
}

fn normalize_gemini_type(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "string" => "STRING",
        "number" => "NUMBER",
        "integer" => "INTEGER",
        "boolean" => "BOOLEAN",
        "array" => "ARRAY",
        "object" => "OBJECT",
        "null" => "NULL",
        _ => "STRING",
    }
}

fn extract_system_text(system: Option<&Value>) -> String {
    match system {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|blk| match blk {
                Value::String(s) if !s.trim().is_empty() => Some(s.as_str()),
                Value::Object(obj) => obj
                    .get("text")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n")
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

fn resolve_gemini_thinking_budget(body: &Value, config: &BridgeConfig, has_tools: bool) -> Option<u64> {
    let max_tokens = body.get("max_tokens").and_then(Value::as_u64).unwrap_or(0);
    if !has_tools && max_tokens > 0 && max_tokens <= 512 {
        return Some(1024);
    }

    let thinking_type = body
        .get("thinking")
        .and_then(|t| t.get("type"))
        .and_then(Value::as_str);

    let requested_effort = body
        .get("output_config")
        .and_then(|o| o.get("effort"))
        .and_then(Value::as_str)
        .or_else(|| body.get("reasoning_effort").and_then(Value::as_str));

    if thinking_type == Some("disabled") && requested_effort.is_none() {
        return Some(0);
    }

    if thinking_type == Some("enabled") {
        if let Some(budget) = body
            .get("thinking")
            .and_then(|t| t.get("budget_tokens"))
            .and_then(Value::as_u64)
        {
            return Some(budget.min(32768));
        }
    }

    let eff = requested_effort
        .unwrap_or(&config.default_reasoning_effort)
        .trim()
        .to_ascii_lowercase();
    match eff.as_str() {
        "none" | "off" => Some(0),
        "minimal" => Some(1024),
        "low" => Some(2048),
        "medium" => Some(8192),
        "high" => Some(16384),
        "xhigh" | "max" => Some(24576),
        _ => Some(8192),
    }
}

pub struct ConvertedGeminiRequest {
    pub payload: Value,
    pub upstream_model: String,
    pub requested_model: String,
    pub tool_codec: ToolNameCodec,
    pub is_heavy_request: bool,
}

pub fn convert_anthropic_to_gemini(
    body: &Value,
    upstream_model: &str,
    config: &BridgeConfig,
    sig_cache: Option<&ThoughtSignatureCache>,
) -> ConvertedGeminiRequest {
    let mut tool_codec = ToolNameCodec::default();
    let requested_model = body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or(upstream_model)
        .to_string();

    let system_text = extract_system_text(body.get("system"));

    // Build functionDeclarations
    let mut fn_decls = Vec::new();
    let mut has_web_search = false;
    if let Some(raw_tools) = body.get("tools").and_then(Value::as_array) {
        for tool in raw_tools {
            let Some(t_obj) = tool.as_object() else {
                continue;
            };
            let is_web_search = t_obj
                .get("type")
                .and_then(Value::as_str)
                .is_some_and(|s| s.starts_with("web_search"))
                || (t_obj.get("name").and_then(Value::as_str) == Some("web_search")
                    && !t_obj.contains_key("input_schema"));
            if is_web_search {
                has_web_search = true;
                continue;
            }
            let Some(name) = t_obj.get("name").and_then(Value::as_str) else {
                continue;
            };
            let wire_name = tool_codec.to_wire_name(name);
            let desc = t_obj
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("");
            let params = sanitize_gemini_schema(t_obj.get("input_schema").unwrap_or(&Value::Null));
            let mut decl = json!({
                "name": wire_name,
                "description": desc,
            });
            // Gemini rejects empty object parameters with no properties on some models; only attach if properties non-empty
            if params
                .get("properties")
                .and_then(Value::as_object)
                .is_some_and(|p| !p.is_empty())
            {
                decl["parameters"] = params;
            }
            fn_decls.push(decl);
        }
    }

    // Track tool_use_id -> wire_name so functionResponse always carries the exact matching name
    let mut call_id_to_name: HashMap<String, String> = HashMap::new();
    if let Some(Value::Array(msgs)) = body.get("messages") {
        for msg in msgs {
            if let Some(Value::Array(blks)) = msg.get("content") {
                for blk in blks {
                    if blk.get("type").and_then(Value::as_str) == Some("tool_use") {
                        let id = normalize_call_id(blk.get("id").and_then(Value::as_str));
                        let name = blk.get("name").and_then(Value::as_str).unwrap_or("tool");
                        let wire = tool_codec.to_wire_name(name);
                        call_id_to_name.insert(id, wire);
                    }
                }
            }
        }
    }

    // Convert messages -> strictly alternating user/model contents
    let mut contents: Vec<Value> = Vec::new();
    let push_turn = |contents: &mut Vec<Value>, role: &str, mut parts: Vec<Value>| {
        if parts.is_empty() {
            return;
        }
        if let Some(last) = contents.last_mut() {
            if last.get("role").and_then(Value::as_str) == Some(role) {
                if let Some(existing_parts) = last.get_mut("parts").and_then(Value::as_array_mut) {
                    existing_parts.append(&mut parts);
                    return;
                }
            }
        }
        contents.push(json!({ "role": role, "parts": parts }));
    };

    if let Some(Value::Array(msgs)) = body.get("messages") {
        for msg in msgs {
            let Some(msg_obj) = msg.as_object() else {
                continue;
            };
            let role = if msg_obj.get("role").and_then(Value::as_str) == Some("assistant") {
                "model"
            } else {
                "user"
            };
            let mut parts: Vec<Value> = Vec::new();

            match msg_obj.get("content") {
                Some(Value::String(s)) => {
                    if !s.is_empty() {
                        parts.push(json!({ "text": s }));
                    }
                }
                Some(Value::Array(blks)) => {
                    for blk in blks {
                        let Some(obj) = blk.as_object() else {
                            continue;
                        };
                        match obj.get("type").and_then(Value::as_str).unwrap_or("") {
                            "text" => {
                                if let Some(t) = obj.get("text").and_then(Value::as_str) {
                                    if !t.is_empty() {
                                        parts.push(json!({ "text": t }));
                                    }
                                }
                            }
                            "thinking" => {
                                // Only echo native Gemini thought parts when we have an authentic Gemini signature
                                if let Some(sig) = obj
                                    .get("signature")
                                    .and_then(Value::as_str)
                                    .and_then(|s| s.strip_prefix("sig_gem_"))
                                {
                                    let t = obj
                                        .get("thinking")
                                        .and_then(Value::as_str)
                                        .unwrap_or("");
                                    parts.push(json!({
                                        "text": t,
                                        "thought": true,
                                        "thoughtSignature": sig
                                    }));
                                }
                            }
                            "image" => {
                                if let Some(src) = obj.get("source").and_then(Value::as_object) {
                                    let stype = src.get("type").and_then(Value::as_str).unwrap_or("");
                                    if stype == "base64" {
                                        if let Some(data) = src.get("data").and_then(Value::as_str) {
                                            let mime = src
                                                .get("media_type")
                                                .and_then(Value::as_str)
                                                .unwrap_or("image/png");
                                            parts.push(json!({
                                                "inlineData": { "mimeType": mime, "data": data }
                                            }));
                                        }
                                    } else if stype == "url" {
                                        if let Some(url) = src.get("url").and_then(Value::as_str) {
                                            parts.push(json!({
                                                "fileData": { "mimeType": "image/jpeg", "fileUri": url }
                                            }));
                                        }
                                    }
                                }
                            }
                            "document" => {
                                if let Some(src) = obj.get("source").and_then(Value::as_object) {
                                    match src.get("type").and_then(Value::as_str).unwrap_or("") {
                                        "base64" => {
                                            if let Some(data) = src.get("data").and_then(Value::as_str) {
                                                let mime = src
                                                    .get("media_type")
                                                    .and_then(Value::as_str)
                                                    .unwrap_or("application/pdf");
                                                parts.push(json!({
                                                    "inlineData": { "mimeType": mime, "data": data }
                                                }));
                                            }
                                        }
                                        "text" => {
                                            if let Some(data) = src.get("data").and_then(Value::as_str) {
                                                parts.push(json!({ "text": data }));
                                            }
                                        }
                                        "url" => {
                                            if let Some(url) = src.get("url").and_then(Value::as_str) {
                                                parts.push(json!({
                                                    "fileData": { "mimeType": "application/pdf", "fileUri": url }
                                                }));
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            "audio" | "input_audio" => {
                                if let Some(src) = obj
                                    .get("source")
                                    .or_else(|| obj.get("input_audio"))
                                    .and_then(Value::as_object)
                                {
                                    if let Some(data) = src.get("data").and_then(Value::as_str) {
                                        let mime = src
                                            .get("media_type")
                                            .and_then(Value::as_str)
                                            .unwrap_or("audio/wav");
                                        parts.push(json!({
                                            "inlineData": { "mimeType": mime, "data": data }
                                        }));
                                    }
                                }
                            }
                            "tool_use" => {
                                let call_id = normalize_call_id(obj.get("id").and_then(Value::as_str));
                                let name = obj.get("name").and_then(Value::as_str).unwrap_or("tool");
                                let wire_name = tool_codec.to_wire_name(name);
                                call_id_to_name.insert(call_id.clone(), wire_name.clone());
                                let args = match obj.get("input") {
                                    Some(Value::Object(m)) => Value::Object(m.clone()),
                                    Some(Value::String(s)) => serde_json::from_str::<Value>(s)
                                        .ok()
                                        .filter(Value::is_object)
                                        .unwrap_or_else(|| json!({})),
                                    _ => json!({}),
                                };
                                let mut fc_part = json!({
                                    "functionCall": {
                                        "name": wire_name,
                                        "args": args
                                    }
                                });
                                if let Some(sig) = sig_cache.and_then(|c| c.get(&call_id)) {
                                    fc_part["thoughtSignature"] = Value::String(sig);
                                }
                                parts.push(fc_part);
                            }
                            "tool_result" => {
                                let call_id =
                                    normalize_call_id(obj.get("tool_use_id").and_then(Value::as_str));
                                let fn_name = call_id_to_name
                                    .get(&call_id)
                                    .cloned()
                                    .unwrap_or_else(|| "tool".to_string());
                                let is_err = obj
                                    .get("is_error")
                                    .and_then(Value::as_bool)
                                    .unwrap_or(false);
                                let mut text_chunks = Vec::new();
                                let mut extra_inline = Vec::new();
                                match obj.get("content") {
                                    Some(Value::String(s)) => text_chunks.push(s.clone()),
                                    Some(Value::Array(arr)) => {
                                        for p in arr {
                                            if p.get("type").and_then(Value::as_str) == Some("text") {
                                                if let Some(t) = p.get("text").and_then(Value::as_str) {
                                                    text_chunks.push(t.to_string());
                                                }
                                            } else if p.get("type").and_then(Value::as_str)
                                                == Some("image")
                                            {
                                                if let Some(src) =
                                                    p.get("source").and_then(Value::as_object)
                                                {
                                                    if let Some(data) =
                                                        src.get("data").and_then(Value::as_str)
                                                    {
                                                        let mime = src
                                                            .get("media_type")
                                                            .and_then(Value::as_str)
                                                            .unwrap_or("image/png");
                                                        extra_inline.push(json!({
                                                            "inlineData": { "mimeType": mime, "data": data }
                                                        }));
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    Some(other) if !other.is_null() => {
                                        text_chunks.push(other.to_string())
                                    }
                                    _ => {}
                                }
                                let output_text = text_chunks.join("\n");
                                let resp_body = if is_err {
                                    json!({ "error": if output_text.is_empty() { "Tool error" } else { &output_text } })
                                } else {
                                    json!({ "output": if output_text.is_empty() { "(ok)" } else { &output_text } })
                                };
                                parts.push(json!({
                                    "functionResponse": {
                                        "name": fn_name,
                                        "response": resp_body
                                    }
                                }));
                                parts.extend(extra_inline);
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }

            push_turn(&mut contents, role, parts);
        }
    }

    if contents.is_empty() {
        contents.push(json!({ "role": "user", "parts": [{ "text": "Hello" }] }));
    }

    let mut payload = Map::new();
    if !system_text.is_empty() {
        payload.insert(
            "systemInstruction".to_string(),
            json!({ "parts": [{ "text": system_text }] }),
        );
    }

    let contents_val = Value::Array(contents);
    let contents_len = contents_val.to_string().len();
    payload.insert("contents".to_string(), contents_val);

    let tools_non_empty = !fn_decls.is_empty();
    if tools_non_empty {
        payload.insert(
            "tools".to_string(),
            json!([{ "functionDeclarations": fn_decls }]),
        );
        if let Some(tc) = body.get("tool_choice") {
            let mode = match tc {
                Value::Object(obj) => match obj.get("type").and_then(Value::as_str).unwrap_or("") {
                    "auto" => Some("AUTO"),
                    "any" | "tool" => Some("ANY"),
                    "none" => Some("NONE"),
                    _ => None,
                },
                Value::String(s) => match s.as_str() {
                    "auto" => Some("AUTO"),
                    "required" | "any" => Some("ANY"),
                    "none" => Some("NONE"),
                    _ => None,
                },
                _ => None,
            };
            if let Some(m) = mode {
                let mut fcc = json!({ "mode": m });
                if let Some(tool_name) = tc
                    .as_object()
                    .and_then(|o| o.get("name"))
                    .and_then(Value::as_str)
                {
                    let wire = tool_codec.to_wire_name(tool_name);
                    fcc["allowedFunctionNames"] = json!([wire]);
                }
                payload.insert(
                    "toolConfig".to_string(),
                    json!({ "functionCallingConfig": fcc }),
                );
            }
        }
    } else if has_web_search {
        payload.insert("tools".to_string(), json!([{ "googleSearch": {} }]));
    }

    let max_tokens = body
        .get("max_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(16384)
        .clamp(16, 65536);

    let mut gen_cfg = Map::new();
    gen_cfg.insert("maxOutputTokens".to_string(), json!(max_tokens));
    if let Some(temp) = body.get("temperature").and_then(Value::as_f64) {
        gen_cfg.insert("temperature".to_string(), json!(temp));
    }
    if let Some(top_p) = body.get("top_p").and_then(Value::as_f64) {
        gen_cfg.insert("topP".to_string(), json!(top_p));
    }
    if let Some(top_k) = body.get("top_k").and_then(Value::as_u64) {
        gen_cfg.insert("topK".to_string(), json!(top_k));
    }
    if let Some(stops) = body.get("stop_sequences").and_then(Value::as_array) {
        if !stops.is_empty() {
            gen_cfg.insert("stopSequences".to_string(), Value::Array(stops.clone()));
        }
    }
    if let Some(budget) = resolve_gemini_thinking_budget(body, config, tools_non_empty) {
        if budget > 0 {
            gen_cfg.insert(
                "thinkingConfig".to_string(),
                json!({
                    "thinkingBudget": budget,
                    "includeThoughts": config.reasoning_summary != "none"
                }),
            );
        } else {
            gen_cfg.insert("thinkingConfig".to_string(), json!({ "thinkingBudget": 0 }));
        }
    }
    payload.insert("generationConfig".to_string(), Value::Object(gen_cfg));

    ConvertedGeminiRequest {
        payload: Value::Object(payload),
        upstream_model: upstream_model.to_string(),
        requested_model,
        tool_codec,
        is_heavy_request: tools_non_empty || contents_len > 30_000,
    }
}

pub fn extract_gemini_usage_as_anthropic(resp_json: &Value) -> Value {
    let Some(u) = resp_json.get("usageMetadata").and_then(Value::as_object) else {
        return json!({
            "input_tokens": 0,
            "cache_creation_input_tokens": 0,
            "cache_read_input_tokens": 0,
            "output_tokens": 0
        });
    };
    let prompt_total = u.get("promptTokenCount").and_then(Value::as_u64).unwrap_or(0);
    let cached = u
        .get("cachedContentTokenCount")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let candidates = u
        .get("candidatesTokenCount")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let thoughts = u
        .get("thoughtsTokenCount")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let uncached = prompt_total.saturating_sub(cached);
    json!({
        "input_tokens": uncached,
        "cache_creation_input_tokens": 0,
        "cache_read_input_tokens": cached,
        "output_tokens": candidates.saturating_add(thoughts)
    })
}

pub fn convert_gemini_json_to_anthropic(
    resp_json: &Value,
    requested_model: &str,
    tool_codec: Option<&ToolNameCodec>,
    sig_cache: Option<&ThoughtSignatureCache>,
) -> Value {
    let mut content = Vec::new();
    let mut has_tool_use = false;
    let mut latest_thought_sig: Option<String> = None;

    let candidate = resp_json
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first());

    if let Some(parts) = candidate
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(Value::as_array)
    {
        for part in parts {
            let Some(obj) = part.as_object() else {
                continue;
            };
            if let Some(sig) = obj
                .get("thoughtSignature")
                .or_else(|| obj.get("thought_signature"))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
            {
                latest_thought_sig = Some(sig.to_string());
            }

            if obj.get("thought").and_then(Value::as_bool) == Some(true) {
                if let Some(txt) = obj.get("text").and_then(Value::as_str) {
                    if !txt.is_empty() {
                        let sig = latest_thought_sig
                            .as_deref()
                            .map(|s| format!("sig_gem_{s}"))
                            .unwrap_or_else(|| format!("sig_crb_{}", Uuid::new_v4().simple()));
                        content.push(json!({
                            "type": "thinking",
                            "thinking": txt,
                            "signature": sig
                        }));
                    }
                }
                continue;
            }

            if let Some(fc) = obj.get("functionCall").and_then(Value::as_object) {
                has_tool_use = true;
                let wire_name = fc.get("name").and_then(Value::as_str).unwrap_or("tool");
                let orig_name = tool_codec
                    .map(|c| c.to_original_name(wire_name))
                    .unwrap_or(wire_name);
                let call_id = format!("call_{}", &Uuid::new_v4().simple().to_string()[..16]);
                if let (Some(cache), Some(sig)) = (sig_cache, latest_thought_sig.as_deref()) {
                    cache.insert(&call_id, sig);
                }
                let args = fc
                    .get("args")
                    .cloned()
                    .filter(Value::is_object)
                    .unwrap_or_else(|| json!({}));
                content.push(json!({
                    "type": "tool_use",
                    "id": call_id,
                    "name": orig_name,
                    "input": args
                }));
                continue;
            }

            if let Some(txt) = obj.get("text").and_then(Value::as_str) {
                if !txt.is_empty() {
                    content.push(json!({ "type": "text", "text": txt }));
                }
            }
        }
    }

    let finish = candidate
        .and_then(|c| c.get("finishReason"))
        .and_then(Value::as_str)
        .unwrap_or("STOP");

    let stop_reason = if has_tool_use {
        "tool_use"
    } else if finish == "MAX_TOKENS" {
        "max_tokens"
    } else {
        "end_turn"
    };

    let msg_id = resp_json
        .get("responseId")
        .and_then(Value::as_str)
        .map(|s| format!("msg_{s}"))
        .unwrap_or_else(|| format!("msg_{}", Uuid::new_v4().simple()));

    json!({
        "id": msg_id,
        "type": "message",
        "role": "assistant",
        "model": requested_model,
        "content": content,
        "stop_reason": stop_reason,
        "stop_sequence": Value::Null,
        "usage": extract_gemini_usage_as_anthropic(resp_json)
    })
}

pub struct GeminiToAnthropicStreamProcessor {
    requested_model: String,
    tool_codec: ToolNameCodec,
    sig_cache: Option<ThoughtSignatureCache>,
    started: bool,
    finished: bool,
    next_index: usize,
    thinking_index: Option<usize>,
    thinking_closed: bool,
    text_index: Option<usize>,
    text_closed: bool,
    has_tool_use: bool,
    latest_thought_sig: Option<String>,
    finish_reason: Option<String>,
    last_usage: Value,
}

impl GeminiToAnthropicStreamProcessor {
    pub fn new(
        requested_model: String,
        tool_codec: ToolNameCodec,
        sig_cache: Option<ThoughtSignatureCache>,
    ) -> Self {
        Self {
            requested_model,
            tool_codec,
            sig_cache,
            started: false,
            finished: false,
            next_index: 0,
            thinking_index: None,
            thinking_closed: false,
            text_index: None,
            text_closed: false,
            has_tool_use: false,
            latest_thought_sig: None,
            finish_reason: None,
            last_usage: json!({
                "input_tokens": 0,
                "cache_creation_input_tokens": 0,
                "cache_read_input_tokens": 0,
                "output_tokens": 0
            }),
        }
    }

    pub fn last_usage(&self) -> &Value {
        &self.last_usage
    }

    fn ensure_started(&mut self, resp_id: Option<&str>, out: &mut Vec<(String, Value)>) {
        if self.started {
            return;
        }
        self.started = true;
        let id = resp_id
            .map(|s| format!("msg_{s}"))
            .unwrap_or_else(|| format!("msg_{}", Uuid::new_v4().simple()));
        out.push((
            "message_start".to_string(),
            json!({
                "type": "message_start",
                "message": {
                    "id": id,
                    "type": "message",
                    "role": "assistant",
                    "model": self.requested_model,
                    "content": [],
                    "stop_reason": Value::Null,
                    "stop_sequence": Value::Null,
                    "usage": {
                        "input_tokens": 0,
                        "cache_creation_input_tokens": 0,
                        "cache_read_input_tokens": 0,
                        "output_tokens": 0
                    }
                }
            }),
        ));
    }

    fn close_thinking(&mut self, out: &mut Vec<(String, Value)>) {
        if let Some(idx) = self.thinking_index {
            if !self.thinking_closed {
                self.thinking_closed = true;
                let sig = self
                    .latest_thought_sig
                    .as_deref()
                    .map(|s| format!("sig_gem_{s}"))
                    .unwrap_or_else(|| format!("sig_crb_{}", Uuid::new_v4().simple()));
                out.push((
                    "content_block_delta".to_string(),
                    json!({
                        "type": "content_block_delta",
                        "index": idx,
                        "delta": { "type": "signature_delta", "signature": sig }
                    }),
                ));
                out.push((
                    "content_block_stop".to_string(),
                    json!({ "type": "content_block_stop", "index": idx }),
                ));
            }
        }
    }

    fn close_text(&mut self, out: &mut Vec<(String, Value)>) {
        if let Some(idx) = self.text_index {
            if !self.text_closed {
                self.text_closed = true;
                out.push((
                    "content_block_stop".to_string(),
                    json!({ "type": "content_block_stop", "index": idx }),
                ));
            }
        }
    }

    pub fn handle_gemini_chunk(&mut self, chunk: &Value) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        if self.finished {
            return out;
        }
        let resp_id = chunk.get("responseId").and_then(Value::as_str);
        self.ensure_started(resp_id, &mut out);

        if chunk.get("usageMetadata").is_some() {
            self.last_usage = extract_gemini_usage_as_anthropic(chunk);
        }

        let candidate = chunk
            .get("candidates")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first());

        if let Some(fr) = candidate
            .and_then(|c| c.get("finishReason"))
            .and_then(Value::as_str)
        {
            if !fr.is_empty() {
                self.finish_reason = Some(fr.to_string());
            }
        }

        if let Some(parts) = candidate
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(Value::as_array)
        {
            for part in parts {
                let Some(obj) = part.as_object() else {
                    continue;
                };
                if let Some(sig) = obj
                    .get("thoughtSignature")
                    .or_else(|| obj.get("thought_signature"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    self.latest_thought_sig = Some(sig.to_string());
                }

                if obj.get("thought").and_then(Value::as_bool) == Some(true) {
                    if let Some(txt) = obj.get("text").and_then(Value::as_str) {
                        if !txt.is_empty() {
                            let idx = match self.thinking_index {
                                Some(i) if !self.thinking_closed => i,
                                _ => {
                                    let i = self.next_index;
                                    self.next_index += 1;
                                    self.thinking_index = Some(i);
                                    self.thinking_closed = false;
                                    out.push((
                                        "content_block_start".to_string(),
                                        json!({
                                            "type": "content_block_start",
                                            "index": i,
                                            "content_block": { "type": "thinking", "thinking": "" }
                                        }),
                                    ));
                                    i
                                }
                            };
                            out.push((
                                "content_block_delta".to_string(),
                                json!({
                                    "type": "content_block_delta",
                                    "index": idx,
                                    "delta": { "type": "thinking_delta", "thinking": txt }
                                }),
                            ));
                        }
                    }
                    continue;
                }

                if let Some(fc) = obj.get("functionCall").and_then(Value::as_object) {
                    self.close_thinking(&mut out);
                    self.close_text(&mut out);
                    self.has_tool_use = true;
                    let idx = self.next_index;
                    self.next_index += 1;
                    let wire_name = fc.get("name").and_then(Value::as_str).unwrap_or("tool");
                    let orig_name = self.tool_codec.to_original_name(wire_name).to_string();
                    let call_id = format!("call_{}", &Uuid::new_v4().simple().to_string()[..16]);
                    if let (Some(ref cache), Some(sig)) =
                        (&self.sig_cache, self.latest_thought_sig.as_deref())
                    {
                        cache.insert(&call_id, sig);
                    }
                    let args_str = fc
                        .get("args")
                        .cloned()
                        .filter(Value::is_object)
                        .unwrap_or_else(|| json!({}))
                        .to_string();
                    out.push((
                        "content_block_start".to_string(),
                        json!({
                            "type": "content_block_start",
                            "index": idx,
                            "content_block": {
                                "type": "tool_use",
                                "id": call_id,
                                "name": orig_name,
                                "input": {}
                            }
                        }),
                    ));
                    out.push((
                        "content_block_delta".to_string(),
                        json!({
                            "type": "content_block_delta",
                            "index": idx,
                            "delta": { "type": "input_json_delta", "partial_json": args_str }
                        }),
                    ));
                    out.push((
                        "content_block_stop".to_string(),
                        json!({ "type": "content_block_stop", "index": idx }),
                    ));
                    continue;
                }

                if let Some(txt) = obj.get("text").and_then(Value::as_str) {
                    if !txt.is_empty() {
                        self.close_thinking(&mut out);
                        let idx = match self.text_index {
                            Some(i) if !self.text_closed => i,
                            _ => {
                                let i = self.next_index;
                                self.next_index += 1;
                                self.text_index = Some(i);
                                self.text_closed = false;
                                out.push((
                                    "content_block_start".to_string(),
                                    json!({
                                        "type": "content_block_start",
                                        "index": i,
                                        "content_block": { "type": "text", "text": "" }
                                    }),
                                ));
                                i
                            }
                        };
                        out.push((
                            "content_block_delta".to_string(),
                            json!({
                                "type": "content_block_delta",
                                "index": idx,
                                "delta": { "type": "text_delta", "text": txt }
                            }),
                        ));
                    }
                }
            }
        }

        out
    }

    pub fn finalize(&mut self) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        if self.finished {
            return out;
        }
        self.ensure_started(None, &mut out);
        self.close_thinking(&mut out);
        self.close_text(&mut out);

        let stop_reason = if self.has_tool_use {
            "tool_use"
        } else if self.finish_reason.as_deref() == Some("MAX_TOKENS") {
            "max_tokens"
        } else {
            "end_turn"
        };

        out.push((
            "message_delta".to_string(),
            json!({
                "type": "message_delta",
                "delta": { "stop_reason": stop_reason, "stop_sequence": Value::Null },
                "usage": self.last_usage
            }),
        ));
        out.push(("message_stop".to_string(), json!({ "type": "message_stop" })));
        self.finished = true;
        out
    }
}

/// Converts an inbound native Gemini request (e.g. from Gemini CLI or Google GenAI SDK)
/// into our canonical Anthropic Messages request so it can route to ANY upstream provider.
pub fn convert_gemini_to_anthropic_request(body: &Value, model: &str, stream: bool) -> Value {
    let mut out = Map::new();
    out.insert("model".to_string(), Value::String(model.to_string()));
    out.insert("stream".to_string(), Value::Bool(stream));

    if let Some(sys_parts) = body
        .get("systemInstruction")
        .or_else(|| body.get("system_instruction"))
        .and_then(|s| s.get("parts"))
        .and_then(Value::as_array)
    {
        let sys_txt = sys_parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n\n");
        if !sys_txt.is_empty() {
            out.insert("system".to_string(), Value::String(sys_txt));
        }
    }

    let mut messages = Vec::new();
    let mut fn_name_to_last_call_id: HashMap<String, String> = HashMap::new();

    if let Some(contents) = body.get("contents").and_then(Value::as_array) {
        for turn in contents {
            let role = if turn.get("role").and_then(Value::as_str) == Some("model") {
                "assistant"
            } else {
                "user"
            };
            let mut blocks = Vec::new();
            if let Some(parts) = turn.get("parts").and_then(Value::as_array) {
                for p in parts {
                    let Some(obj) = p.as_object() else {
                        continue;
                    };
                    if obj.get("thought").and_then(Value::as_bool) == Some(true) {
                        if let Some(t) = obj.get("text").and_then(Value::as_str) {
                            let sig = obj
                                .get("thoughtSignature")
                                .and_then(Value::as_str)
                                .map(|s| format!("sig_gem_{s}"))
                                .unwrap_or_else(|| "sig_gem_inline".to_string());
                            blocks.push(json!({
                                "type": "thinking",
                                "thinking": t,
                                "signature": sig
                            }));
                        }
                    } else if let Some(t) = obj.get("text").and_then(Value::as_str) {
                        if !t.is_empty() {
                            blocks.push(json!({ "type": "text", "text": t }));
                        }
                    } else if let Some(inline) = obj
                        .get("inlineData")
                        .or_else(|| obj.get("inline_data"))
                        .and_then(Value::as_object)
                    {
                        let mime = inline
                            .get("mimeType")
                            .or_else(|| inline.get("mime_type"))
                            .and_then(Value::as_str)
                            .unwrap_or("image/png");
                        let data = inline.get("data").and_then(Value::as_str).unwrap_or("");
                        if mime.starts_with("image/") {
                            blocks.push(json!({
                                "type": "image",
                                "source": { "type": "base64", "media_type": mime, "data": data }
                            }));
                        } else if mime == "application/pdf" {
                            blocks.push(json!({
                                "type": "document",
                                "source": { "type": "base64", "media_type": mime, "data": data }
                            }));
                        } else if mime.starts_with("audio/") {
                            blocks.push(json!({
                                "type": "audio",
                                "source": { "type": "base64", "media_type": mime, "data": data }
                            }));
                        }
                    } else if let Some(fc) = obj.get("functionCall").and_then(Value::as_object) {
                        let name = fc.get("name").and_then(Value::as_str).unwrap_or("tool");
                        let call_id = format!("call_{}", &Uuid::new_v4().simple().to_string()[..12]);
                        fn_name_to_last_call_id.insert(name.to_string(), call_id.clone());
                        blocks.push(json!({
                            "type": "tool_use",
                            "id": call_id,
                            "name": name,
                            "input": fc.get("args").cloned().unwrap_or_else(|| json!({}))
                        }));
                    } else if let Some(fr) = obj.get("functionResponse").and_then(Value::as_object) {
                        let name = fr.get("name").and_then(Value::as_str).unwrap_or("tool");
                        let call_id = fn_name_to_last_call_id
                            .get(name)
                            .cloned()
                            .unwrap_or_else(|| format!("call_{name}"));
                        let content = fr
                            .get("response")
                            .map(|v| {
                                v.get("output")
                                    .or_else(|| v.get("result"))
                                    .and_then(Value::as_str)
                                    .map(str::to_string)
                                    .unwrap_or_else(|| v.to_string())
                            })
                            .unwrap_or_default();
                        blocks.push(json!({
                            "type": "tool_result",
                            "tool_use_id": call_id,
                            "content": content
                        }));
                    }
                }
            }
            if !blocks.is_empty() {
                messages.push(json!({ "role": role, "content": blocks }));
            }
        }
    }
    out.insert("messages".to_string(), Value::Array(messages));

    // Convert Gemini tools -> Anthropic tools
    let mut anth_tools = Vec::new();
    if let Some(tools) = body.get("tools").and_then(Value::as_array) {
        for t in tools {
            if let Some(decls) = t.get("functionDeclarations").and_then(Value::as_array) {
                for d in decls {
                    let Some(name) = d.get("name").and_then(Value::as_str) else {
                        continue;
                    };
                    anth_tools.push(json!({
                        "name": name,
                        "description": d.get("description").and_then(Value::as_str).unwrap_or(""),
                        "input_schema": d.get("parameters").cloned().unwrap_or_else(|| json!({ "type": "object", "properties": {} }))
                    }));
                }
            }
        }
    }
    if !anth_tools.is_empty() {
        out.insert("tools".to_string(), Value::Array(anth_tools));
    }

    if let Some(gc) = body.get("generationConfig").and_then(Value::as_object) {
        let max_out = gc
            .get("maxOutputTokens")
            .and_then(Value::as_u64)
            .unwrap_or(16384);
        out.insert("max_tokens".to_string(), json!(max_out));
        if let Some(t) = gc.get("temperature") {
            out.insert("temperature".to_string(), t.clone());
        }
        if let Some(p) = gc.get("topP") {
            out.insert("top_p".to_string(), p.clone());
        }
        if let Some(tc) = gc.get("thinkingConfig").and_then(Value::as_object) {
            if let Some(budget) = tc.get("thinkingBudget").and_then(Value::as_u64) {
                if budget == 0 {
                    out.insert("thinking".to_string(), json!({ "type": "disabled" }));
                } else {
                    out.insert(
                        "thinking".to_string(),
                        json!({ "type": "enabled", "budget_tokens": budget }),
                    );
                }
            }
        }
    } else {
        out.insert("max_tokens".to_string(), json!(16384));
    }

    Value::Object(out)
}

/// Converts a canonical Anthropic Message JSON into a native Gemini `GenerateContentResponse`.
pub fn convert_anthropic_json_to_gemini_response(anth: &Value) -> Value {
    let mut parts = Vec::new();
    if let Some(content) = anth.get("content").and_then(Value::as_array) {
        for blk in content {
            match blk.get("type").and_then(Value::as_str).unwrap_or("") {
                "thinking" => {
                    if let Some(t) = blk.get("thinking").and_then(Value::as_str) {
                        parts.push(json!({ "text": t, "thought": true }));
                    }
                }
                "text" => {
                    if let Some(t) = blk.get("text").and_then(Value::as_str) {
                        parts.push(json!({ "text": t }));
                    }
                }
                "tool_use" => {
                    parts.push(json!({
                        "functionCall": {
                            "name": blk.get("name").and_then(Value::as_str).unwrap_or("tool"),
                            "args": blk.get("input").cloned().unwrap_or_else(|| json!({}))
                        }
                    }));
                }
                _ => {}
            }
        }
    }
    let finish_reason = match anth.get("stop_reason").and_then(Value::as_str) {
        Some("max_tokens") => "MAX_TOKENS",
        _ => "STOP",
    };
    let u = anth.get("usage");
    let in_tok = u.and_then(|x| x.get("input_tokens")).and_then(Value::as_u64).unwrap_or(0);
    let cached = u
        .and_then(|x| x.get("cache_read_input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let out_tok = u.and_then(|x| x.get("output_tokens")).and_then(Value::as_u64).unwrap_or(0);

    json!({
        "candidates": [{
            "content": { "role": "model", "parts": parts },
            "finishReason": finish_reason,
            "index": 0
        }],
        "usageMetadata": {
            "promptTokenCount": in_tok + cached,
            "cachedContentTokenCount": cached,
            "candidatesTokenCount": out_tok,
            "totalTokenCount": in_tok + cached + out_tok
        }
    })
}

/// Converts a single Anthropic SSE event into zero or more Gemini SSE JSON chunks.
#[derive(Default)]
pub struct AnthropicToGeminiStreamAdapter {
    active_tool_name: Option<String>,
    active_tool_args: String,
    usage_in: u64,
    usage_cached: u64,
    usage_out: u64,
}

impl AnthropicToGeminiStreamAdapter {
    pub fn handle_anthropic_event(&mut self, event_name: &str, data: &Value) -> Vec<Value> {
        let mut out = Vec::new();
        match event_name {
            "content_block_start" => {
                if let Some(cb) = data.get("content_block") {
                    if cb.get("type").and_then(Value::as_str) == Some("tool_use") {
                        self.active_tool_name = cb
                            .get("name")
                            .and_then(Value::as_str)
                            .map(str::to_string);
                        self.active_tool_args.clear();
                    }
                }
            }
            "content_block_delta" => {
                if let Some(delta) = data.get("delta") {
                    match delta.get("type").and_then(Value::as_str).unwrap_or("") {
                        "thinking_delta" => {
                            if let Some(t) = delta.get("thinking").and_then(Value::as_str) {
                                out.push(json!({
                                    "candidates": [{
                                        "content": { "role": "model", "parts": [{ "text": t, "thought": true }] },
                                        "index": 0
                                    }]
                                }));
                            }
                        }
                        "text_delta" => {
                            if let Some(t) = delta.get("text").and_then(Value::as_str) {
                                out.push(json!({
                                    "candidates": [{
                                        "content": { "role": "model", "parts": [{ "text": t }] },
                                        "index": 0
                                    }]
                                }));
                            }
                        }
                        "input_json_delta" => {
                            if let Some(pj) = delta.get("partial_json").and_then(Value::as_str) {
                                self.active_tool_args.push_str(pj);
                            }
                        }
                        _ => {}
                    }
                }
            }
            "content_block_stop" => {
                if let Some(name) = self.active_tool_name.take() {
                    let args = serde_json::from_str::<Value>(&self.active_tool_args)
                        .ok()
                        .filter(Value::is_object)
                        .unwrap_or_else(|| json!({}));
                    self.active_tool_args.clear();
                    out.push(json!({
                        "candidates": [{
                            "content": { "role": "model", "parts": [{ "functionCall": { "name": name, "args": args } }] },
                            "index": 0
                        }]
                    }));
                }
            }
            "message_delta" => {
                if let Some(u) = data.get("usage") {
                    self.usage_in = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
                    self.usage_cached = u
                        .get("cache_read_input_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    self.usage_out = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
                }
                let finish = match data
                    .get("delta")
                    .and_then(|d| d.get("stop_reason"))
                    .and_then(Value::as_str)
                {
                    Some("max_tokens") => "MAX_TOKENS",
                    _ => "STOP",
                };
                out.push(json!({
                    "candidates": [{
                        "content": { "role": "model", "parts": [] },
                        "finishReason": finish,
                        "index": 0
                    }],
                    "usageMetadata": {
                        "promptTokenCount": self.usage_in + self.usage_cached,
                        "cachedContentTokenCount": self.usage_cached,
                        "candidatesTokenCount": self.usage_out,
                        "totalTokenCount": self.usage_in + self.usage_cached + self.usage_out
                    }
                }));
            }
            _ => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_complex_mcp_schema_for_gemini() {
        let schema = json!({
            "$schema": "http://json-schema.org/draft-07/schema#",
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "path": { "type": ["string", "null"], "minLength": 1, "format": "uri" },
                "limit": { "anyOf": [{ "type": "integer", "exclusiveMinimum": 0 }, { "type": "null" }] },
                "tags": { "type": "array" }
            },
            "required": ["path", "nonexistent_prop"]
        });
        let clean = sanitize_gemini_schema(&schema);
        assert!(clean.get("$schema").is_none());
        assert!(clean.get("additionalProperties").is_none());
        assert_eq!(clean["type"], "OBJECT");
        assert_eq!(clean["properties"]["path"]["type"], "STRING");
        assert_eq!(clean["properties"]["path"]["nullable"], true);
        assert!(clean["properties"]["path"].get("format").is_none());
        assert_eq!(clean["properties"]["limit"]["type"], "INTEGER");
        assert_eq!(clean["properties"]["limit"]["nullable"], true);
        assert_eq!(clean["properties"]["tags"]["items"]["type"], "STRING");
        assert_eq!(clean["required"], json!(["path"]));
    }

    #[test]
    fn streams_gemini_thoughts_signature_text_and_tool_calls_to_anthropic() {
        let sig_cache = ThoughtSignatureCache::new();
        let mut codec = ToolNameCodec::default();
        let wire = codec.to_wire_name("read_file");
        let mut proc = GeminiToAnthropicStreamProcessor::new(
            "claude-opus-4-6".to_string(),
            codec,
            Some(sig_cache.clone()),
        );

        let mut events = Vec::new();
        events.extend(proc.handle_gemini_chunk(&json!({
            "responseId": "gem_1",
            "candidates": [{
                "content": {
                    "role": "model",
                    "parts": [{ "text": "Planning...", "thought": true, "thoughtSignature": "opaqueSigXYZ" }]
                }
            }]
        })));
        events.extend(proc.handle_gemini_chunk(&json!({
            "candidates": [{
                "content": {
                    "role": "model",
                    "parts": [{ "text": "Reading file now." }]
                }
            }]
        })));
        events.extend(proc.handle_gemini_chunk(&json!({
            "candidates": [{
                "content": {
                    "role": "model",
                    "parts": [{ "functionCall": { "name": wire, "args": { "path": "Cargo.toml" } } }]
                },
                "finishReason": "STOP"
            }],
            "usageMetadata": {
                "promptTokenCount": 500,
                "cachedContentTokenCount": 300,
                "candidatesTokenCount": 40,
                "thoughtsTokenCount": 60
            }
        })));
        events.extend(proc.finalize());

        assert!(events.iter().any(|(n, d)| n == "content_block_delta" && d["delta"]["type"] == "thinking_delta"));
        assert!(events.iter().any(|(n, d)| n == "content_block_delta" && d["delta"]["signature"] == "sig_gem_opaqueSigXYZ"));
        assert!(events.iter().any(|(n, d)| n == "content_block_delta" && d["delta"]["type"] == "text_delta"));
        let tool_start = events
            .iter()
            .find(|(n, d)| n == "content_block_start" && d["content_block"]["type"] == "tool_use")
            .unwrap();
        let call_id = tool_start.1["content_block"]["id"].as_str().unwrap();
        // Verify thoughtSignature was cached for the next turn!
        assert_eq!(sig_cache.get(call_id).as_deref(), Some("opaqueSigXYZ"));

        let md = events.iter().find(|(n, _)| n == "message_delta").unwrap();
        assert_eq!(md.1["delta"]["stop_reason"], "tool_use");
        assert_eq!(md.1["usage"]["input_tokens"], 200);
        assert_eq!(md.1["usage"]["cache_read_input_tokens"], 300);
        assert_eq!(md.1["usage"]["output_tokens"], 100);
    }
}
