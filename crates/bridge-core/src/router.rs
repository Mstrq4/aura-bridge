use crate::config::{BridgeConfig, ModelConfig};
use crate::providers::{ProviderEntry, ProviderKind, UpstreamProtocol};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelTier {
    Opus,
    Sonnet,
    Haiku,
    Default,
}

pub fn classify_model_tier(
    requested_model: Option<&str>,
    is_background_title_call: bool,
) -> Option<ModelTier> {
    let raw = requested_model.unwrap_or("").trim();
    let lower = raw.to_ascii_lowercase();
    if lower.is_empty() {
        return Some(ModelTier::Default);
    }
    if lower.contains("haiku") || lower.contains("flash-lite") || lower.contains("mini") {
        return Some(ModelTier::Haiku);
    }
    if lower.contains("sonnet") || lower.contains("fable") {
        return Some(ModelTier::Sonnet);
    }
    if lower.contains("opus") {
        return Some(ModelTier::Opus);
    }
    if lower.starts_with("claude-") {
        return Some(ModelTier::Default);
    }
    if is_background_title_call {
        return Some(ModelTier::Haiku);
    }
    None
}

pub fn resolve_model_for_models_cfg(
    requested_model: Option<&str>,
    models: &ModelConfig,
    is_background_title_call: bool,
) -> String {
    let raw = requested_model.unwrap_or("").trim();
    let lower = raw.to_ascii_lowercase();

    if lower.contains("haiku") {
        return models.haiku.clone();
    }
    if lower.contains("sonnet") || lower.contains("fable") {
        return models.sonnet.clone();
    }
    if lower.contains("opus") {
        return models.opus.clone();
    }

    if !raw.is_empty() && !lower.starts_with("claude-") {
        if is_background_title_call && raw == models.opus && !models.haiku.is_empty() {
            return models.haiku.clone();
        }
        return raw.to_string();
    }

    if !models.default.is_empty() {
        models.default.clone()
    } else {
        models.opus.clone()
    }
}

/// Resolves the model to send to a SPECIFIC provider during multi-provider routing/failover.
/// When failing over from Provider A to Provider B, if the requested model belongs to Provider A's
/// custom slug (e.g. `gemini-4-neon` on AgentRouter) and Provider B doesn't list it, we map it
/// to Provider B's matching tier (`opus`/`sonnet`/`haiku`) so failover succeeds seamlessly!
pub fn resolve_model_for_provider(
    requested_model: Option<&str>,
    provider: &ProviderEntry,
    primary_models: &ModelConfig,
    is_background_title_call: bool,
    is_failover_target: bool,
) -> String {
    let raw = requested_model.unwrap_or("").trim();
    let lower = raw.to_ascii_lowercase();

    if lower.contains("haiku") {
        return provider.models.haiku.clone();
    }
    if lower.contains("sonnet") || lower.contains("fable") {
        return provider.models.sonnet.clone();
    }
    if lower.contains("opus") {
        return provider.models.opus.clone();
    }

    // If caller passed primary provider's exact tier model name (e.g. Claude Code settings synced
    // to primary's opus/sonnet/haiku), translate it into this failover provider's matching tier!
    if is_failover_target && !raw.is_empty() {
        let provider_knows_exact = provider
            .available_models
            .iter()
            .any(|m| m.eq_ignore_ascii_case(raw))
            || provider.models.opus.eq_ignore_ascii_case(raw)
            || provider.models.sonnet.eq_ignore_ascii_case(raw)
            || provider.models.haiku.eq_ignore_ascii_case(raw);

        if !provider_knows_exact {
            if raw.eq_ignore_ascii_case(&primary_models.haiku) {
                return provider.models.haiku.clone();
            }
            if raw.eq_ignore_ascii_case(&primary_models.sonnet) {
                return provider.models.sonnet.clone();
            }
            if raw.eq_ignore_ascii_case(&primary_models.opus)
                || raw.eq_ignore_ascii_case(&primary_models.default)
            {
                return provider.models.opus.clone();
            }
            // Cross-provider vendor mismatch (e.g. sending gemini-4-neon to DeepSeek/OpenAI/Anthropic)
            return match provider.kind {
                ProviderKind::GoogleGemini if !lower.starts_with("gemini") => {
                    provider.models.opus.clone()
                }
                ProviderKind::DeepSeek if !lower.starts_with("deepseek") => {
                    provider.models.opus.clone()
                }
                ProviderKind::Anthropic if !lower.starts_with("claude") => {
                    provider.models.opus.clone()
                }
                ProviderKind::OpenAi
                    if !lower.starts_with("gpt")
                        && !lower.starts_with("o1")
                        && !lower.starts_with("o3")
                        && !lower.starts_with("o4") =>
                {
                    provider.models.opus.clone()
                }
                _ => {
                    if !provider.models.default.is_empty() {
                        provider.models.default.clone()
                    } else {
                        raw.to_string()
                    }
                }
            };
        }
    }

    resolve_model_for_models_cfg(requested_model, &provider.models, is_background_title_call)
}

pub fn resolve_upstream_model(
    requested_model: Option<&str>,
    config: &BridgeConfig,
    is_background_title_call: bool,
) -> String {
    resolve_model_for_models_cfg(requested_model, &config.models, is_background_title_call)
}

