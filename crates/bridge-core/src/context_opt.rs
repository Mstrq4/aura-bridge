use crate::config::context_opt_file_path;
use crate::translator::{estimate_anthropic_input_tokens, estimate_responses_input_tokens};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ContextOptPreset {
    Off,
    #[default]
    Balanced,
    Aggressive,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextOptConfig {
    pub enabled: bool,
    pub preset: ContextOptPreset,
    pub deduplicate_tool_outputs: bool,
    pub prune_old_tool_results: bool,
    pub keep_recent_turns: usize,
    pub max_old_tool_result_chars: usize,
    pub max_single_tool_result_chars: usize,
    pub trim_whitespace: bool,
    pub slim_tool_schemas: bool,
    pub max_tool_desc_chars: usize,
    pub max_context_tokens: u64,
    pub smart_thinking_budget: bool,
    pub enforce_prompt_cache_breakpoints: bool,
}

impl ContextOptConfig {
    pub fn from_preset(preset: ContextOptPreset) -> Self {
        match preset {
            ContextOptPreset::Off => Self {
                enabled: false,
                preset: ContextOptPreset::Off,
                deduplicate_tool_outputs: false,
                prune_old_tool_results: false,
                keep_recent_turns: 12,
                max_old_tool_result_chars: 8000,
                max_single_tool_result_chars: 120_000,
                trim_whitespace: false,
                slim_tool_schemas: false,
                max_tool_desc_chars: 2000,
                max_context_tokens: 0,
                smart_thinking_budget: false,
                enforce_prompt_cache_breakpoints: true,
            },
            ContextOptPreset::Balanced | ContextOptPreset::Custom => Self {
                enabled: true,
                preset,
                deduplicate_tool_outputs: true,
                prune_old_tool_results: true,
                keep_recent_turns: 6,
                max_old_tool_result_chars: 1400,
                max_single_tool_result_chars: 45_000,
                trim_whitespace: true,
                slim_tool_schemas: true,
                max_tool_desc_chars: 600,
                max_context_tokens: 140_000,
                smart_thinking_budget: true,
                enforce_prompt_cache_breakpoints: true,
            },
            ContextOptPreset::Aggressive => Self {
                enabled: true,
                preset: ContextOptPreset::Aggressive,
                deduplicate_tool_outputs: true,
                prune_old_tool_results: true,
                keep_recent_turns: 3,
                max_old_tool_result_chars: 500,
                max_single_tool_result_chars: 16_000,
                trim_whitespace: true,
                slim_tool_schemas: true,
                max_tool_desc_chars: 220,
                max_context_tokens: 65_000,
                smart_thinking_budget: true,
                enforce_prompt_cache_breakpoints: true,
            },
        }
    }

    pub fn load_or_default() -> Self {
        let path = context_opt_file_path();
        if path.exists() {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_json::from_str::<ContextOptConfig>(&raw) {
                    return parsed;
                }
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = context_opt_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, content)
    }
}

impl Default for ContextOptConfig {
    fn default() -> Self {
        Self::from_preset(ContextOptPreset::Balanced)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizationReport {
    pub tokens_before: u64,
    pub tokens_after: u64,
    pub tokens_saved: u64,
    pub duplicates_deduped: usize,
    pub tool_results_pruned: usize,
    pub turns_compacted: usize,
    pub schemas_slimmed: usize,
    pub thinking_scaled_down: bool,
}

fn sha256_hex(s: &str) -> String {
    let mut h = Sha256::new();
    h.update(s.as_bytes());
    hex::encode(h.finalize())
}

/// Safe UTF-8 head+tail truncation by Unicode scalar count (never splits multi-byte Arabic/emoji).
pub fn head_tail_truncate(text: &str, max_chars: usize) -> (String, bool) {
    let total_chars = text.chars().count();
    if total_chars <= max_chars || max_chars < 120 {
        return (text.to_string(), false);
    }
    let head_len = (max_chars * 65) / 100;
    let tail_len = max_chars.saturating_sub(head_len).saturating_sub(90);
    let head: String = text.chars().take(head_len).collect();
    let tail: String = if tail_len > 0 {
        let skip = total_chars.saturating_sub(tail_len);
        text.chars().skip(skip).collect()
    } else {
        String::new()
    };
    let omitted = total_chars.saturating_sub(head_len + tail_len);
    let compact = if tail.is_empty() {
        format!("{head}\n[... AuraBridge Context Optimizer: trimmed {omitted} chars ...]")
    } else {
        format!("{head}\n\n[... AuraBridge Context Optimizer: trimmed {omitted} chars ...]\n\n{tail}")
    };
    (compact, true)
}

/// Collapses excessive blank lines & trailing spaces outside fenced code blocks.
pub fn compact_whitespace_safe(text: &str) -> String {
    if text.len() < 120 {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut in_fence = false;
    let mut consecutive_blank = 0usize;

    for (idx, line) in text.split('\n').enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        let trimmed_start = line.trim_start();
        if trimmed_start.starts_with("```") || trimmed_start.starts_with("~~~") {
            in_fence = !in_fence;
            consecutive_blank = 0;
            out.push_str(line.trim_end());
            continue;
        }
        if in_fence {
            out.push_str(line);
            continue;
        }
        let clean = line.trim_end();
        if clean.is_empty() {
            consecutive_blank += 1;
            if consecutive_blank <= 1 {
                // Keep at most 1 empty line (i.e. double newline paragraph separator)
            } else {
                // Undo the '\n' we just pushed so we don't accumulate extra blank lines
                out.pop();
            }
        } else {
            consecutive_blank = 0;
            out.push_str(clean);
        }
    }
    out
}

fn slim_schema_value(v: &mut Value, max_desc_chars: usize, count: &mut usize) {
    match v {
        Value::Object(map) => {
            for noisy in ["$comment", "examples", "example", "default_examples"] {
                if map.remove(noisy).is_some() {
                    *count += 1;
                }
            }
            if max_desc_chars > 0 {
                if let Some(Value::String(desc)) = map.get_mut("description") {
                    if desc.chars().count() > max_desc_chars {
                        let clipped: String = desc.chars().take(max_desc_chars).collect();
                        *desc = format!("{clipped}...");
                        *count += 1;
                    }
                }
            }
            for child in map.values_mut() {
                slim_schema_value(child, max_desc_chars, count);
            }
        }
        Value::Array(arr) => {
            for item in arr.iter_mut() {
                slim_schema_value(item, max_desc_chars, count);
            }
        }
        _ => {}
    }
}

fn extract_tool_result_text_mut(block: &mut serde_json::Map<String, Value>) -> Option<String> {
    match block.get("content") {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Array(arr)) => {
            // Only rewrite pure-text arrays so we preserve embedded images safely
            if arr
                .iter()
                .all(|p| p.get("type").and_then(Value::as_str) == Some("text"))
            {
                let joined = arr
                    .iter()
                    .filter_map(|p| p.get("text").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join("\n");
                Some(joined)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn set_tool_result_text(block: &mut serde_json::Map<String, Value>, new_text: String) {
    block.insert("content".to_string(), Value::String(new_text));
}

pub fn optimize_anthropic_request(
    body: &Value,
    cfg: &ContextOptConfig,
) -> (Value, OptimizationReport) {
    let tokens_before = estimate_anthropic_input_tokens(body);
    if !cfg.enabled || cfg.preset == ContextOptPreset::Off {
        return (
            body.clone(),
            OptimizationReport {
                tokens_before,
                tokens_after: tokens_before,
                ..OptimizationReport::default()
            },
        );
    }

    let mut out = body.clone();
    let mut report = OptimizationReport {
        tokens_before,
        ..OptimizationReport::default()
    };

    // 1. Whitespace normalization on system prompt
    if cfg.trim_whitespace {
        if let Some(sys) = out.get_mut("system") {
            match sys {
                Value::String(s) => *s = compact_whitespace_safe(s),
                Value::Array(arr) => {
                    for blk in arr.iter_mut() {
                        if let Some(Value::String(t)) = blk.get_mut("text") {
                            *t = compact_whitespace_safe(t);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // 2. Slim verbose tool definitions
    if cfg.slim_tool_schemas {
        if let Some(Value::Array(tools)) = out.get_mut("tools") {
            for tool in tools.iter_mut() {
                if let Some(obj) = tool.as_object_mut() {
                    if cfg.max_tool_desc_chars > 0 {
                        if let Some(Value::String(desc)) = obj.get_mut("description") {
                            let clean = compact_whitespace_safe(desc);
                            if clean.chars().count() > cfg.max_tool_desc_chars {
                                let clipped: String =
                                    clean.chars().take(cfg.max_tool_desc_chars).collect();
                                *desc = format!("{clipped}...");
                                report.schemas_slimmed += 1;
                            } else if clean.len() < desc.len() {
                                *desc = clean;
                            }
                        }
                    }
                    if let Some(schema) = obj.get_mut("input_schema") {
                        slim_schema_value(
                            schema,
                            cfg.max_tool_desc_chars.min(280),
                            &mut report.schemas_slimmed,
                        );
                    }
                }
            }
        }
    }

    // Pre-estimate fixed system+tools overhead before mutably borrowing messages
    let fixed_overhead_est = estimate_anthropic_input_tokens(&json!({
        "system": out.get("system"),
        "tools": out.get("tools")
    }));

    // 3. Message-level optimizations: deduplication, old tool-result pruning, whitespace compaction
    if let Some(Value::Array(msgs)) = out.get_mut("messages") {
        let total_msgs = msgs.len();
        let protected_start = total_msgs.saturating_sub(cfg.keep_recent_turns.saturating_mul(2));

        // Pass A: Track latest occurrence of large identical tool outputs (>= 600 chars)
        let mut latest_hash_pos: HashMap<String, (usize, usize)> = HashMap::new();
        if cfg.deduplicate_tool_outputs {
            for (mi, msg) in msgs.iter().enumerate() {
                if let Some(Value::Array(blks)) = msg.get("content") {
                    for (bi, blk) in blks.iter().enumerate() {
                        if blk.get("type").and_then(Value::as_str) == Some("tool_result") {
                            if let Some(Value::String(s)) = blk.get("content") {
                                if s.len() >= 600 {
                                    latest_hash_pos.insert(sha256_hex(s), (mi, bi));
                                }
                            } else if let Some(Value::Array(parts)) = blk.get("content") {
                                if parts
                                    .iter()
                                    .all(|p| p.get("type").and_then(Value::as_str) == Some("text"))
                                {
                                    let joined = parts
                                        .iter()
                                        .filter_map(|p| p.get("text").and_then(Value::as_str))
                                        .collect::<Vec<_>>()
                                        .join("\n");
                                    if joined.len() >= 600 {
                                        latest_hash_pos.insert(sha256_hex(&joined), (mi, bi));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Pass B: Apply dedup, pruning, and whitespace compaction
        for (mi, msg) in msgs.iter_mut().enumerate() {
            let is_old = mi < protected_start;
            match msg.get_mut("content") {
                Some(Value::String(s)) if cfg.trim_whitespace => {
                    *s = compact_whitespace_safe(s);
                }
                Some(Value::Array(blks)) => {
                    for (bi, blk) in blks.iter_mut().enumerate() {
                        let Some(obj) = blk.as_object_mut() else {
                            continue;
                        };
                        let btype = obj
                            .get("type")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string();
                        if btype == "text" && cfg.trim_whitespace {
                            if let Some(Value::String(t)) = obj.get_mut("text") {
                                *t = compact_whitespace_safe(t);
                            }
                        } else if btype == "tool_result" {
                            if let Some(mut text) = extract_tool_result_text_mut(obj) {
                                if cfg.trim_whitespace {
                                    text = compact_whitespace_safe(&text);
                                }
                                // Dedup older exact copies
                                if cfg.deduplicate_tool_outputs && text.len() >= 600 {
                                    let h = sha256_hex(&text);
                                    if let Some(&(last_mi, last_bi)) = latest_hash_pos.get(&h) {
                                        if (mi, bi) != (last_mi, last_bi) {
                                            set_tool_result_text(
                                                obj,
                                                format!(
                                                    "[AuraBridge: duplicate tool output ({} chars) — latest copy preserved in turn #{}]",
                                                    text.chars().count(),
                                                    last_mi + 1
                                                ),
                                            );
                                            report.duplicates_deduped += 1;
                                            continue;
                                        }
                                    }
                                }

                                // Prune old tool results aggressively, or cap giant single tool outputs
                                if cfg.prune_old_tool_results {
                                    let limit = if is_old {
                                        cfg.max_old_tool_result_chars
                                    } else {
                                        cfg.max_single_tool_result_chars
                                    };
                                    let (trimmed, did_trim) = head_tail_truncate(&text, limit);
                                    if did_trim {
                                        set_tool_result_text(obj, trimmed);
                                        report.tool_results_pruned += 1;
                                    } else if cfg.trim_whitespace {
                                        set_tool_result_text(obj, text);
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        // Pass C: Sliding window compaction if still over max_context_tokens budget
        if cfg.max_context_tokens > 0 && msgs.len() > cfg.keep_recent_turns.saturating_mul(2) + 2 {
            let current_est = fixed_overhead_est
                + estimate_anthropic_input_tokens(&json!({ "messages": msgs }));
            if current_est > cfg.max_context_tokens {
                let keep_tail = cfg.keep_recent_turns.saturating_mul(2).max(4);
                let split_idx = msgs.len().saturating_sub(keep_tail);
                if split_idx > 1 {
                    // Ensure we never split between an assistant tool_use and its user tool_result
                    let mut safe_split = split_idx;
                    while safe_split < msgs.len() {
                        let is_tool_result_msg = msgs[safe_split]
                            .get("content")
                            .and_then(Value::as_array)
                            .is_some_and(|arr| {
                                arr.iter().any(|b| {
                                    b.get("type").and_then(Value::as_str) == Some("tool_result")
                                })
                            });
                        if is_tool_result_msg {
                            safe_split += 1;
                        } else {
                            break;
                        }
                    }

                    if safe_split > 1 && safe_split < msgs.len() {
                        let mut tool_names: HashSet<String> = HashSet::new();
                        let mut compacted_count = 0usize;
                        for m in &msgs[1..safe_split] {
                            compacted_count += 1;
                            if let Some(arr) = m.get("content").and_then(Value::as_array) {
                                for b in arr {
                                    if b.get("type").and_then(Value::as_str) == Some("tool_use") {
                                        if let Some(n) = b.get("name").and_then(Value::as_str) {
                                            tool_names.insert(n.to_string());
                                        }
                                    }
                                }
                            }
                        }
                        let mut sorted_tools: Vec<String> = tool_names.into_iter().collect();
                        sorted_tools.sort();
                        let summary_text = format!(
                            "[AuraBridge Compacted Context: {compacted_count} earlier messages compacted to stay within {} token budget. Tools used earlier: {}]",
                            cfg.max_context_tokens,
                            if sorted_tools.is_empty() {
                                "none".to_string()
                            } else {
                                sorted_tools.join(", ")
                            }
                        );

                        let first = msgs[0].clone();
                        let tail = msgs[safe_split..].to_vec();
                        let mut new_msgs = Vec::with_capacity(tail.len() + 2);
                        new_msgs.push(first);
                        // Insert summary with alternating role to avoid breaking turn order
                        let first_role = new_msgs[0]
                            .get("role")
                            .and_then(Value::as_str)
                            .unwrap_or("user");
                        let summary_role = if first_role == "user" {
                            "assistant"
                        } else {
                            "user"
                        };
                        new_msgs.push(json!({
                            "role": summary_role,
                            "content": [{ "type": "text", "text": summary_text }]
                        }));
                        new_msgs.extend(tail);
                        *msgs = new_msgs;
                        report.turns_compacted = compacted_count;
                    }
                }
            }
        }
    }

    // 4. Smart thinking budget scaling for tiny non-tool prompts
    if cfg.smart_thinking_budget {
        let has_tools = out
            .get("tools")
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty());
        let msg_count = out
            .get("messages")
            .and_then(Value::as_array)
            .map(|a| a.len())
            .unwrap_or(0);
        let small_prompt = !has_tools && msg_count <= 2 && tokens_before < 200;
        if small_prompt && out.get("output_config").is_none() && out.get("thinking").is_none() {
            out["output_config"] = json!({ "effort": "low" });
            report.thinking_scaled_down = true;
        }
    }

    report.tokens_after = estimate_anthropic_input_tokens(&out);
    report.tokens_saved = report.tokens_before.saturating_sub(report.tokens_after);
    (out, report)
}

pub fn optimize_responses_request(
    body: &Value,
    cfg: &ContextOptConfig,
) -> (Value, OptimizationReport) {
    let tokens_before = estimate_responses_input_tokens(body);
    if !cfg.enabled || cfg.preset == ContextOptPreset::Off {
        return (
            body.clone(),
            OptimizationReport {
                tokens_before,
                tokens_after: tokens_before,
                ..OptimizationReport::default()
            },
        );
    }

    let mut out = body.clone();
    let mut report = OptimizationReport {
        tokens_before,
        ..OptimizationReport::default()
    };

    if cfg.trim_whitespace {
        if let Some(Value::String(inst)) = out.get_mut("instructions") {
            *inst = compact_whitespace_safe(inst);
        }
    }

    if cfg.slim_tool_schemas {
        if let Some(Value::Array(tools)) = out.get_mut("tools") {
            for tool in tools.iter_mut() {
                if let Some(obj) = tool.as_object_mut() {
                    if let Some(params) = obj.get_mut("parameters") {
                        slim_schema_value(
                            params,
                            cfg.max_tool_desc_chars.min(280),
                            &mut report.schemas_slimmed,
                        );
                    }
                }
            }
        }
    }

    if let Some(Value::Array(items)) = out.get_mut("input") {
        let total = items.len();
        let protected_start = total.saturating_sub(cfg.keep_recent_turns.saturating_mul(3));
        let mut latest_hash: HashMap<String, usize> = HashMap::new();
        if cfg.deduplicate_tool_outputs {
            for (i, item) in items.iter().enumerate() {
                if item.get("type").and_then(Value::as_str) == Some("function_call_output") {
                    if let Some(s) = item.get("output").and_then(Value::as_str) {
                        if s.len() >= 600 {
                            latest_hash.insert(sha256_hex(s), i);
                        }
                    }
                }
            }
        }
        for (i, item) in items.iter_mut().enumerate() {
            if item.get("type").and_then(Value::as_str) == Some("function_call_output") {
                if let Some(Value::String(s)) = item.get_mut("output") {
                    if cfg.trim_whitespace {
                        *s = compact_whitespace_safe(s);
                    }
                    if cfg.deduplicate_tool_outputs && s.len() >= 600 {
                        let h = sha256_hex(s);
                        if latest_hash.get(&h).is_some_and(|&last| last != i) {
                            *s = format!(
                                "[AuraBridge: duplicate tool output ({} chars) — latest copy preserved later]",
                                s.chars().count()
                            );
                            report.duplicates_deduped += 1;
                            continue;
                        }
                    }
                    if cfg.prune_old_tool_results {
                        let limit = if i < protected_start {
                            cfg.max_old_tool_result_chars
                        } else {
                            cfg.max_single_tool_result_chars
                        };
                        let (trimmed, did_trim) = head_tail_truncate(s, limit);
                        if did_trim {
                            *s = trimmed;
                            report.tool_results_pruned += 1;
                        }
                    }
                }
            }
        }
    }

    report.tokens_after = estimate_responses_input_tokens(&out);
    report.tokens_saved = report.tokens_before.saturating_sub(report.tokens_after);
    (out, report)
}

pub fn estimate_generic_json_tokens(body: &Value) -> u64 {
    ((body.to_string().len() as f64 / 3.6).ceil() as u64).max(1)
}

pub fn optimize_gemini_request(
    body: &Value,
    cfg: &ContextOptConfig,
) -> (Value, OptimizationReport) {
    let tokens_before = estimate_generic_json_tokens(body);
    if !cfg.enabled || cfg.preset == ContextOptPreset::Off {
        return (
            body.clone(),
            OptimizationReport {
                tokens_before,
                tokens_after: tokens_before,
                ..OptimizationReport::default()
            },
        );
    }

    let mut out = body.clone();
    let mut report = OptimizationReport {
        tokens_before,
        ..OptimizationReport::default()
    };

    if let Some(Value::Array(contents)) = out.get_mut("contents") {
        let total = contents.len();
        let protected_start = total.saturating_sub(cfg.keep_recent_turns.saturating_mul(2));
        for (i, turn) in contents.iter_mut().enumerate() {
            let is_old = i < protected_start;
            if let Some(Value::Array(parts)) = turn.get_mut("parts") {
                for part in parts.iter_mut() {
                    if cfg.trim_whitespace {
                        if let Some(Value::String(t)) = part.get_mut("text") {
                            *t = compact_whitespace_safe(t);
                        }
                    }
                    if cfg.prune_old_tool_results {
                        if let Some(fr) = part.get_mut("functionResponse") {
                            if let Some(resp_obj) =
                                fr.get_mut("response").and_then(Value::as_object_mut)
                            {
                                let limit = if is_old {
                                    cfg.max_old_tool_result_chars
                                } else {
                                    cfg.max_single_tool_result_chars
                                };
                                for v in resp_obj.values_mut() {
                                    if let Value::String(s) = v {
                                        let (trimmed, did_trim) = head_tail_truncate(s, limit);
                                        if did_trim {
                                            *s = trimmed;
                                            report.tool_results_pruned += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    report.tokens_after = estimate_generic_json_tokens(&out);
    report.tokens_saved = report.tokens_before.saturating_sub(report.tokens_after);
    (out, report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deduplicates_and_prunes_old_tool_outputs_preserving_recent_turns() {
        let big_file = "fn main() {\n    println!(\"hello world\");\n}\n".repeat(120);
        let req = json!({
            "model": "claude-opus-4-6",
            "max_tokens": 4096,
            "messages": [
                { "role": "user", "content": "Inspect file" },
                { "role": "assistant", "content": [{ "type": "tool_use", "id": "t1", "name": "read_file", "input": {"p":"a.rs"} }] },
                { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": big_file }] },
                { "role": "assistant", "content": "Checked." },
                { "role": "user", "content": "Read again" },
                { "role": "assistant", "content": [{ "type": "tool_use", "id": "t2", "name": "read_file", "input": {"p":"a.rs"} }] },
                { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "t2", "content": big_file }] },
                { "role": "assistant", "content": "Done." }
            ]
        });

        let cfg = ContextOptConfig::from_preset(ContextOptPreset::Aggressive);
        let (optimized, report) = optimize_anthropic_request(&req, &cfg);
        assert!(report.tokens_saved > 500);
        assert_eq!(report.duplicates_deduped, 1);
        // Newer copy (t2) preserved intact!
        let newest = optimized["messages"][6]["content"][0]["content"]
            .as_str()
            .unwrap();
        assert!(newest.contains("fn main()"));
        assert!(!newest.contains("duplicate tool output"));
        // Older copy (t1) deduplicated!
        let older = optimized["messages"][2]["content"][0]["content"]
            .as_str()
            .unwrap();
        assert!(older.contains("duplicate tool output"));
    }

    #[test]
    fn safely_truncates_arabic_multibyte_text() {
        let ar = "مرحباً بكم في جسر النماذج الذكي AuraBridge ".repeat(80);
        let (trimmed, changed) = head_tail_truncate(&ar, 400);
        assert!(changed);
        assert!(trimmed.contains("AuraBridge Context Optimizer"));
    }
}
