use crate::config::{mask_api_key, platform_account_file_path, redact_secrets, ModelConfig};
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::time::Duration;

fn default_base_url() -> String {
    "https://agentrouter.org".to_string()
}

fn default_quota_per_unit() -> f64 {
    500_000.0
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformAccountConfig {
    #[serde(default = "default_base_url")]
    pub base_url: String,
    #[serde(default)]
    pub system_access_token: String,
    #[serde(default)]
    pub user_id: String,
    #[serde(default = "default_true")]
    pub auto_sync_models: bool,
    #[serde(default = "default_true")]
    pub auto_daily_checkin: bool,
    #[serde(default = "default_quota_per_unit")]
    pub quota_per_unit: f64,
    #[serde(default)]
    pub last_checkin_date: Option<String>,
    #[serde(default)]
    pub last_checkin_status: Option<String>,
    #[serde(default)]
    pub last_checkin_message: Option<String>,
    #[serde(default)]
    pub last_balance_usd: Option<f64>,
    #[serde(default)]
    pub last_used_usd: Option<f64>,
    #[serde(default)]
    pub last_request_count: Option<u64>,
    #[serde(default)]
    pub last_group: Option<String>,
    #[serde(default)]
    pub last_username: Option<String>,
    #[serde(default)]
    pub last_models: Vec<String>,
    #[serde(default)]
    pub last_synced_at: Option<String>,
}

impl Default for PlatformAccountConfig {
    fn default() -> Self {
        Self {
            base_url: default_base_url(),
            system_access_token: String::new(),
            user_id: String::new(),
            auto_sync_models: true,
            auto_daily_checkin: true,
            quota_per_unit: default_quota_per_unit(),
            last_checkin_date: None,
            last_checkin_status: None,
            last_checkin_message: None,
            last_balance_usd: None,
            last_used_usd: None,
            last_request_count: None,
            last_group: None,
            last_username: None,
            last_models: Vec::new(),
            last_synced_at: None,
        }
    }
}

impl PlatformAccountConfig {
    pub fn load_or_default() -> Self {
        let path = platform_account_file_path();
        if path.exists() {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_json::from_str::<PlatformAccountConfig>(&raw) {
                    return parsed;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = platform_account_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        fs::write(path, json)
    }

    pub fn is_configured(&self) -> bool {
        !self.base_url.trim().is_empty() && !self.system_access_token.trim().is_empty()
    }

    pub fn to_public_json(&self) -> Value {
        json!({
            "baseUrl": self.base_url,
            "configured": self.is_configured(),
            "tokenMasked": mask_api_key(&self.system_access_token),
            "userId": self.user_id,
            "autoSyncModels": self.auto_sync_models,
            "autoDailyCheckin": self.auto_daily_checkin,
            "quotaPerUnit": self.quota_per_unit,
            "lastCheckinDate": self.last_checkin_date,
            "lastCheckinStatus": self.last_checkin_status,
            "lastCheckinMessage": self.last_checkin_message,
            "lastBalanceUsd": self.last_balance_usd,
            "lastUsedUsd": self.last_used_usd,
            "lastRequestCount": self.last_request_count,
            "lastGroup": self.last_group,
            "lastUsername": self.last_username,
            "lastModels": self.last_models,
            "lastSyncedAt": self.last_synced_at,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub user_id: i64,
    pub username: String,
    pub display_name: String,
    pub group: String,
    pub quota_raw: i64,
    pub used_quota_raw: i64,
    pub balance_usd: f64,
    pub used_usd: f64,
    pub request_count: u64,
    pub quota_per_unit: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformTokenInfo {
    pub id: i64,
    pub name: String,
    pub key: String,
    pub key_masked: String,
    pub status: i64,
    pub remain_quota_raw: i64,
    pub remain_quota_usd: f64,
    pub used_quota_raw: i64,
    pub used_quota_usd: f64,
    pub unlimited_quota: bool,
    pub model_limits_enabled: bool,
    pub model_limits: Vec<String>,
    pub group: String,
    pub expired_time: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenMutationRequest {
    #[serde(default)]
    pub id: Option<i64>,
    pub name: String,
    #[serde(default = "default_status_enabled")]
    pub status: i64,
    #[serde(default)]
    pub remain_quota_usd: f64,
    #[serde(default)]
    pub unlimited_quota: bool,
    #[serde(default)]
    pub model_limits_enabled: bool,
    #[serde(default)]
    pub model_limits: Vec<String>,
    #[serde(default)]
    pub group: String,
    #[serde(default = "default_never_expire")]
    pub expired_time: i64,
}

fn default_status_enabled() -> i64 {
    1
}
fn default_never_expire() -> i64 {
    -1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckinResult {
    pub ok: bool,
    pub status: String,
    pub message: String,
    pub date: String,
    pub balance_before_usd: Option<f64>,
    pub balance_after_usd: Option<f64>,
    pub credited_usd: Option<f64>,
    pub dashboard_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformApiError {
    pub status: u16,
    pub waf_or_browser_required: bool,
    pub message: String,
}

fn looks_like_waf_or_html(body: &str, status: u16) -> bool {
    let l = body.trim_start().to_ascii_lowercase();
    l.starts_with("<!doctype")
        || l.starts_with("<html")
        || l.contains("acw_sc__v2")
        || l.contains("just a moment")
        || l.contains("cf-challenge")
        || l.contains("turnstile")
        || (status == 403 && l.contains("cloudflare"))
}

/// Normalize a New-API / AgentRouter user ID string so copy-pasted badges like
/// `"ID: 33989"` or `"#33989"` become `"33989"`.
pub fn normalize_user_id(raw: &str) -> String {
    let mut s = raw.trim();
    for prefix in ["ID:", "id:", "Id:", "UID:", "uid:", "#"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim();
        }
    }
    s.to_string()
}

fn enrich_platform_error_message(msg: &str) -> String {
    let clean = redact_secrets(msg);
    let lower = clean.to_ascii_lowercase();
    if lower.contains("new-api-user") || lower.contains("rix-api-user") {
        format!(
            "{clean} — Verify that 'New-Api-User ID' exactly matches the numeric ID shown next to your username on the platform dashboard (e.g. ID: 33989)."
        )
    } else {
        clean
    }
}

pub struct PlatformApiClient {
    http: Client,
}

impl Default for PlatformApiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformApiClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .connect_timeout(Duration::from_secs(10))
            .user_agent("AuraBridge/2.2")
            .build()
            .expect("platform api client build failed");
        Self { http }
    }

    fn apply_auth(
        &self,
        builder: reqwest::RequestBuilder,
        cfg: &PlatformAccountConfig,
    ) -> reqwest::RequestBuilder {
        let mut b = builder
            .header("Accept", "application/json")
            .header("Content-Type", "application/json");
        let token = cfg.system_access_token.trim();
        if !token.is_empty() {
            b = b.header("Authorization", format!("Bearer {token}"));
        }
        let uid = normalize_user_id(&cfg.user_id);
        if !uid.is_empty() {
            b = b.header("New-Api-User", &uid).header("Rix-Api-User", &uid);
        }
        b
    }

    async fn parse_new_api_response(
        &self,
        resp: reqwest::Response,
    ) -> Result<Value, PlatformApiError> {
        let status = resp.status().as_u16();
        let text = resp.text().await.unwrap_or_default();
        if looks_like_waf_or_html(&text, status) {
            return Err(PlatformApiError {
                status,
                waf_or_browser_required: true,
                message: "Platform returned a browser/WAF verification page. Open the dashboard directly in your browser to complete verification.".to_string(),
            });
        }
        let parsed: Value = serde_json::from_str(&text).map_err(|_| PlatformApiError {
            status,
            waf_or_browser_required: false,
            message: redact_secrets(&format!(
                "HTTP {status}: {}",
                text.chars().take(240).collect::<String>()
            )),
        })?;
        if !(200..300).contains(&status) {
            let msg = parsed
                .get("message")
                .or_else(|| parsed.get("error").and_then(|e| e.get("message")))
                .and_then(Value::as_str)
                .unwrap_or("Platform API error");
            return Err(PlatformApiError {
                status,
                waf_or_browser_required: false,
                message: enrich_platform_error_message(msg),
            });
        }
        if parsed.get("success").and_then(Value::as_bool) == Some(false) {
            let msg = parsed
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Request rejected by platform API");
            return Err(PlatformApiError {
                status,
                waf_or_browser_required: false,
                message: enrich_platform_error_message(msg),
            });
        }
        Ok(parsed)
    }

    pub async fn fetch_quota_per_unit(&self, base_url: &str) -> f64 {
        let url = format!("{}/api/status", base_url.trim_end_matches('/'));
        if let Ok(resp) = self.http.get(&url).header("Accept", "application/json").send().await {
            if let Ok(parsed) = self.parse_new_api_response(resp).await {
                if let Some(qpu) = parsed
                    .get("data")
                    .and_then(|d| d.get("quota_per_unit"))
                    .and_then(Value::as_f64)
                {
                    if qpu > 0.0 {
                        return qpu;
                    }
                }
            }
        }
        default_quota_per_unit()
    }

    pub async fn fetch_account_summary(
        &self,
        cfg: &PlatformAccountConfig,
    ) -> Result<AccountSummary, PlatformApiError> {
        if !cfg.is_configured() {
            return Err(PlatformApiError {
                status: 400,
                waf_or_browser_required: false,
                message: "System Access Token is not configured yet.".to_string(),
            });
        }
        let base = cfg.base_url.trim_end_matches('/');
        let qpu = self.fetch_quota_per_unit(base).await;
        let url = format!("{base}/api/user/self");
        let resp = self
            .apply_auth(self.http.get(&url), cfg)
            .send()
            .await
            .map_err(|e| PlatformApiError {
                status: 502,
                waf_or_browser_required: false,
                message: redact_secrets(&e.to_string()),
            })?;
        let parsed = self.parse_new_api_response(resp).await?;
        let d = parsed.get("data").unwrap_or(&parsed);
        let quota_raw = d.get("quota").and_then(Value::as_i64).unwrap_or(0);
        let used_raw = d.get("used_quota").and_then(Value::as_i64).unwrap_or(0);
        Ok(AccountSummary {
            user_id: d.get("id").and_then(Value::as_i64).unwrap_or(0),
            username: d
                .get("username")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            display_name: d
                .get("display_name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            group: d
                .get("group")
                .and_then(Value::as_str)
                .unwrap_or("default")
                .to_string(),
            quota_raw,
            used_quota_raw: used_raw,
            balance_usd: (quota_raw as f64 / qpu * 100.0).round() / 100.0,
            used_usd: (used_raw as f64 / qpu * 100.0).round() / 100.0,
            request_count: d.get("request_count").and_then(Value::as_u64).unwrap_or(0),
            quota_per_unit: qpu,
        })
    }

    pub async fn fetch_available_models(
        &self,
        cfg: &PlatformAccountConfig,
    ) -> Result<Vec<String>, PlatformApiError> {
        if !cfg.is_configured() {
            return Err(PlatformApiError {
                status: 400,
                waf_or_browser_required: false,
                message: "System Access Token is not configured yet.".to_string(),
            });
        }
        let base = cfg.base_url.trim_end_matches('/');
        let url = format!("{base}/api/user/models");
        let resp = self
            .apply_auth(self.http.get(&url), cfg)
            .send()
            .await
            .map_err(|e| PlatformApiError {
                status: 502,
                waf_or_browser_required: false,
                message: redact_secrets(&e.to_string()),
            })?;
        let parsed = self.parse_new_api_response(resp).await?;
        let mut models = Vec::new();
        if let Some(arr) = parsed.get("data").and_then(Value::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    let clean = s.trim();
                    if !clean.is_empty() && !models.iter().any(|m| m == clean) {
                        models.push(clean.to_string());
                    }
                } else if let Some(s) = item.get("id").and_then(Value::as_str) {
                    let clean = s.trim();
                    if !clean.is_empty() && !models.iter().any(|m| m == clean) {
                        models.push(clean.to_string());
                    }
                }
            }
        }
        models.sort();
        Ok(models)
    }

    pub async fn list_tokens(
        &self,
        cfg: &PlatformAccountConfig,
    ) -> Result<Vec<PlatformTokenInfo>, PlatformApiError> {
        if !cfg.is_configured() {
            return Err(PlatformApiError {
                status: 400,
                waf_or_browser_required: false,
                message: "System Access Token is not configured yet.".to_string(),
            });
        }
        let base = cfg.base_url.trim_end_matches('/');
        let qpu = cfg.quota_per_unit.max(1.0);
        let url = format!("{base}/api/token/?p=0&size=100");
        let resp = self
            .apply_auth(self.http.get(&url), cfg)
            .send()
            .await
            .map_err(|e| PlatformApiError {
                status: 502,
                waf_or_browser_required: false,
                message: redact_secrets(&e.to_string()),
            })?;
        let parsed = self.parse_new_api_response(resp).await?;

        // Support both classic `{ data: [...] }` and New-API paginated `{ data: { items: [...] } }`
        let items = parsed
            .get("data")
            .and_then(|d| {
                d.as_array()
                    .or_else(|| d.get("items").and_then(Value::as_array))
            })
            .cloned()
            .unwrap_or_default();

        let mut tokens = Vec::new();
        for item in items {
            let raw_key = item.get("key").and_then(Value::as_str).unwrap_or("");
            let full_key = if raw_key.is_empty() || raw_key.starts_with("sk-") {
                raw_key.to_string()
            } else {
                format!("sk-{raw_key}")
            };
            let remain_raw = item.get("remain_quota").and_then(Value::as_i64).unwrap_or(0);
            let used_raw = item.get("used_quota").and_then(Value::as_i64).unwrap_or(0);
            let limits_str = item
                .get("model_limits")
                .and_then(Value::as_str)
                .unwrap_or("");
            let model_limits: Vec<String> = limits_str
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();

            tokens.push(PlatformTokenInfo {
                id: item.get("id").and_then(Value::as_i64).unwrap_or(0),
                name: item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Unnamed")
                    .to_string(),
                key_masked: mask_api_key(&full_key),
                key: full_key,
                status: item.get("status").and_then(Value::as_i64).unwrap_or(1),
                remain_quota_raw: remain_raw,
                remain_quota_usd: (remain_raw as f64 / qpu * 100.0).round() / 100.0,
                used_quota_raw: used_raw,
                used_quota_usd: (used_raw as f64 / qpu * 100.0).round() / 100.0,
                unlimited_quota: item
                    .get("unlimited_quota")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                model_limits_enabled: item
                    .get("model_limits_enabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                model_limits,
                group: item
                    .get("group")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                expired_time: item.get("expired_time").and_then(Value::as_i64).unwrap_or(-1),
            });
        }
        Ok(tokens)
    }

    pub async fn create_token(
        &self,
        cfg: &PlatformAccountConfig,
        req: &TokenMutationRequest,
    ) -> Result<Value, PlatformApiError> {
        let base = cfg.base_url.trim_end_matches('/');
        let qpu = cfg.quota_per_unit.max(1.0);
        let remain_raw = (req.remain_quota_usd.max(0.0) * qpu).round() as i64;
        let model_limits_csv = req
            .model_limits
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        let body = json!({
            "name": req.name.trim(),
            "remain_quota": remain_raw,
            "unlimited_quota": req.unlimited_quota,
            "expired_time": req.expired_time,
            "model_limits_enabled": req.model_limits_enabled,
            "model_limits": model_limits_csv,
            "allow_ips": "",
            "group": req.group.trim(),
        });
        let url = format!("{base}/api/token/");
        let resp = self
            .apply_auth(self.http.post(&url), cfg)
            .json(&body)
            .send()
            .await
            .map_err(|e| PlatformApiError {
                status: 502,
                waf_or_browser_required: false,
                message: redact_secrets(&e.to_string()),
            })?;
        self.parse_new_api_response(resp).await
    }

    pub async fn update_token(
        &self,
        cfg: &PlatformAccountConfig,
        req: &TokenMutationRequest,
    ) -> Result<Value, PlatformApiError> {
        let Some(id) = req.id else {
            return Err(PlatformApiError {
                status: 400,
                waf_or_browser_required: false,
                message: "Token ID is required to update an existing token.".to_string(),
            });
        };
        let base = cfg.base_url.trim_end_matches('/');
        let qpu = cfg.quota_per_unit.max(1.0);
        let remain_raw = (req.remain_quota_usd.max(0.0) * qpu).round() as i64;
        let model_limits_csv = req
            .model_limits
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(",");
        let body = json!({
            "id": id,
            "name": req.name.trim(),
            "status": req.status,
            "remain_quota": remain_raw,
            "unlimited_quota": req.unlimited_quota,
            "expired_time": req.expired_time,
            "model_limits_enabled": req.model_limits_enabled,
            "model_limits": model_limits_csv,
            "group": req.group.trim(),
        });
        let url = format!("{base}/api/token/");
        let resp = self
            .apply_auth(self.http.put(&url), cfg)
            .json(&body)
            .send()
            .await
            .map_err(|e| PlatformApiError {
                status: 502,
                waf_or_browser_required: false,
                message: redact_secrets(&e.to_string()),
            })?;
        self.parse_new_api_response(resp).await
    }

    pub async fn delete_token(
        &self,
        cfg: &PlatformAccountConfig,
        token_id: i64,
    ) -> Result<Value, PlatformApiError> {
        let base = cfg.base_url.trim_end_matches('/');
        let url = format!("{base}/api/token/{token_id}");
        let resp = self
            .apply_auth(self.http.delete(&url), cfg)
            .send()
            .await
            .map_err(|e| PlatformApiError {
                status: 502,
                waf_or_browser_required: false,
                message: redact_secrets(&e.to_string()),
            })?;
        self.parse_new_api_response(resp).await
    }

    pub async fn fetch_usage_logs(
        &self,
        cfg: &PlatformAccountConfig,
        size: usize,
    ) -> Result<Vec<Value>, PlatformApiError> {
        if !cfg.is_configured() {
            return Err(PlatformApiError {
                status: 400,
                waf_or_browser_required: false,
                message: "System Access Token is not configured yet.".to_string(),
            });
        }
        let base = cfg.base_url.trim_end_matches('/');
        let qpu = cfg.quota_per_unit.max(1.0);
        let url = format!("{base}/api/log/self?p=0&size={}", size.clamp(1, 50));
        let resp = self
            .apply_auth(self.http.get(&url), cfg)
            .send()
            .await
            .map_err(|e| PlatformApiError {
                status: 502,
                waf_or_browser_required: false,
                message: redact_secrets(&e.to_string()),
            })?;
        let parsed = self.parse_new_api_response(resp).await?;
        let items = parsed
            .get("data")
            .and_then(|d| {
                d.as_array()
                    .or_else(|| d.get("items").and_then(Value::as_array))
            })
            .cloned()
            .unwrap_or_default();

        let logs = items
            .into_iter()
            .map(|row| {
                let quota_raw = row.get("quota").and_then(Value::as_i64).unwrap_or(0);
                let cost_usd = (quota_raw as f64 / qpu * 10000.0).round() / 10000.0;
                json!({
                    "id": row.get("id").and_then(Value::as_i64).unwrap_or(0),
                    "createdAt": row.get("created_at").and_then(Value::as_i64).unwrap_or(0),
                    "modelName": row.get("model_name").and_then(Value::as_str).unwrap_or(""),
                    "tokenName": row.get("token_name").and_then(Value::as_str).unwrap_or(""),
                    "promptTokens": row.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0),
                    "completionTokens": row.get("completion_tokens").and_then(Value::as_u64).unwrap_or(0),
                    "costUsd": cost_usd,
                    "useTime": row.get("use_time").and_then(Value::as_u64).unwrap_or(0),
                    "content": row.get("content").and_then(Value::as_str).unwrap_or(""),
                })
            })
            .collect();
        Ok(logs)
    }

    /// Performs a sanctioned daily account check-in via official New-API `/api/user/checkin`
    /// and `/api/user/self` endpoints. Never bypasses WAF/CAPTCHA — if browser verification is
    /// required by the platform, reports `browser_required` honestly with the dashboard URL.
    pub async fn trigger_daily_checkin(
        &self,
        cfg: &PlatformAccountConfig,
    ) -> CheckinResult {
        let base = cfg.base_url.trim_end_matches('/');
        let dashboard_url = format!("{base}/console/personal");
        let today = Utc::now().format("%Y-%m-%d").to_string();

        if !cfg.is_configured() {
            return CheckinResult {
                ok: false,
                status: "not_configured".to_string(),
                message: "Configure your System Access Token and User ID first.".to_string(),
                date: today,
                balance_before_usd: None,
                balance_after_usd: None,
                credited_usd: None,
                dashboard_url,
            };
        }

        let before = self.fetch_account_summary(cfg).await;
        let balance_before = before.as_ref().ok().map(|s| s.balance_usd);
        if let Err(ref e) = before {
            if e.waf_or_browser_required {
                return CheckinResult {
                    ok: false,
                    status: "browser_required".to_string(),
                    message: e.message.clone(),
                    date: today,
                    balance_before_usd: None,
                    balance_after_usd: None,
                    credited_usd: None,
                    dashboard_url,
                };
            }
        }

        let checkin_url = format!("{base}/api/user/checkin");
        let checkin_resp = self
            .apply_auth(self.http.post(&checkin_url), cfg)
            .json(&json!({}))
            .send()
            .await;

        match checkin_resp {
            Ok(resp) => {
                let http_status = resp.status().as_u16();
                match self.parse_new_api_response(resp).await {
                    Ok(parsed) => {
                        let after = self.fetch_account_summary(cfg).await.ok();
                        let balance_after = after.as_ref().map(|s| s.balance_usd).or(balance_before);
                        let credited = match (balance_before, balance_after) {
                            (Some(b), Some(a)) if a > b => Some(((a - b) * 100.0).round() / 100.0),
                            _ => parsed
                                .get("data")
                                .and_then(|d| d.get("quota_awarded"))
                                .and_then(Value::as_f64)
                                .map(|q| (q / cfg.quota_per_unit.max(1.0) * 100.0).round() / 100.0),
                        };
                        let msg = parsed
                            .get("message")
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                            .unwrap_or_else(|| "Daily check-in completed via API.".to_string());
                        CheckinResult {
                            ok: true,
                            status: "checked_in".to_string(),
                            message: msg,
                            date: today,
                            balance_before_usd: balance_before,
                            balance_after_usd: balance_after,
                            credited_usd: credited,
                            dashboard_url,
                        }
                    }
                    Err(e) => {
                        let lower = e.message.to_ascii_lowercase();
                        if e.waf_or_browser_required {
                            CheckinResult {
                                ok: false,
                                status: "browser_required".to_string(),
                                message: e.message,
                                date: today,
                                balance_before_usd: balance_before,
                                balance_after_usd: balance_before,
                                credited_usd: None,
                                dashboard_url,
                            }
                        } else if lower.contains("already") || lower.contains("已签到") || lower.contains("checked") {
                            CheckinResult {
                                ok: true,
                                status: "already_checked_in".to_string(),
                                message: e.message,
                                date: today,
                                balance_before_usd: balance_before,
                                balance_after_usd: balance_before,
                                credited_usd: Some(0.0),
                                dashboard_url,
                            }
                        } else if http_status == 404 || http_status == 405 {
                            // Platform triggers daily bonus on /api/user/self or interactive login
                            let after = self.fetch_account_summary(cfg).await.ok();
                            let balance_after = after.as_ref().map(|s| s.balance_usd).or(balance_before);
                            let credited = match (balance_before, balance_after) {
                                (Some(b), Some(a)) if a > b => Some(((a - b) * 100.0).round() / 100.0),
                                _ => None,
                            };
                            CheckinResult {
                                ok: balance_after.is_some(),
                                status: "browser_recommended".to_string(),
                                message: "Account balance refreshed via /api/user/self. This platform does not expose a standalone /api/user/checkin route — open the dashboard if browser login is required for daily bonus.".to_string(),
                                date: today,
                                balance_before_usd: balance_before,
                                balance_after_usd: balance_after,
                                credited_usd: credited,
                                dashboard_url,
                            }
                        } else {
                            CheckinResult {
                                ok: false,
                                status: "error".to_string(),
                                message: e.message,
                                date: today,
                                balance_before_usd: balance_before,
                                balance_after_usd: balance_before,
                                credited_usd: None,
                                dashboard_url,
                            }
                        }
                    }
                }
            }
            Err(e) => CheckinResult {
                ok: false,
                status: "error".to_string(),
                message: redact_secrets(&e.to_string()),
                date: today,
                balance_before_usd: balance_before,
                balance_after_usd: balance_before,
                credited_usd: None,
                dashboard_url,
            },
        }
    }
}

/// Automatically suggests optimal Opus / Sonnet / Haiku tier mapping from discovered models.
pub fn suggest_tier_mapping(models: &[String]) -> ModelConfig {
    if models.is_empty() {
        return ModelConfig::default();
    }
    let find_matching = |patterns: &[&str]| -> Option<String> {
        for pat in patterns {
            if let Some(found) = models
                .iter()
                .find(|m| m.to_ascii_lowercase().contains(pat))
            {
                return Some(found.clone());
            }
        }
        None
    };

    let opus = find_matching(&[
        "gemini-4-neon",
        "opus",
        "gemini-3-pro",
        "gemini-2.5-pro",
        "gpt-6",
        "gpt-5",
        "pro",
        "neon",
        "reasoner",
    ])
    .unwrap_or_else(|| models[0].clone());

    let sonnet = find_matching(&[
        "gemini-4-carbon",
        "sonnet",
        "gemini-2.5-flash",
        "carbon",
        "astra",
        "deepseek-v",
        "deepseek-chat",
    ])
    .unwrap_or_else(|| opus.clone());

    let haiku = find_matching(&[
        "deepseek-v4.1-flash",
        "flash-lite",
        "haiku",
        "flash",
        "mini",
        "deepseek",
    ])
    .unwrap_or_else(|| sonnet.clone());

    ModelConfig {
        default: opus.clone(),
        opus,
        sonnet,
        haiku,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{routing::{delete, get, post}, Json, Router};

    #[tokio::test]
    async fn fetches_summary_models_tokens_and_checkin_from_mock_new_api() {
        let app = Router::new()
            .route(
                "/api/status",
                get(|| async { Json(json!({ "success": true, "data": { "quota_per_unit": 500000 } })) }),
            )
            .route(
                "/api/user/self",
                get(|| async {
                    Json(json!({
                        "success": true,
                        "data": {
                            "id": 42,
                            "username": "youssef",
                            "display_name": "Youssef",
                            "group": "core",
                            "quota": 471755000,
                            "used_quota": 615745000,
                            "request_count": 10586
                        }
                    }))
                }),
            )
            .route(
                "/api/user/models",
                get(|| async {
                    Json(json!({
                        "success": true,
                        "data": ["deepseek-v4.1-flash", "gemini-4-carbon", "gemini-4-neon"]
                    }))
                }),
            )
            .route(
                "/api/token/",
                get(|| async {
                    Json(json!({
                        "success": true,
                        "data": {
                            "items": [{
                                "id": 7,
                                "name": "Main Key",
                                "key": "abcdef1234567890abcdef",
                                "status": 1,
                                "remain_quota": 25000000,
                                "used_quota": 5000000,
                                "unlimited_quota": false,
                                "model_limits_enabled": true,
                                "model_limits": "gemini-4-neon,gemini-4-carbon",
                                "group": "core",
                                "expired_time": -1
                            }]
                        }
                    }))
                })
                .post(|| async { Json(json!({ "success": true, "message": "created" })) })
                .put(|| async { Json(json!({ "success": true, "message": "updated" })) }),
            )
            .route(
                "/api/token/{id}",
                delete(|| async { Json(json!({ "success": true, "message": "deleted" })) }),
            )
            .route(
                "/api/user/checkin",
                post(|| async {
                    Json(json!({ "success": true, "message": "Checked in! +$25", "data": { "quota_awarded": 12500000 } }))
                }),
            );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let cfg = PlatformAccountConfig {
            base_url: format!("http://{addr}"),
            system_access_token: "sys-token-12345".into(),
            user_id: "42".into(),
            ..PlatformAccountConfig::default()
        };

        let client = PlatformApiClient::new();
        let summary = client.fetch_account_summary(&cfg).await.unwrap();
        assert_eq!(summary.group, "core");
        assert_eq!(summary.request_count, 10586);
        assert!((summary.balance_usd - 943.51).abs() < 0.01);
        assert!((summary.used_usd - 1231.49).abs() < 0.01);

        let models = client.fetch_available_models(&cfg).await.unwrap();
        assert_eq!(models.len(), 3);
        let mapped = suggest_tier_mapping(&models);
        assert_eq!(mapped.opus, "gemini-4-neon");
        assert_eq!(mapped.sonnet, "gemini-4-carbon");
        assert_eq!(mapped.haiku, "deepseek-v4.1-flash");

        let tokens = client.list_tokens(&cfg).await.unwrap();
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].key, "sk-abcdef1234567890abcdef");
        assert_eq!(tokens[0].model_limits, vec!["gemini-4-neon", "gemini-4-carbon"]);

        let checkin = client.trigger_daily_checkin(&cfg).await;
        assert!(checkin.ok);
        assert_eq!(checkin.credited_usd, Some(25.0));

        srv.abort();
    }

    #[test]
    fn normalizes_user_id_and_enriches_mismatch_errors() {
        assert_eq!(normalize_user_id(" 33989 "), "33989");
        assert_eq!(normalize_user_id("ID: 33989"), "33989");
        assert_eq!(normalize_user_id("#33989"), "33989");
        assert_eq!(normalize_user_id("uid: 42"), "42");

        let enriched = enrich_platform_error_message("无权进行此操作，New-Api-User 与登录用户不匹配");
        assert!(enriched.contains("New-Api-User"));
        assert!(enriched.contains("numeric ID"));
    }
}
