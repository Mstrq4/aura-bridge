use crate::config::{mask_api_key, providers_file_path, BridgeConfig, ModelConfig};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderKind {
    #[default]
    NewApi,
    GoogleGemini,
    OpenAi,
    Anthropic,
    OpenRouter,
    DeepSeek,
    Ollama,
    Custom,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum UpstreamProtocol {
    #[default]
    Auto,
    GeminiNative,
    OpenAiResponses,
    OpenAiChat,
    AnthropicMessages,
}

impl UpstreamProtocol {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::GeminiNative => "gemini-native",
            Self::OpenAiResponses => "openai-responses",
            Self::OpenAiChat => "openai-chat",
            Self::AnthropicMessages => "anthropic-messages",
        }
    }
}

fn default_cooldown_secs() -> u64 {
    60
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: ProviderKind,
    #[serde(default)]
    pub protocol: UpstreamProtocol,
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_priority")]
    pub priority: u32,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub models: ModelConfig,
    #[serde(default)]
    pub available_models: Vec<String>,
    #[serde(default = "default_cooldown_secs")]
    pub cooldown_secs: u64,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
}

fn default_priority() -> u32 {
    10
}

impl ProviderEntry {
    pub fn is_local_keyless(&self) -> bool {
        let lower = self.base_url.to_ascii_lowercase();
        self.kind == ProviderKind::Ollama
            || lower.contains("127.0.0.1")
            || lower.contains("localhost")
    }

    pub fn has_usable_credentials(&self) -> bool {
        let k = self.api_key.trim();
        (!k.is_empty() && k != "replace-with-your-api-key") || self.is_local_keyless()
    }

    pub fn effective_user_agent<'a>(&'a self, fallback: &'a str) -> &'a str {
        if let Some(ref ua) = self.user_agent {
            if !ua.trim().is_empty() {
                return ua.trim();
            }
        }
        if self.kind == ProviderKind::NewApi
            || self.base_url.to_ascii_lowercase().contains("agentrouter")
        {
            fallback
        } else {
            "AuraBridge/2.2"
        }
    }