pub fn resolve_effective_protocol(
    provider: &ProviderEntry,
    upstream_model: &str,
) -> UpstreamProtocol {
    if provider.protocol != UpstreamProtocol::Auto {
        return provider.protocol;
    }

    match provider.kind {
        ProviderKind::GoogleGemini => return UpstreamProtocol::GeminiNative,
        ProviderKind::Anthropic => return UpstreamProtocol::AnthropicMessages,
        ProviderKind::DeepSeek | ProviderKind::OpenRouter | ProviderKind::Ollama => {
            return UpstreamProtocol::OpenAiChat;
        }
        _ => {}
    }

    detect_protocol_for_model(upstream_model)
}

pub fn detect_protocol_for_model(model: &str) -> UpstreamProtocol {
    let lower = model.trim().to_ascii_lowercase();
    if lower.starts_with("gemini") || lower.contains("/gemini") {
        UpstreamProtocol::GeminiNative
    } else if lower.starts_with("claude") || lower.contains("/claude") {
        UpstreamProtocol::AnthropicMessages
    } else if lower.starts_with("gpt-")
        || lower.starts_with("o1")
        || lower.starts_with("o3")
        || lower.starts_with("o4")
        || lower.contains("codex")
    {
        UpstreamProtocol::OpenAiResponses
    } else {
        // DeepSeek, Qwen, Llama, Mistral, GLM, Kimi, custom models -> OpenAI Chat Completions
        UpstreamProtocol::OpenAiChat
    }
}

pub fn derive_prompt_cache_key(
    session_id: Option<&str>,
    system_prompt: &str,
    upstream_model: &str,
) -> String {
    let seed = if let Some(sid) = session_id.map(str::trim).filter(|s| !s.is_empty()) {
        format!("session:{upstream_model}:{sid}")
    } else {
        let snippet: String = system_prompt.chars().take(512).collect();
        format!("sys:{upstream_model}:{snippet}")
    };
    let mut hasher = Sha256::new();
    hasher.update(seed.as_bytes());
    let digest = hex::encode(hasher.finalize());
    format!("crb-{}", &digest[..24])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_aliases_and_explicit_models() {
        let cfg = BridgeConfig::default();
        assert_eq!(
            resolve_upstream_model(Some("claude-opus-4-6"), &cfg, false),
            "gemini-4-neon"
        );
        assert_eq!(
            resolve_upstream_model(Some("claude-sonnet-4-6"), &cfg, false),
            "gemini-4-carbon"
        );
        assert_eq!(
            resolve_upstream_model(Some("claude-haiku-4-5-20251001"), &cfg, false),
            "deepseek-v4.1-flash"
        );
        assert_eq!(
            resolve_upstream_model(Some("deepseek-v4.1-flash"), &cfg, false),
            "deepseek-v4.1-flash"
        );
        assert_eq!(
            resolve_upstream_model(Some("gemini-4-neon"), &cfg, true),
            "deepseek-v4.1-flash"
        );
    }

    #[test]
    fn auto_detects_protocols_by_model_family() {
        assert_eq!(
            detect_protocol_for_model("gemini-4-neon"),
            UpstreamProtocol::GeminiNative
        );
        assert_eq!(
            detect_protocol_for_model("gemini-4-carbon"),
            UpstreamProtocol::GeminiNative
        );
        assert_eq!(
            detect_protocol_for_model("deepseek-v4.1-flash"),
            UpstreamProtocol::OpenAiChat
        );
        assert_eq!(
            detect_protocol_for_model("gpt-6.1-sol"),
            UpstreamProtocol::OpenAiResponses
        );
        assert_eq!(
            detect_protocol_for_model("claude-opus-4-6"),
            UpstreamProtocol::AnthropicMessages
        );
    }

    #[test]
    fn remaps_primary_tier_model_during_failover() {
        let primary_models = ModelConfig {
            opus: "gemini-4-neon".into(),
            sonnet: "gemini-4-carbon".into(),
            haiku: "deepseek-v4.1-flash".into(),
            default: "gemini-4-neon".into(),
        };
        let backup = ProviderEntry {
            id: "backup-google".into(),
            name: "Google Gemini".into(),
            kind: ProviderKind::GoogleGemini,
            protocol: UpstreamProtocol::GeminiNative,
            base_url: "https://generativelanguage.googleapis.com".into(),
            api_key: "AIzaSyTest123456789012345".into(),
            enabled: true,
            priority: 2,
            user_agent: None,
            models: ModelConfig {
                opus: "gemini-2.5-pro".into(),
                sonnet: "gemini-2.5-flash".into(),
                haiku: "gemini-2.5-flash-lite".into(),
                default: "gemini-2.5-pro".into(),
            },
            available_models: vec!["gemini-2.5-pro".into(), "gemini-2.5-flash".into()],
            cooldown_secs: 60,
            timeout_ms: None,
        };
        assert_eq!(
            resolve_model_for_provider(Some("gemini-4-neon"), &backup, &primary_models, false, true),
            "gemini-2.5-pro"
        );
        assert_eq!(
            resolve_model_for_provider(Some("deepseek-v4.1-flash"), &backup, &primary_models, false, true),
            "gemini-2.5-flash-lite"
        );
    }
}
