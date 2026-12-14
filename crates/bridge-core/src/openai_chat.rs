use crate::config::BridgeConfig;
use crate::sanitizer::{sanitize_json_schema, ToolNameCodec};
use crate::translator::normalize_call_id;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use uuid::Uuid;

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

pub struct ConvertedChatRequest {
    pub payload: Value,
    pub upstream_model: String,
    pub requested_model: String,
    pub tool_codec: ToolNameCodec,
    pub is_heavy_request: bool,
}

/// Converts canonical Anthropic Messages payload -> OpenAI `/v1/chat/completions` payload.
/// Compatible with DeepSeek (`deepseek-v4.1-flash`), OpenRouter, OpenAI Chat, Ollama, Groq, New-API.
pub fn convert_anthropic_to_chat(
    body: &Value,
    upstream_model: &str,
    _config: &BridgeConfig,
) -> ConvertedChatRequest {
    let mut tool_codec = ToolNameCodec::default();
    let requested_model = body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or(upstream_model)
        .to_string();

    let mut messages = Vec::new();
    let sys_text = extract_system_text(body.get("system"));
    if !sys_text.is_empty() {
        messages.push(json!({ "role": "system", "content": sys_text }));
    }

    if let Some(Value::Array(msgs)) = body.get("messages") {
        for msg in msgs {
            let Some(obj) = msg.as_object() else {
                continue;
            };
            let role = if obj.get("role").and_then(Value::as_str) == Some("assistant") {
                "assistant"
            } else {
                "user"
            };

            match obj.get("content") {
                Some(Value::String(s)) => {
                    messages.push(json!({ "role": role, "content": s }));
                }
                Some(Value::Array(blks)) => {
                    if role == "user" {
                        let mut parts: Vec<Value> = Vec::new();
                        let flush_user = |parts: &mut Vec<Value>, messages: &mut Vec<Value>| {
                            if parts.is_empty() {
                                return;
                            }
                            let all_text = parts
                                .iter()
                                .all(|p| p.get("type").and_then(Value::as_str) == Some("text"));
                            if all_text {
                                let joined = parts
                                    .iter()
                                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                messages.push(json!({ "role": "user", "content": joined }));
                            } else {
                                messages.push(json!({
                                    "role": "user",
                                    "content": std::mem::take(parts)
                                }));
                            }
                            parts.clear();
                        };

                        for blk in blks {
                            let Some(bo) = blk.as_object() else {
                                continue;
                            };
                            match bo.get("type").and_then(Value::as_str).unwrap_or("") {
                                "text" => {
                                    if let Some(t) = bo.get("text").and_then(Value::as_str) {
                                        if !t.is_empty() {
                                            parts.push(json!({ "type": "text", "text": t }));
                                        }
                                    }
                                }
                                "image" => {
                                    if let Some(src) = bo.get("source").and_then(Value::as_object) {
                                        let st = src.get("type").and_then(Value::as_str).unwrap_or("");
                                        if st == "base64" {
                                            if let Some(data) = src.get("data").and_then(Value::as_str) {
                                                let mime = src
                                                    .get("media_type")
                                                    .and_then(Value::as_str)
                                                    .unwrap_or("image/png");
                                                parts.push(json!({
                                                    "type": "image_url",
                                                    "image_url": { "url": format!("data:{mime};base64,{data}") }
                                                }));
                                            }
                                        } else if st == "url" {
                                            if let Some(url) = src.get("url").and_then(Value::as_str) {
                                                parts.push(json!({
                                                    "type": "image_url",
                                                    "image_url": { "url": url }
                                                }));
                                            }
                                        }
                                    }
                                }
                                "document" => {
                                    if let Some(src) = bo.get("source").and_then(Value::as_object) {
                                        if src.get("type").and_then(Value::as_str) == Some("text") {
                                            if let Some(t) = src.get("data").and_then(Value::as_str) {
                                                parts.push(json!({ "type": "text", "text": t }));
                                            }
                                        }
                                    }
                                }
                                "tool_result" => {
                                    flush_user(&mut parts, &mut messages);
                                    let call_id = normalize_call_id(
                                        bo.get("tool_use_id").and_then(Value::as_str),
                                    );
                                    let content_str = match bo.get("content") {
                                        Some(Value::String(s)) => s.clone(),
                                        Some(Value::Array(arr)) => arr
                                            .iter()
                                            .filter_map(|p| p.get("text").and_then(Value::as_str))
                                            .collect::<Vec<_>>()
                                            .join("\n"),
                                        Some(other) => other.to_string(),
                                        None => "(ok)".to_string(),
                                    };
                                    messages.push(json!({
                                        "role": "tool",
                                        "tool_call_id": call_id,
                                        "content": if content_str.is_empty() { "(ok)".to_string() } else { content_str }
                                    }));
                                }
                                _ => {}
                            }
                        }
                        flush_user(&mut parts, &mut messages);
                    } else {
                        let mut text_parts = Vec::new();
                        let mut tool_calls = Vec::new();
                        for blk in blks {
                            let Some(bo) = blk.as_object() else {
                                continue;
                            };
                            match bo.get("type").and_then(Value::as_str).unwrap_or("") {
                                "text" => {
                                    if let Some(t) = bo.get("text").and_then(Value::as_str) {
                                        if !t.is_empty() {
                                            text_parts.push(t.to_string());
                                        }
                                    }
                                }
                                "tool_use" => {
                                    let id = normalize_call_id(bo.get("id").and_then(Value::as_str));
                                    let name = bo.get("name").and_then(Value::as_str).unwrap_or("tool");
                                    let wire = tool_codec.to_wire_name(name);
                                    let args = match bo.get("input") {
                                        Some(Value::String(s)) => s.clone(),
                                        Some(v) => v.to_string(),
                                        None => "{}".to_string(),
                                    };
                                    tool_calls.push(json!({
                                        "id": id,
                                        "type": "function",
                                        "function": {
                                            "name": wire,
                                            "arguments": args
                                        }
                                    }));
                                }
                                _ => {}
                            }
                        }
                        let mut msg_map = Map::new();
                        msg_map.insert("role".to_string(), Value::String("assistant".to_string()));
                        if !text_parts.is_empty() {
                            msg_map.insert(
                                "content".to_string(),
                                Value::String(text_parts.join("\n")),
                            );
                        } else if !tool_calls.is_empty() {
                            msg_map.insert("content".to_string(), Value::Null);
                        }
                        if !tool_calls.is_empty() {
                            msg_map.insert("tool_calls".to_string(), Value::Array(tool_calls));
                        }
                        if msg_map.contains_key("content") || msg_map.contains_key("tool_calls") {
                            messages.push(Value::Object(msg_map));
                        }
                    }
                }
                _ => {}
            }
        }
    }

    if messages.is_empty() {
        messages.push(json!({ "role": "user", "content": "Hello" }));
    }

    let mut tools = Vec::new();
    if let Some(raw_tools) = body.get("tools").and_then(Value::as_array) {
        for t in raw_tools {
            let Some(obj) = t.as_object() else {
                continue;
            };
            let Some(name) = obj.get("name").and_then(Value::as_str) else {
                continue;
            };
            if name == "web_search" && !obj.contains_key("input_schema") {
                continue;
            }
            let wire = tool_codec.to_wire_name(name);
            let params = sanitize_json_schema(obj.get("input_schema").unwrap_or(&Value::Null));
            tools.push(json!({
                "type": "function",
                "function": {
                    "name": wire,
                    "description": obj.get("description").and_then(Value::as_str).unwrap_or(""),
                    "parameters": params
                }
            }));
        }
    }

    let is_stream = body.get("stream").and_then(Value::as_bool).unwrap_or(false);
    let max_tokens = body
        .get("max_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(16384)
        .clamp(16, 65536);

    let msgs_val = Value::Array(messages);
    let msgs_len = msgs_val.to_string().len();

    let mut payload = Map::new();
    payload.insert("model".to_string(), Value::String(upstream_model.to_string()));
    payload.insert("messages".to_string(), msgs_val);
    payload.insert("max_tokens".to_string(), json!(max_tokens));
    payload.insert("stream".to_string(), Value::Bool(is_stream));
    if is_stream {
        payload.insert("stream_options".to_string(), json!({ "include_usage": true }));
    }
    if let Some(t) = body.get("temperature") {
        payload.insert("temperature".to_string(), t.clone());
    }
    if let Some(p) = body.get("top_p") {
        payload.insert("top_p".to_string(), p.clone());
    }
    if let Some(stops) = body.get("stop_sequences").and_then(Value::as_array) {
        if !stops.is_empty() {
            payload.insert("stop".to_string(), Value::Array(stops.clone()));
        }
    }

    let tools_non_empty = !tools.is_empty();
    if tools_non_empty {
        payload.insert("tools".to_string(), Value::Array(tools));
        if let Some(tc) = body.get("tool_choice") {
            match tc {
                Value::Object(o) => match o.get("type").and_then(Value::as_str).unwrap_or("") {
                    "auto" => {
                        payload.insert("tool_choice".to_string(), json!("auto"));
                    }
                    "any" => {
                        payload.insert("tool_choice".to_string(), json!("required"));
                    }
                    "none" => {
                        payload.insert("tool_choice".to_string(), json!("none"));
                    }
                    "tool" => {
                        if let Some(n) = o.get("name").and_then(Value::as_str) {
                            let wire = tool_codec.to_wire_name(n);
                            payload.insert(
                                "tool_choice".to_string(),
                                json!({ "type": "function", "function": { "name": wire } }),
                            );
                        }
                    }
                    _ => {}
                },
                Value::String(s) => {
                    payload.insert("tool_choice".to_string(), Value::String(s.clone()));
                }
                _ => {}
            }
        }
    }

    ConvertedChatRequest {
        payload: Value::Object(payload),
        upstream_model: upstream_model.to_string(),
        requested_model,
        tool_codec,
        is_heavy_request: tools_non_empty || msgs_len > 30_000,
    }
}

pub fn extract_chat_usage_as_anthropic(resp_json: &Value) -> Value {
    let Some(u) = resp_json.get("usage").and_then(Value::as_object) else {
        return json!({
            "input_tokens": 0,
            "cache_creation_input_tokens": 0,
            "cache_read_input_tokens": 0,
            "output_tokens": 0
        });
    };
    let prompt_total = u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0);
    let cached = u
        .get("prompt_tokens_details")
        .and_then(|d| d.get("cached_tokens"))
        .and_then(Value::as_u64)
        .or_else(|| u.get("prompt_cache_hit_tokens").and_then(Value::as_u64))
        .unwrap_or(0);
    let output_tokens = u
        .get("completion_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let uncached = prompt_total.saturating_sub(cached);
    json!({
        "input_tokens": uncached,
        "cache_creation_input_tokens": 0,
        "cache_read_input_tokens": cached,
        "output_tokens": output_tokens
    })
}

pub fn convert_chat_json_to_anthropic(
    resp_json: &Value,
    requested_model: &str,
    tool_codec: Option<&ToolNameCodec>,
) -> Value {
    let mut content = Vec::new();
    let mut has_tool_use = false;

    let choice = resp_json
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|a| a.first());
    let msg = choice.and_then(|c| c.get("message"));

    if let Some(m) = msg {
        if let Some(reasoning) = m
            .get("reasoning_content")
            .or_else(|| m.get("reasoning"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
            content.push(json!({
                "type": "thinking",
                "thinking": reasoning,
                "signature": format!("sig_crb_{}", Uuid::new_v4().simple())
            }));
        }
        if let Some(txt) = m.get("content").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            content.push(json!({ "type": "text", "text": txt }));
        }
        if let Some(tcs) = m.get("tool_calls").and_then(Value::as_array) {
            for tc in tcs {
                has_tool_use = true;
                let id = normalize_call_id(tc.get("id").and_then(Value::as_str));
                let wire = tc
                    .get("function")
                    .and_then(|f| f.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("tool");
                let orig = tool_codec.map(|c| c.to_original_name(wire)).unwrap_or(wire);
                let args_str = tc
                    .get("function")
                    .and_then(|f| f.get("arguments"))
                    .and_then(Value::as_str)
                    .unwrap_or("{}");
                let input = serde_json::from_str::<Value>(args_str)
                    .ok()
                    .filter(Value::is_object)
                    .unwrap_or_else(|| json!({}));
                content.push(json!({
                    "type": "tool_use",
                    "id": id,
                    "name": orig,
                    "input": input
                }));
            }
        }
    }

    let finish = choice
        .and_then(|c| c.get("finish_reason"))
        .and_then(Value::as_str)
        .unwrap_or("stop");
    let stop_reason = if has_tool_use || finish == "tool_calls" {
        "tool_use"
    } else if finish == "length" {
        "max_tokens"
    } else {
        "end_turn"
    };

    let raw_id = resp_json
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("chat");

    json!({
        "id": format!("msg_{}", raw_id.trim_start_matches("chatcmpl-")),
        "type": "message",
        "role": "assistant",
        "model": requested_model,
        "content": content,
        "stop_reason": stop_reason,
        "stop_sequence": Value::Null,
        "usage": extract_chat_usage_as_anthropic(resp_json)
    })
}

struct ChatToolStreamState {
    block_index: usize,
    emitted_args: bool,
    closed: bool,
}

pub struct ChatToAnthropicStreamProcessor {
    requested_model: String,
    tool_codec: ToolNameCodec,
    started: bool,
    finished: bool,
    next_index: usize,
    thinking_index: Option<usize>,
    thinking_closed: bool,
    text_index: Option<usize>,
    text_closed: bool,
    tools: HashMap<u64, ChatToolStreamState>,
    tool_order: Vec<u64>,
    has_tool_use: bool,
    finish_reason: Option<String>,
    last_usage: Value,
}

impl ChatToAnthropicStreamProcessor {
    pub fn new(requested_model: String, tool_codec: ToolNameCodec) -> Self {
        Self {
            requested_model,
            tool_codec,
            started: false,
            finished: false,
            next_index: 0,
            thinking_index: None,
            thinking_closed: false,
            text_index: None,
            text_closed: false,
            tools: HashMap::new(),
            tool_order: Vec::new(),
            has_tool_use: false,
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

    fn ensure_started(&mut self, id: Option<&str>, out: &mut Vec<(String, Value)>) {
        if self.started {
            return;
        }
        self.started = true;
        let clean = id
            .map(|s| s.trim_start_matches("chatcmpl-").to_string())
            .unwrap_or_else(|| Uuid::new_v4().simple().to_string());
        out.push((
            "message_start".to_string(),
            json!({
                "type": "message_start",
                "message": {
                    "id": format!("msg_{clean}"),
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
                out.push((
                    "content_block_delta".to_string(),
                    json!({
                        "type": "content_block_delta",
                        "index": idx,
                        "delta": { "type": "signature_delta", "signature": format!("sig_crb_{}", Uuid::new_v4().simple()) }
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

    pub fn handle_chat_chunk(&mut self, chunk: &Value) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        if self.finished {
            return out;
        }
        self.ensure_started(chunk.get("id").and_then(Value::as_str), &mut out);

        if chunk.get("usage").is_some_and(Value::is_object) {
            self.last_usage = extract_chat_usage_as_anthropic(chunk);
        }

        let Some(choice) = chunk
            .get("choices")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
        else {
            return out;
        };

        if let Some(fr) = choice.get("finish_reason").and_then(Value::as_str) {
            if !fr.is_empty() {
                self.finish_reason = Some(fr.to_string());
            }
        }

        let Some(delta) = choice.get("delta").and_then(Value::as_object) else {
            return out;
        };

        if let Some(r) = delta
            .get("reasoning_content")
            .or_else(|| delta.get("reasoning"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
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
                    "delta": { "type": "thinking_delta", "thinking": r }
                }),
            ));
        }

        if let Some(txt) = delta
            .get("content")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        {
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

        if let Some(tcs) = delta.get("tool_calls").and_then(Value::as_array) {
            self.close_thinking(&mut out);
            self.close_text(&mut out);
            for tc in tcs {
                let tc_idx = tc.get("index").and_then(Value::as_u64).unwrap_or(0);
                if !self.tools.contains_key(&tc_idx) {
                    self.has_tool_use = true;
                    let block_idx = self.next_index;
                    self.next_index += 1;
                    let call_id = normalize_call_id(tc.get("id").and_then(Value::as_str));
                    let wire = tc
                        .get("function")
                        .and_then(|f| f.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or("tool");
                    let orig = self.tool_codec.to_original_name(wire).to_string();
                    self.tool_order.push(tc_idx);
                    self.tools.insert(
                        tc_idx,
                        ChatToolStreamState {
                            block_index: block_idx,
                            emitted_args: false,
                            closed: false,
                        },
                    );
                    out.push((
                        "content_block_start".to_string(),
                        json!({
                            "type": "content_block_start",
                            "index": block_idx,
                            "content_block": {
                                "type": "tool_use",
                                "id": call_id,
                                "name": orig,
                                "input": {}
                            }
                        }),
                    ));
                }
                if let Some(args) = tc
                    .get("function")
                    .and_then(|f| f.get("arguments"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                {
                    if let Some(st) = self.tools.get_mut(&tc_idx) {
                        st.emitted_args = true;
                        out.push((
                            "content_block_delta".to_string(),
                            json!({
                                "type": "content_block_delta",
                                "index": st.block_index,
                                "delta": { "type": "input_json_delta", "partial_json": args }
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

        for tc_idx in self.tool_order.clone() {
            if let Some(st) = self.tools.get_mut(&tc_idx) {
                if !st.closed {
                    if !st.emitted_args {
                        st.emitted_args = true;
                        out.push((
                            "content_block_delta".to_string(),
                            json!({
                                "type": "content_block_delta",
                                "index": st.block_index,
                                "delta": { "type": "input_json_delta", "partial_json": "{}" }
                            }),
                        ));
                    }
                    st.closed = true;
                    out.push((
                        "content_block_stop".to_string(),
                        json!({ "type": "content_block_stop", "index": st.block_index }),
                    ));
                }
            }
        }

        let stop_reason = if self.has_tool_use || self.finish_reason.as_deref() == Some("tool_calls") {
            "tool_use"
        } else if self.finish_reason.as_deref() == Some("length") {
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

/// Converts an inbound OpenAI `/v1/chat/completions` request -> canonical Anthropic Messages request.
pub fn convert_chat_to_anthropic_request(body: &Value) -> Value {
    let mut out = Map::new();
    let model = body.get("model").and_then(Value::as_str).unwrap_or("");
    out.insert("model".to_string(), Value::String(model.to_string()));
    out.insert(
        "stream".to_string(),
        Value::Bool(body.get("stream").and_then(Value::as_bool).unwrap_or(false)),
    );
    let max_tokens = body
        .get("max_completion_tokens")
        .or_else(|| body.get("max_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(16384);
    out.insert("max_tokens".to_string(), json!(max_tokens));

    if let Some(t) = body.get("temperature") {
        out.insert("temperature".to_string(), t.clone());
    }
    if let Some(p) = body.get("top_p") {
        out.insert("top_p".to_string(), p.clone());
    }
    if let Some(eff) = body.get("reasoning_effort").and_then(Value::as_str) {
        out.insert("output_config".to_string(), json!({ "effort": eff }));
    }

    let mut system_parts = Vec::new();
    let mut messages = Vec::new();
    if let Some(raw_msgs) = body.get("messages").and_then(Value::as_array) {
        for m in raw_msgs {
            let role = m.get("role").and_then(Value::as_str).unwrap_or("user");
            if role == "system" || role == "developer" {
                match m.get("content") {
                    Some(Value::String(s)) => system_parts.push(s.clone()),
                    Some(Value::Array(arr)) => {
                        for p in arr {
                            if let Some(t) = p.get("text").and_then(Value::as_str) {
                                system_parts.push(t.to_string());
                            }
                        }
                    }
                    _ => {}
                }
                continue;
            }
            if role == "tool" {
                let id = normalize_call_id(m.get("tool_call_id").and_then(Value::as_str));
                let text = m
                    .get("content")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| m.get("content").map(Value::to_string).unwrap_or_default());
                messages.push(json!({
                    "role": "user",
                    "content": [{ "type": "tool_result", "tool_use_id": id, "content": text }]
                }));
                continue;
            }

            let anth_role = if role == "assistant" { "assistant" } else { "user" };
            let mut blks = Vec::new();
            match m.get("content") {
                Some(Value::String(s)) if !s.is_empty() => {
                    blks.push(json!({ "type": "text", "text": s }));
                }
                Some(Value::Array(arr)) => {
                    for p in arr {
                        match p.get("type").and_then(Value::as_str).unwrap_or("") {
                            "text" => {
                                if let Some(t) = p.get("text").and_then(Value::as_str) {
                                    blks.push(json!({ "type": "text", "text": t }));
                                }
                            }
                            "image_url" => {
                                if let Some(url) = p
                                    .get("image_url")
                                    .and_then(|u| u.get("url"))
                                    .and_then(Value::as_str)
                                {
                                    if let Some(rest) = url.strip_prefix("data:") {
                                        if let Some((meta, data)) = rest.split_once(";base64,") {
                                            blks.push(json!({
                                                "type": "image",
                                                "source": { "type": "base64", "media_type": meta, "data": data }
                                            }));
                                        }
                                    } else {
                                        blks.push(json!({
                                            "type": "image",
                                            "source": { "type": "url", "url": url }
                                        }));
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            if let Some(tcs) = m.get("tool_calls").and_then(Value::as_array) {
                for tc in tcs {
                    let id = normalize_call_id(tc.get("id").and_then(Value::as_str));
                    let name = tc
                        .get("function")
                        .and_then(|f| f.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or("tool");
                    let args_s = tc
                        .get("function")
                        .and_then(|f| f.get("arguments"))
                        .and_then(Value::as_str)
                        .unwrap_or("{}");
                    let input = serde_json::from_str::<Value>(args_s).unwrap_or_else(|_| json!({}));
                    blks.push(json!({
                        "type": "tool_use",
                        "id": id,
                        "name": name,
                        "input": input
                    }));
                }
            }
            if !blks.is_empty() {
                messages.push(json!({ "role": anth_role, "content": blks }));
            }
        }
    }

    if !system_parts.is_empty() {
        out.insert("system".to_string(), Value::String(system_parts.join("\n\n")));
    }
    out.insert("messages".to_string(), Value::Array(messages));

    if let Some(raw_tools) = body.get("tools").and_then(Value::as_array) {
        let mut anth_tools = Vec::new();
        for t in raw_tools {
            if let Some(f) = t.get("function").and_then(Value::as_object) {
                if let Some(name) = f.get("name").and_then(Value::as_str) {
                    anth_tools.push(json!({
                        "name": name,
                        "description": f.get("description").and_then(Value::as_str).unwrap_or(""),
                        "input_schema": f.get("parameters").cloned().unwrap_or_else(|| json!({ "type": "object", "properties": {} }))
                    }));
                }
            }
        }
        if !anth_tools.is_empty() {
            out.insert("tools".to_string(), Value::Array(anth_tools));
        }
    }

    Value::Object(out)
}

/// Converts canonical Anthropic JSON response -> standard OpenAI `/v1/chat/completions` JSON response.
pub fn convert_anthropic_json_to_chat_response(anth: &Value, model: &str) -> Value {
    let mut text_parts = Vec::new();
    let mut reasoning_parts = Vec::new();
    let mut tool_calls = Vec::new();

    if let Some(content) = anth.get("content").and_then(Value::as_array) {
        for blk in content {
            match blk.get("type").and_then(Value::as_str).unwrap_or("") {
                "thinking" => {
                    if let Some(t) = blk.get("thinking").and_then(Value::as_str) {
                        reasoning_parts.push(t.to_string());
                    }
                }
                "text" => {
                    if let Some(t) = blk.get("text").and_then(Value::as_str) {
                        text_parts.push(t.to_string());
                    }
                }
                "tool_use" => {
                    tool_calls.push(json!({
                        "id": blk.get("id").and_then(Value::as_str).unwrap_or("call_1"),
                        "type": "function",
                        "function": {
                            "name": blk.get("name").and_then(Value::as_str).unwrap_or("tool"),
                            "arguments": blk.get("input").cloned().unwrap_or_else(|| json!({})).to_string()
                        }
                    }));
                }
                _ => {}
            }
        }
    }

    let mut message = Map::new();
    message.insert("role".to_string(), json!("assistant"));
    message.insert(
        "content".to_string(),
        if text_parts.is_empty() && !tool_calls.is_empty() {
            Value::Null
        } else {
            Value::String(text_parts.join(""))
        },
    );
    if !reasoning_parts.is_empty() {
        message.insert(
            "reasoning_content".to_string(),
            Value::String(reasoning_parts.join("\n")),
        );
    }
    if !tool_calls.is_empty() {
        message.insert("tool_calls".to_string(), Value::Array(tool_calls));
    }

    let finish_reason = match anth.get("stop_reason").and_then(Value::as_str) {
        Some("tool_use") => "tool_calls",
        Some("max_tokens") => "length",
        _ => "stop",
    };

    let u = anth.get("usage");
    let in_tok = u.and_then(|x| x.get("input_tokens")).and_then(Value::as_u64).unwrap_or(0);
    let cached = u
        .and_then(|x| x.get("cache_read_input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let out_tok = u.and_then(|x| x.get("output_tokens")).and_then(Value::as_u64).unwrap_or(0);

    json!({
        "id": format!("chatcmpl-{}", Uuid::new_v4().simple()),
        "object": "chat.completion",
        "created": chrono::Utc::now().timestamp(),
        "model": model,
        "choices": [{
            "index": 0,
            "message": Value::Object(message),
            "finish_reason": finish_reason
        }],
        "usage": {
            "prompt_tokens": in_tok + cached,
            "completion_tokens": out_tok,
            "total_tokens": in_tok + cached + out_tok,
            "prompt_tokens_details": { "cached_tokens": cached }
        }
    })
}

pub struct AnthropicToChatStreamAdapter {
    id: String,
    model: String,
    created: i64,
    sent_role: bool,
    tool_index: usize,
    active_tool: bool,
}

impl AnthropicToChatStreamAdapter {
    pub fn new(model: String) -> Self {
        Self {
            id: format!("chatcmpl-{}", Uuid::new_v4().simple()),
            model,
            created: chrono::Utc::now().timestamp(),
            sent_role: false,
            tool_index: 0,
            active_tool: false,
        }
    }

    fn make_chunk(&mut self, mut delta: Map<String, Value>, finish_reason: Option<&str>) -> Value {
        if !self.sent_role && !delta.is_empty() {
            self.sent_role = true;
            delta.insert("role".to_string(), json!("assistant"));
        }
        json!({
            "id": self.id,
            "object": "chat.completion.chunk",
            "created": self.created,
            "model": self.model,
            "choices": [{
                "index": 0,
                "delta": Value::Object(delta),
                "finish_reason": finish_reason
            }]
        })
    }

    pub fn handle_anthropic_event(&mut self, event_name: &str, data: &Value) -> Vec<Value> {
        let mut out = Vec::new();
        match event_name {
            "content_block_start" => {
                if let Some(cb) = data.get("content_block") {
                    if cb.get("type").and_then(Value::as_str) == Some("tool_use") {
                        self.active_tool = true;
                        let mut d = Map::new();
                        d.insert(
                            "tool_calls".to_string(),
                            json!([{
                                "index": self.tool_index,
                                "id": cb.get("id").and_then(Value::as_str).unwrap_or("call_1"),
                                "type": "function",
                                "function": {
                                    "name": cb.get("name").and_then(Value::as_str).unwrap_or("tool"),
                                    "arguments": ""
                                }
                            }]),
                        );
                        out.push(self.make_chunk(d, None));
                    }
                }
            }
            "content_block_delta" => {
                if let Some(delta) = data.get("delta") {
                    match delta.get("type").and_then(Value::as_str).unwrap_or("") {
                        "thinking_delta" => {
                            if let Some(t) = delta.get("thinking").and_then(Value::as_str) {
                                let mut d = Map::new();
                                d.insert("reasoning_content".to_string(), json!(t));
                                out.push(self.make_chunk(d, None));
                            }
                        }
                        "text_delta" => {
                            if let Some(t) = delta.get("text").and_then(Value::as_str) {
                                let mut d = Map::new();
                                d.insert("content".to_string(), json!(t));
                                out.push(self.make_chunk(d, None));
                            }
                        }
                        "input_json_delta" => {
                            if let Some(pj) = delta.get("partial_json").and_then(Value::as_str) {
                                let mut d = Map::new();
                                d.insert(
                                    "tool_calls".to_string(),
                                    json!([{
                                        "index": self.tool_index,
                                        "function": { "arguments": pj }
                                    }]),
                                );
                                out.push(self.make_chunk(d, None));
                            }
                        }
                        _ => {}
                    }
                }
            }
            "content_block_stop" => {
                if self.active_tool {
                    self.active_tool = false;
                    self.tool_index += 1;
                }
            }
            "message_delta" => {
                let fr = match data
                    .get("delta")
                    .and_then(|d| d.get("stop_reason"))
                    .and_then(Value::as_str)
                {
                    Some("tool_use") => "tool_calls",
                    Some("max_tokens") => "length",
                    _ => "stop",
                };
                out.push(self.make_chunk(Map::new(), Some(fr)));
                if let Some(u) = data.get("usage") {
                    let in_tok = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
                    let cached = u
                        .get("cache_read_input_tokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0);
                    let out_tok = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
                    out.push(json!({
                        "id": self.id,
                        "object": "chat.completion.chunk",
                        "created": self.created,
                        "model": self.model,
                        "choices": [],
                        "usage": {
                            "prompt_tokens": in_tok + cached,
                            "completion_tokens": out_tok,
                            "total_tokens": in_tok + cached + out_tok,
                            "prompt_tokens_details": { "cached_tokens": cached }
                        }
                    }));
                }
            }
            _ => {}
        }
        out
    }
}

/// Converts an inbound OpenAI Responses API request -> canonical Anthropic Messages request
/// (enabling DeepSeek Harness / Responses clients to seamlessly call Gemini Native or Chat providers!).
pub fn convert_responses_to_anthropic_request(body: &Value) -> Value {
    let mut out = Map::new();
    let model = body.get("model").and_then(Value::as_str).unwrap_or("");
    out.insert("model".to_string(), Value::String(model.to_string()));
    out.insert(
        "stream".to_string(),
        Value::Bool(body.get("stream").and_then(Value::as_bool).unwrap_or(false)),
    );
    let max_out = body
        .get("max_output_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(16384);
    out.insert("max_tokens".to_string(), json!(max_out));

    if let Some(inst) = body.get("instructions").and_then(Value::as_str) {
        if !inst.is_empty() {
            out.insert("system".to_string(), Value::String(inst.to_string()));
        }
    }
    if let Some(eff) = body
        .get("reasoning")
        .and_then(|r| r.get("effort"))
        .and_then(Value::as_str)
    {
        out.insert("output_config".to_string(), json!({ "effort": eff }));
    }

    let mut messages = Vec::new();
    match body.get("input") {
        Some(Value::String(s)) => {
            messages.push(json!({ "role": "user", "content": s }));
        }
        Some(Value::Array(items)) => {
            for item in items {
                let typ = item.get("type").and_then(Value::as_str).unwrap_or("");
                if typ == "function_call" {
                    let call_id = normalize_call_id(item.get("call_id").and_then(Value::as_str));
                    let name = item.get("name").and_then(Value::as_str).unwrap_or("tool");
                    let args_s = item
                        .get("arguments")
                        .and_then(Value::as_str)
                        .unwrap_or("{}");
                    let input = serde_json::from_str::<Value>(args_s).unwrap_or_else(|_| json!({}));
                    messages.push(json!({
                        "role": "assistant",
                        "content": [{ "type": "tool_use", "id": call_id, "name": name, "input": input }]
                    }));
                    continue;
                }
                if typ == "function_call_output" {
                    let call_id = normalize_call_id(item.get("call_id").and_then(Value::as_str));
                    let output = item.get("output").and_then(Value::as_str).unwrap_or("(ok)");
                    messages.push(json!({
                        "role": "user",
                        "content": [{ "type": "tool_result", "tool_use_id": call_id, "content": output }]
                    }));
                    continue;
                }
                let role = item.get("role").and_then(Value::as_str).unwrap_or("user");
                let anth_role = if role == "assistant" { "assistant" } else { "user" };
                let mut blks = Vec::new();
                match item.get("content") {
                    Some(Value::String(s)) if !s.is_empty() => {
                        blks.push(json!({ "type": "text", "text": s }));
                    }
                    Some(Value::Array(parts)) => {
                        for p in parts {
                            match p.get("type").and_then(Value::as_str).unwrap_or("") {
                                "input_text" | "output_text" | "text" => {
                                    if let Some(t) = p.get("text").and_then(Value::as_str) {
                                        blks.push(json!({ "type": "text", "text": t }));
                                    }
                                }
                                "input_image" => {
                                    if let Some(url) = p.get("image_url").and_then(Value::as_str) {
                                        if let Some(rest) = url.strip_prefix("data:") {
                                            if let Some((meta, data)) = rest.split_once(";base64,")
                                            {
                                                blks.push(json!({
                                                    "type": "image",
                                                    "source": { "type": "base64", "media_type": meta, "data": data }
                                                }));
                                            }
                                        } else {
                                            blks.push(json!({
                                                "type": "image",
                                                "source": { "type": "url", "url": url }
                                            }));
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
                if !blks.is_empty() {
                    messages.push(json!({ "role": anth_role, "content": blks }));
                }
            }
        }
        _ => {}
    }
    out.insert("messages".to_string(), Value::Array(messages));

    if let Some(tools) = body.get("tools").and_then(Value::as_array) {
        let mut anth_tools = Vec::new();
        for t in tools {
            if t.get("type").and_then(Value::as_str) == Some("function") {
                if let Some(name) = t.get("name").and_then(Value::as_str) {
                    anth_tools.push(json!({
                        "name": name,
                        "description": t.get("description").and_then(Value::as_str).unwrap_or(""),
                        "input_schema": t.get("parameters").cloned().unwrap_or_else(|| json!({ "type": "object", "properties": {} }))
                    }));
                }
            }
        }
        if !anth_tools.is_empty() {
            out.insert("tools".to_string(), Value::Array(anth_tools));
        }
    }

    Value::Object(out)
}

/// Converts canonical Anthropic JSON response -> OpenAI Responses API JSON object.
pub fn convert_anthropic_json_to_responses(anth: &Value, model: &str) -> Value {
    let mut output = Vec::new();
    let mut all_text = String::new();
    if let Some(content) = anth.get("content").and_then(Value::as_array) {
        for blk in content {
            match blk.get("type").and_then(Value::as_str).unwrap_or("") {
                "thinking" => {
                    if let Some(t) = blk.get("thinking").and_then(Value::as_str) {
                        output.push(json!({
                            "id": format!("rs_{}", Uuid::new_v4().simple()),
                            "type": "reasoning",
                            "summary": [{ "type": "summary_text", "text": t }]
                        }));
                    }
                }
                "text" => {
                    if let Some(t) = blk.get("text").and_then(Value::as_str) {
                        all_text.push_str(t);
                        output.push(json!({
                            "id": format!("msg_{}", Uuid::new_v4().simple()),
                            "type": "message",
                            "role": "assistant",
                            "status": "completed",
                            "content": [{ "type": "output_text", "text": t }]
                        }));
                    }
                }
                "tool_use" => {
                    output.push(json!({
                        "id": format!("fc_{}", Uuid::new_v4().simple()),
                        "type": "function_call",
                        "call_id": blk.get("id").and_then(Value::as_str).unwrap_or("call_1"),
                        "name": blk.get("name").and_then(Value::as_str).unwrap_or("tool"),
                        "arguments": blk.get("input").cloned().unwrap_or_else(|| json!({})).to_string(),
                        "status": "completed"
                    }));
                }
                _ => {}
            }
        }
    }

    let u = anth.get("usage");
    let in_tok = u.and_then(|x| x.get("input_tokens")).and_then(Value::as_u64).unwrap_or(0);
    let cached = u
        .and_then(|x| x.get("cache_read_input_tokens"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let out_tok = u.and_then(|x| x.get("output_tokens")).and_then(Value::as_u64).unwrap_or(0);

    json!({
        "id": format!("resp_{}", Uuid::new_v4().simple()),
        "object": "response",
        "status": if anth.get("stop_reason").and_then(Value::as_str) == Some("max_tokens") { "incomplete" } else { "completed" },
        "model": model,
        "output": output,
        "output_text": all_text,
        "usage": {
            "input_tokens": in_tok + cached,
            "output_tokens": out_tok,
            "total_tokens": in_tok + cached + out_tok,
            "input_tokens_details": { "cached_tokens": cached }
        }
    })
}

/// Converts Anthropic SSE events -> OpenAI Responses SSE events (`response.created`, `response.output_text.delta`, etc.).
pub struct AnthropicToResponsesStreamAdapter {
    resp_id: String,
    model: String,
    started: bool,
    output_index: usize,
    active_kind: Option<String>,
    active_item_id: String,
    active_call_id: String,
    active_tool_name: String,
    active_tool_args: String,
    active_text: String,
    active_thinking: String,
}

impl AnthropicToResponsesStreamAdapter {
    pub fn new(model: String) -> Self {
        Self {
            resp_id: format!("resp_{}", Uuid::new_v4().simple()),
            model,
            started: false,
            output_index: 0,
            active_kind: None,
            active_item_id: String::new(),
            active_call_id: String::new(),
            active_tool_name: String::new(),
            active_tool_args: String::new(),
            active_text: String::new(),
            active_thinking: String::new(),
        }
    }

    fn ensure_started(&mut self, out: &mut Vec<(String, Value)>) {
        if self.started {
            return;
        }
        self.started = true;
        out.push((
            "response.created".to_string(),
            json!({
                "type": "response.created",
                "response": {
                    "id": self.resp_id,
                    "object": "response",
                    "status": "in_progress",
                    "model": self.model,
                    "output": []
                }
            }),
        ));
    }

    pub fn handle_anthropic_event(&mut self, event_name: &str, data: &Value) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        self.ensure_started(&mut out);

        match event_name {
            "content_block_start" => {
                if let Some(cb) = data.get("content_block") {
                    let typ = cb.get("type").and_then(Value::as_str).unwrap_or("");
                    self.active_kind = Some(typ.to_string());
                    self.active_text.clear();
                    self.active_thinking.clear();
                    self.active_tool_args.clear();
                    match typ {
                        "thinking" => {
                            self.active_item_id = format!("rs_{}", Uuid::new_v4().simple());
                            out.push((
                                "response.output_item.added".to_string(),
                                json!({
                                    "type": "response.output_item.added",
                                    "output_index": self.output_index,
                                    "item": { "id": self.active_item_id, "type": "reasoning", "summary": [] }
                                }),
                            ));
                        }
                        "text" => {
                            self.active_item_id = format!("msg_{}", Uuid::new_v4().simple());
                            out.push((
                                "response.output_item.added".to_string(),
                                json!({
                                    "type": "response.output_item.added",
                                    "output_index": self.output_index,
                                    "item": { "id": self.active_item_id, "type": "message", "role": "assistant", "status": "in_progress", "content": [] }
                                }),
                            ));
                        }
                        "tool_use" => {
                            self.active_item_id = format!("fc_{}", Uuid::new_v4().simple());
                            self.active_call_id = cb
                                .get("id")
                                .and_then(Value::as_str)
                                .unwrap_or("call_1")
                                .to_string();
                            self.active_tool_name = cb
                                .get("name")
                                .and_then(Value::as_str)
                                .unwrap_or("tool")
                                .to_string();
                            out.push((
                                "response.output_item.added".to_string(),
                                json!({
                                    "type": "response.output_item.added",
                                    "output_index": self.output_index,
                                    "item": {
                                        "id": self.active_item_id,
                                        "type": "function_call",
                                        "call_id": self.active_call_id,
                                        "name": self.active_tool_name,
                                        "arguments": ""
                                    }
                                }),
                            ));
                        }
                        _ => {}
                    }
                }
            }
            "content_block_delta" => {
                if let Some(delta) = data.get("delta") {
                    match delta.get("type").and_then(Value::as_str).unwrap_or("") {
                        "thinking_delta" => {
                            if let Some(t) = delta.get("thinking").and_then(Value::as_str) {
                                self.active_thinking.push_str(t);
                                out.push((
                                    "response.reasoning_summary_text.delta".to_string(),
                                    json!({
                                        "type": "response.reasoning_summary_text.delta",
                                        "item_id": self.active_item_id,
                                        "output_index": self.output_index,
                                        "delta": t
                                    }),
                                ));
                            }
                        }
                        "text_delta" => {
                            if let Some(t) = delta.get("text").and_then(Value::as_str) {
                                self.active_text.push_str(t);
                                out.push((
                                    "response.output_text.delta".to_string(),
                                    json!({
                                        "type": "response.output_text.delta",
                                        "item_id": self.active_item_id,
                                        "output_index": self.output_index,
                                        "delta": t
                                    }),
                                ));
                            }
                        }
                        "input_json_delta" => {
                            if let Some(pj) = delta.get("partial_json").and_then(Value::as_str) {
                                self.active_tool_args.push_str(pj);
                                out.push((
                                    "response.function_call_arguments.delta".to_string(),
                                    json!({
                                        "type": "response.function_call_arguments.delta",
                                        "item_id": self.active_item_id,
                                        "output_index": self.output_index,
                                        "delta": pj
                                    }),
                                ));
                            }
                        }
                        _ => {}
                    }
                }
            }
            "content_block_stop" => {
                if let Some(kind) = self.active_kind.take() {
                    let item = match kind.as_str() {
                        "thinking" => json!({
                            "id": self.active_item_id,
                            "type": "reasoning",
                            "summary": [{ "type": "summary_text", "text": self.active_thinking }]
                        }),
                        "text" => json!({
                            "id": self.active_item_id,
                            "type": "message",
                            "role": "assistant",
                            "status": "completed",
                            "content": [{ "type": "output_text", "text": self.active_text }]
                        }),
                        "tool_use" => json!({
                            "id": self.active_item_id,
                            "type": "function_call",
                            "call_id": self.active_call_id,
                            "name": self.active_tool_name,
                            "arguments": self.active_tool_args,
                            "status": "completed"
                        }),
                        _ => json!({}),
                    };
                    out.push((
                        "response.output_item.done".to_string(),
                        json!({
                            "type": "response.output_item.done",
                            "output_index": self.output_index,
                            "item": item
                        }),
                    ));
                    self.output_index += 1;
                }
            }
            "message_delta" => {
                let u = data.get("usage");
                let in_tok = u.and_then(|x| x.get("input_tokens")).and_then(Value::as_u64).unwrap_or(0);
                let cached = u
                    .and_then(|x| x.get("cache_read_input_tokens"))
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let out_tok = u.and_then(|x| x.get("output_tokens")).and_then(Value::as_u64).unwrap_or(0);
                out.push((
                    "response.completed".to_string(),
                    json!({
                        "type": "response.completed",
                        "response": {
                            "id": self.resp_id,
                            "object": "response",
                            "status": "completed",
                            "model": self.model,
                            "usage": {
                                "input_tokens": in_tok + cached,
                                "output_tokens": out_tok,
                                "total_tokens": in_tok + cached + out_tok,
                                "input_tokens_details": { "cached_tokens": cached }
                            }
                        }
                    }),
                ));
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
    fn streams_deepseek_reasoning_text_and_tools_to_anthropic() {
        let mut codec = ToolNameCodec::default();
        let wire = codec.to_wire_name("search_code");
        let mut proc = ChatToAnthropicStreamProcessor::new("claude-sonnet-4-6".into(), codec);

        let mut evs = Vec::new();
        evs.extend(proc.handle_chat_chunk(&json!({
            "id": "chatcmpl-123",
            "choices": [{ "index": 0, "delta": { "reasoning_content": "Let me inspect..." } }]
        })));
        evs.extend(proc.handle_chat_chunk(&json!({
            "id": "chatcmpl-123",
            "choices": [{ "index": 0, "delta": { "content": "Found it!" } }]
        })));
        evs.extend(proc.handle_chat_chunk(&json!({
            "id": "chatcmpl-123",
            "choices": [{
                "index": 0,
                "delta": {
                    "tool_calls": [{
                        "index": 0,
                        "id": "call_abc",
                        "type": "function",
                        "function": { "name": wire, "arguments": "{\"q\":\"main\"}" }
                    }]
                },
                "finish_reason": "tool_calls"
            }],
            "usage": {
                "prompt_tokens": 250,
                "completion_tokens": 50,
                "prompt_tokens_details": { "cached_tokens": 100 }
            }
        })));
        evs.extend(proc.finalize());

        assert!(evs.iter().any(|(n, d)| n == "content_block_delta" && d["delta"]["type"] == "thinking_delta"));
        assert!(evs.iter().any(|(n, d)| n == "content_block_delta" && d["delta"]["type"] == "text_delta"));
        assert!(evs.iter().any(|(n, d)| n == "content_block_start" && d["content_block"]["name"] == "search_code"));
        let md = evs.iter().find(|(n, _)| n == "message_delta").unwrap();
        assert_eq!(md.1["usage"]["input_tokens"], 150);
        assert_eq!(md.1["usage"]["cache_read_input_tokens"], 100);
        assert_eq!(md.1["usage"]["output_tokens"], 50);
    }
}