    pub fn to_public_json(&self, health: Option<&ProviderRuntimeHealth>) -> Value {
        let now_ms = unix_now_ms();
        let cooldown_remaining_secs = health
            .and_then(|h| h.cooldown_until_epoch_ms)
            .map(|until| until.saturating_sub(now_ms) / 1000)
            .unwrap_or(0);
        json!({
            "id": self.id,
            "name": self.name,
            "kind": self.kind,
            "protocol": self.protocol,
            "baseUrl": self.base_url,
            "apiKeyMasked": mask_api_key(&self.api_key),
            "hasApiKey": self.has_usable_credentials(),
            "enabled": self.enabled,
            "priority": self.priority,
            "userAgent": self.user_agent,
            "models": self.models,
            "availableModels": self.available_models,
            "cooldownSecs": self.cooldown_secs,
            "timeoutMs": self.timeout_ms,
            "health": {
                "healthy": cooldown_remaining_secs == 0 && health.map(|h| h.healthy).unwrap_or(true),
                "inCooldown": cooldown_remaining_secs > 0,
                "cooldownRemainingSecs": cooldown_remaining_secs,
                "consecutiveFailures": health.map(|h| h.consecutive_failures).unwrap_or(0),
                "lastError": health.and_then(|h| h.last_error.clone()).unwrap_or_default(),
                "lastStatus": health.and_then(|h| h.last_status),
                "totalRequests": health.map(|h| h.total_requests).unwrap_or(0),
                "totalFailures": health.map(|h| h.total_failures).unwrap_or(0),
                "totalFailoversFrom": health.map(|h| h.total_failovers_from).unwrap_or(0),
                "avgLatencyMs": health.map(|h| h.avg_latency_ms).unwrap_or(0),
            }
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct ProviderRuntimeHealth {
    pub healthy: bool,
    pub consecutive_failures: u32,
    pub cooldown_until: Option<Instant>,
    pub cooldown_until_epoch_ms: Option<u64>,
    pub last_error: Option<String>,
    pub last_status: Option<u16>,
    pub total_requests: u64,
    pub total_failures: u64,
    pub total_failovers_from: u64,
    pub avg_latency_ms: u64,
}

impl ProviderRuntimeHealth {
    fn new_healthy() -> Self {
        Self {
            healthy: true,
            ..Self::default()
        }
    }

    pub fn is_in_cooldown(&self) -> bool {
        self.cooldown_until
            .is_some_and(|until| Instant::now() < until)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedProviders {
    providers: Vec<ProviderEntry>,
}

#[derive(Debug, Clone)]
pub struct ProviderPool {
    pub providers: Vec<ProviderEntry>,
    pub health: HashMap<String, ProviderRuntimeHealth>,
}

fn unix_now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl ProviderPool {
    pub fn load_or_migrate(cfg: &BridgeConfig) -> Self {
        let path = providers_file_path();
        if path.exists() {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_json::from_str::<PersistedProviders>(&raw) {
                    if !parsed.providers.is_empty() {
                        let mut pool = Self {
                            providers: parsed.providers,
                            health: HashMap::new(),
                        };
                        pool.sort_by_priority();
                        for p in &pool.providers {
                            pool.health
                                .insert(p.id.clone(), ProviderRuntimeHealth::new_healthy());
                        }
                        return pool;
                    }
                }
            }
        }

        // Seed from existing BridgeConfig (.env)
        let primary_kind = infer_provider_kind(&cfg.upstream_base_url);
        let primary_name = if cfg.upstream_base_url.to_ascii_lowercase().contains("agentrouter") {
            "AgentRouter (Primary)".to_string()
        } else {
            "Primary Provider".to_string()
        };
        let primary = ProviderEntry {
            id: "primary-agentrouter".to_string(),
            name: primary_name,
            kind: primary_kind,
            protocol: UpstreamProtocol::Auto,
            base_url: cfg.upstream_base_url.trim_end_matches('/').to_string(),
            api_key: cfg.upstream_api_key.clone(),
            enabled: true,
            priority: 1,
            user_agent: Some(cfg.upstream_user_agent.clone()),
            models: cfg.models.clone(),
            available_models: vec![
                cfg.models.opus.clone(),
                cfg.models.sonnet.clone(),
                cfg.models.haiku.clone(),
            ],
            cooldown_secs: 60,
            timeout_ms: None,
        };
        let mut health = HashMap::new();
        health.insert(primary.id.clone(), ProviderRuntimeHealth::new_healthy());
        let pool = Self {
            providers: vec![primary],
            health,
        };
        let _ = pool.save();
        pool
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = providers_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let persisted = PersistedProviders {
            providers: self.providers.clone(),
        };
        let content = serde_json::to_string_pretty(&persisted)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, content)
    }

    pub fn sort_by_priority(&mut self) {
        self.providers
            .sort_by(|a, b| a.priority.cmp(&b.priority).then_with(|| a.name.cmp(&b.name)));
    }

    pub fn primary(&self) -> Option<&ProviderEntry> {
        self.providers
            .iter()
            .find(|p| p.enabled)
            .or_else(|| self.providers.first())
    }

    pub fn sync_primary_from_config(&mut self, cfg: &BridgeConfig) {
        if let Some(p) = self.providers.first_mut() {
            p.base_url = cfg.upstream_base_url.trim_end_matches('/').to_string();
            if !cfg.upstream_api_key.trim().is_empty() {
                p.api_key = cfg.upstream_api_key.clone();
            }
            p.models = cfg.models.clone();
            p.kind = infer_provider_kind(&p.base_url);
        }
        let _ = self.save();
    }

    pub fn upsert_provider(&mut self, mut entry: ProviderEntry) -> ProviderEntry {
        entry.base_url = entry.base_url.trim().trim_end_matches('/').to_string();
        if entry.id.trim().is_empty() {
            entry.id = format!("prov-{}", &Uuid::new_v4().simple().to_string()[..10]);
        }
        if entry.models.default.trim().is_empty() {
            entry.models.default = entry.models.opus.clone();
        }
        if entry.cooldown_secs < 5 {
            entry.cooldown_secs = 60;
        }

        if let Some(existing) = self.providers.iter_mut().find(|p| p.id == entry.id) {
            // Preserve existing api_key when edit form leaves api_key empty
            if entry.api_key.trim().is_empty() {
                entry.api_key = existing.api_key.clone();
            }
            if entry.available_models.is_empty() && !existing.available_models.is_empty() {
                entry.available_models = existing.available_models.clone();
            }
            *existing = entry.clone();
        } else {
            self.health
                .entry(entry.id.clone())
                .or_insert_with(ProviderRuntimeHealth::new_healthy);
            self.providers.push(entry.clone());
        }
        self.sort_by_priority();
        let _ = self.save();
        entry
    }

    pub fn delete_provider(&mut self, id: &str) -> bool {
        if self.providers.len() <= 1 {
            return false;
        }
        let before = self.providers.len();
        self.providers.retain(|p| p.id != id);
        self.health.remove(id);
        let removed = self.providers.len() < before;
        if removed {
            let _ = self.save();
        }
        removed
    }

    /// Returns ordered failover candidates:
    /// 1) Enabled healthy (non-cooled-down) providers sorted by priority
    /// 2) Enabled cooled-down providers sorted by priority (last-resort half-open fallback)
    pub fn ordered_candidates(&self) -> Vec<ProviderEntry> {
        let mut active = Vec::new();
        let mut cooled = Vec::new();

        for p in &self.providers {
            if !p.enabled || !p.has_usable_credentials() {
                continue;
            }
            let in_cd = self
                .health
                .get(&p.id)
                .map(|h| h.is_in_cooldown())
                .unwrap_or(false);
            if in_cd {
                cooled.push(p.clone());
            } else {
                active.push(p.clone());
            }
        }
        active.extend(cooled);
        // Fallback if user has enabled providers without key set yet (e.g. local test)
        if active.is_empty() {
            if let Some(first) = self.providers.iter().find(|p| p.enabled) {
                active.push(first.clone());
            }
        }
        active
    }

    pub fn record_success(&mut self, provider_id: &str, latency_ms: u64) {
        let h = self
            .health
            .entry(provider_id.to_string())
            .or_insert_with(ProviderRuntimeHealth::new_healthy);
        h.healthy = true;
        h.consecutive_failures = 0;
        h.cooldown_until = None;
        h.cooldown_until_epoch_ms = None;
        h.last_status = Some(200);
        h.total_requests = h.total_requests.saturating_add(1);
        if h.avg_latency_ms == 0 {
            h.avg_latency_ms = latency_ms;
        } else {
            h.avg_latency_ms = (h.avg_latency_ms * 7 + latency_ms * 3) / 10;
        }
    }

    pub fn record_failure(
        &mut self,
        provider_id: &str,
        status: u16,
        message: &str,
        is_rate_limit: bool,
        triggered_failover: bool,
    ) {
        let base_cd = self
            .providers
            .iter()
            .find(|p| p.id == provider_id)
            .map(|p| p.cooldown_secs)
            .unwrap_or(60);

        let cooldown_secs = if status == 402 {
            // Balance/quota exhausted: longer cooldown
            base_cd.max(300)
        } else if status == 401 || status == 403 {
            base_cd.max(180)
        } else if is_rate_limit || status == 429 {
            base_cd.max(45)
        } else if status >= 500 || status == 0 {
            base_cd.max(30)
        } else {
            15
        };

        let h = self
            .health
            .entry(provider_id.to_string())
            .or_insert_with(ProviderRuntimeHealth::new_healthy);
        h.healthy = false;
        h.consecutive_failures = h.consecutive_failures.saturating_add(1);
        h.total_failures = h.total_failures.saturating_add(1);
        h.total_requests = h.total_requests.saturating_add(1);
        if triggered_failover {
            h.total_failovers_from = h.total_failovers_from.saturating_add(1);
        }
        h.last_status = Some(status);
        h.last_error = Some(message.chars().take(240).collect());

        // Scale cooldown slightly with consecutive failures (capped at 10 min)
        let scaled = cooldown_secs
            .saturating_mul(h.consecutive_failures.min(4) as u64)
            .min(600);
        h.cooldown_until = Some(Instant::now() + Duration::from_secs(scaled));
        h.cooldown_until_epoch_ms = Some(unix_now_ms().saturating_add(scaled * 1000));
    }

    pub fn reset_health(&mut self, provider_id: Option<&str>) {
        match provider_id {
            Some(id) => {
                if let Some(h) = self.health.get_mut(id) {
                    h.healthy = true;
                    h.consecutive_failures = 0;
                    h.cooldown_until = None;
                    h.cooldown_until_epoch_ms = None;
                    h.last_error = None;
                }
            }
            None => {
                for h in self.health.values_mut() {
                    h.healthy = true;
                    h.consecutive_failures = 0;
                    h.cooldown_until = None;
                    h.cooldown_until_epoch_ms = None;
                    h.last_error = None;
                }
            }
        }
    }

    pub fn to_public_list(&self) -> Vec<Value> {
        self.providers
            .iter()
            .map(|p| p.to_public_json(self.health.get(&p.id)))
            .collect()
    }
}

pub fn infer_provider_kind(base_url: &str) -> ProviderKind {
    let l = base_url.to_ascii_lowercase();
    if l.contains("generativelanguage.googleapis.com") || l.contains("aiplatform.googleapis.com") {
        ProviderKind::GoogleGemini
    } else if l.contains("openrouter.ai") {
        ProviderKind::OpenRouter
    } else if l.contains("api.deepseek.com") {
        ProviderKind::DeepSeek
    } else if l.contains("api.openai.com") {
        ProviderKind::OpenAi
    } else if l.contains("api.anthropic.com") {
        ProviderKind::Anthropic
    } else if l.contains("11434") || l.contains("ollama") {
        ProviderKind::Ollama
    } else if l.contains("agentrouter") {
        ProviderKind::NewApi
    } else {
        ProviderKind::Custom
    }
}

pub fn builtin_provider_presets() -> Value {
    json!([
        {
            "presetId": "agentrouter",
            "name": "AgentRouter (Gemini + DeepSeek)",
            "kind": "new-api",
            "protocol": "auto",
            "baseUrl": "https://agentrouter.org",
            "models": {
                "opus": "gemini-4-neon",
                "sonnet": "gemini-4-carbon",
                "haiku": "deepseek-v4.1-flash",
                "default": "gemini-4-neon"
            }
        },
        {
            "presetId": "google-gemini",
            "name": "Google Gemini Official (AI Studio)",
            "kind": "google-gemini",
            "protocol": "gemini-native",
            "baseUrl": "https://generativelanguage.googleapis.com",
            "models": {
                "opus": "gemini-2.5-pro",
                "sonnet": "gemini-2.5-flash",
                "haiku": "gemini-2.5-flash-lite",
                "default": "gemini-2.5-pro"
            }
        },
        {
            "presetId": "openrouter",
            "name": "OpenRouter Multi-Model",
            "kind": "open-router",
            "protocol": "openai-chat",
            "baseUrl": "https://openrouter.ai/api",
            "models": {
                "opus": "google/gemini-2.5-pro",
                "sonnet": "anthropic/claude-sonnet-4",
                "haiku": "deepseek/deepseek-chat-v3",
                "default": "google/gemini-2.5-pro"
            }
        },
        {
            "presetId": "deepseek",
            "name": "DeepSeek Official API",
            "kind": "deep-seek",
            "protocol": "openai-chat",
            "baseUrl": "https://api.deepseek.com",
            "models": {
                "opus": "deepseek-reasoner",
                "sonnet": "deepseek-chat",
                "haiku": "deepseek-chat",
                "default": "deepseek-reasoner"
            }
        },
        {
            "presetId": "openai",
            "name": "OpenAI Official API",
            "kind": "open-ai",
            "protocol": "openai-responses",
            "baseUrl": "https://api.openai.com",
            "models": {
                "opus": "gpt-5",
                "sonnet": "gpt-4.1",
                "haiku": "gpt-4.1-mini",
                "default": "gpt-5"
            }
        },
        {
            "presetId": "anthropic",
            "name": "Anthropic Official API",
            "kind": "anthropic",
            "protocol": "anthropic-messages",
            "baseUrl": "https://api.anthropic.com",
            "models": {
                "opus": "claude-opus-4-6",
                "sonnet": "claude-sonnet-4-6",
                "haiku": "claude-haiku-4-5-20251001",
                "default": "claude-opus-4-6"
            }
        },
        {
            "presetId": "ollama",
            "name": "Ollama Local (Offline)",
            "kind": "ollama",
            "protocol": "openai-chat",
            "baseUrl": "http://127.0.0.1:11434",
            "models": {
                "opus": "qwen2.5-coder:32b",
                "sonnet": "qwen2.5-coder:14b",
                "haiku": "qwen2.5-coder:7b",
                "default": "qwen2.5-coder:14b"
            }
        },
        {
            "presetId": "new-api-custom",
            "name": "Custom New-API / One-API Gateway",
            "kind": "new-api",
            "protocol": "auto",
            "baseUrl": "https://your-new-api-domain.com",
            "models": {
                "opus": "gemini-2.5-pro",
                "sonnet": "gemini-2.5-flash",
                "haiku": "deepseek-chat",
                "default": "gemini-2.5-pro"
            }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prioritizes_healthy_providers_and_moves_cooled_provider_to_back() {
        let mut pool = ProviderPool {
            providers: vec![
                ProviderEntry {
                    id: "p1".into(),
                    name: "AgentRouter".into(),
                    kind: ProviderKind::NewApi,
                    protocol: UpstreamProtocol::Auto,
                    base_url: "https://agentrouter.org".into(),
                    api_key: "sk-1111111111111111111111".into(),
                    enabled: true,
                    priority: 1,
                    user_agent: None,
                    models: ModelConfig::default(),
                    available_models: vec![],
                    cooldown_secs: 60,
                    timeout_ms: None,
                },
                ProviderEntry {
                    id: "p2".into(),
                    name: "Gemini Official".into(),
                    kind: ProviderKind::GoogleGemini,
                    protocol: UpstreamProtocol::GeminiNative,
                    base_url: "https://generativelanguage.googleapis.com".into(),
                    api_key: "AIzaSyTest12345678901234567890".into(),
                    enabled: true,
                    priority: 2,
                    user_agent: None,
                    models: ModelConfig::default(),
                    available_models: vec![],
                    cooldown_secs: 60,
                    timeout_ms: None,
                },
            ],
            health: HashMap::new(),
        };
        pool.health
            .insert("p1".into(), ProviderRuntimeHealth::new_healthy());
        pool.health
            .insert("p2".into(), ProviderRuntimeHealth::new_healthy());

        let before: Vec<String> = pool
            .ordered_candidates()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(before, vec!["p1", "p2"]);

        pool.record_failure("p1", 429, "rate limit", true, true);
        let after: Vec<String> = pool
            .ordered_candidates()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(after, vec!["p2", "p1"]);

        pool.reset_health(Some("p1"));
        let recovered: Vec<String> = pool
            .ordered_candidates()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(recovered, vec!["p1", "p2"]);
    }
}
