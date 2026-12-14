use crate::app_sync::{
    apply_all_detected, apply_claude_code, apply_claude_desktop, apply_deepseek_harness,
    apply_gemini_cli, get_app_status,
};
use crate::config::{
    load_config, mask_api_key, persist_env_updates, redact_secrets, BridgeConfig, LocalAuthStore,
    LocalClientKey,
};
use crate::context_opt::{
    estimate_generic_json_tokens, optimize_anthropic_request, ContextOptConfig, ContextOptPreset,
};
use crate::gemini::{
    convert_anthropic_json_to_gemini_response, convert_anthropic_to_gemini,
    convert_gemini_json_to_anthropic, convert_gemini_to_anthropic_request,
    AnthropicToGeminiStreamAdapter, GeminiToAnthropicStreamProcessor, ThoughtSignatureCache,
};
use crate::openai_chat::{
    convert_anthropic_json_to_chat_response, convert_anthropic_json_to_responses,
    convert_anthropic_to_chat, convert_chat_json_to_anthropic, convert_chat_to_anthropic_request,
    convert_responses_to_anthropic_request, AnthropicToChatStreamAdapter,
    AnthropicToResponsesStreamAdapter, ChatToAnthropicStreamProcessor,
};
use crate::platform_api::{
    suggest_tier_mapping, PlatformAccountConfig, PlatformApiClient, TokenMutationRequest,
};
use crate::providers::{
    builtin_provider_presets, ProviderEntry, ProviderKind, ProviderPool, UpstreamProtocol,
};
use crate::router::{resolve_effective_protocol, resolve_model_for_provider};
use crate::shield::{should_failover_error, StreamCallbackEvent, UpstreamBridgeError, UpstreamClient};
use crate::stream::{
    convert_responses_json_to_anthropic, ResponsesToAnthropicStreamProcessor,
};
use crate::telemetry::{detect_client_agent_with_config, TelemetryStore};
use crate::translator::{convert_anthropic_to_responses, estimate_anthropic_input_tokens};
use crate::updater::check_github_updates;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Method, Request, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Json, Response};
use axum::routing::{get, post};
use axum::Router;
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

const UI_INDEX_HTML: &str = include_str!("../../../ui/index.html");
const UI_STYLES_CSS: &str = include_str!("../../../ui/styles.css");
const UI_APP_JS: &str = include_str!("../../../ui/app.js");
const UI_ICONS_JS: &str = include_str!("../../../ui/icons.js");

pub struct BridgeState {
    pub config: RwLock<BridgeConfig>,
    pub local_auth: RwLock<LocalAuthStore>,
    pub providers: RwLock<ProviderPool>,
    pub context_opt: RwLock<ContextOptConfig>,
    pub platform_account: RwLock<PlatformAccountConfig>,
    pub thought_sigs: ThoughtSignatureCache,
    pub telemetry: Mutex<TelemetryStore>,
    pub upstream: UpstreamClient,
    pub platform_client: PlatformApiClient,
    pub started_at: Instant,
    pub version: String,
}

impl BridgeState {
    pub fn new(version: String) -> Arc<Self> {
        let cfg = load_config();
        let local_auth = LocalAuthStore::load_or_init(Some(&cfg.local_bridge_key));
        let providers = ProviderPool::load_or_migrate(&cfg);
        let context_opt = ContextOptConfig::load_or_default();
        let platform_account = PlatformAccountConfig::load_or_default();
        Arc::new(Self {
            config: RwLock::new(cfg),
            local_auth: RwLock::new(local_auth),
            providers: RwLock::new(providers),
            context_opt: RwLock::new(context_opt),
            platform_account: RwLock::new(platform_account),
            thought_sigs: ThoughtSignatureCache::new(),
            telemetry: Mutex::new(TelemetryStore::load_or_migrate()),
            upstream: UpstreamClient::new(),
            platform_client: PlatformApiClient::new(),
            started_at: Instant::now(),
            version,
        })
    }

    pub fn reload_config(&self) {
        let fresh = load_config();
        let auth = LocalAuthStore::load_or_init(Some(&fresh.local_bridge_key));
        let prov = ProviderPool::load_or_migrate(&fresh);
        let copt = ContextOptConfig::load_or_default();
        let plat = PlatformAccountConfig::load_or_default();
        *self.config.write().unwrap() = fresh;
        *self.local_auth.write().unwrap() = auth;
        *self.providers.write().unwrap() = prov;
        *self.context_opt.write().unwrap() = copt;
        *self.platform_account.write().unwrap() = plat;
    }

    /// Spawns background hourly check for daily account check-in & live model sync.
    pub fn spawn_background_scheduler(self: &Arc<Self>) {
        let st = Arc::clone(self);
        tokio::spawn(async move {
            // Delay initial check slightly so UI cold-start is instant
            tokio::time::sleep(Duration::from_secs(12)).await;
            loop {
                let plat_cfg = st.platform_account.read().unwrap().clone();
                if plat_cfg.is_configured() {
                    let today = Utc::now().format("%Y-%m-%d").to_string();
                    let needs_checkin = plat_cfg.auto_daily_checkin
                        && plat_cfg.last_checkin_date.as_deref() != Some(today.as_str());
                    if needs_checkin {
                        let res = st.platform_client.trigger_daily_checkin(&plat_cfg).await;
                        let mut w = st.platform_account.write().unwrap();
                        if res.ok {
                            w.last_checkin_date = Some(res.date.clone());
                        }
                        w.last_checkin_status = Some(res.status.clone());
                        w.last_checkin_message = Some(res.message.clone());
                        if let Some(bal) = res.balance_after_usd {
                            w.last_balance_usd = Some(bal);
                        }
                        w.last_synced_at = Some(Utc::now().to_rfc3339());
                        let _ = w.save();
                    }
                    if plat_cfg.auto_sync_models {
                        if let Ok(models) = st.platform_client.fetch_available_models(&plat_cfg).await
                        {
                            if !models.is_empty() {
                                {
                                    let mut w = st.platform_account.write().unwrap();
                                    w.last_models = models.clone();
                                    w.last_synced_at = Some(Utc::now().to_rfc3339());
                                    let _ = w.save();
                                }
                                let mut pool = st.providers.write().unwrap();
                                if let Some(p) = pool.providers.iter_mut().find(|p| {
                                    p.base_url
                                        .eq_ignore_ascii_case(plat_cfg.base_url.trim_end_matches('/'))
                                        || p.kind == ProviderKind::NewApi
                                }) {
                                    p.available_models = models;
                                    let _ = pool.save();
                                }
                            }
                        }
                    }
                }
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
        });
    }
}

#[derive(Deserialize, Default)]
struct AuthQuery {
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    alt: Option<String>,
}

fn extract_client_key(headers: &HeaderMap, query_key: Option<&str>) -> String {
    if let Some(v) = headers.get("x-api-key").and_then(|h| h.to_str().ok()) {
        if !v.trim().is_empty() {
            return v.trim().to_string();
        }
    }
    if let Some(v) = headers.get("x-goog-api-key").and_then(|h| h.to_str().ok()) {
        if !v.trim().is_empty() {
            return v.trim().to_string();
        }
    }
    if let Some(v) = headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
    {
        if v.len() > 7 && v[..7].eq_ignore_ascii_case("bearer ") {
            return v[7..].trim().to_string();
        }
    }
    if let Some(qk) = query_key {
        if !qk.trim().is_empty() {
            return qk.trim().to_string();
        }
    }
    String::new()
}

fn verify_local_client_auth(
    state: &BridgeState,
    headers: &HeaderMap,
    query_key: Option<&str>,
) -> Result<(), String> {
    let require = state.local_auth.read().unwrap().require_local_auth;
    if !require {
        return Ok(());
    }
    let presented = extract_client_key(headers, query_key);
    let matched_id = state.local_auth.read().unwrap().is_valid_key(&presented);
    match matched_id {
        Some(key_id) => {
            if key_id != "primary" {
                state.local_auth.write().unwrap().record_key_usage(&key_id);
            }
            Ok(())
        }
        None => Err(
            "Invalid or missing AuraBridge local access key. Sync your app in AuraBridge (Connected Apps) or copy your Local Bridge Key from Security settings.".to_string(),
        ),
    }
}

fn map_anthropic_error_type(status: u16, is_rate_limit: bool) -> &'static str {
    if is_rate_limit || status == 429 {
        return "rate_limit_error";
    }
    match status {
        400 => "invalid_request_error",
        401 => "authentication_error",
        403 => "permission_error",
        404 => "not_found_error",
        413 => "request_too_large",
        503 | 529 => "overloaded_error",
        _ => "api_error",
    }
}

fn error_response_with_retry(
    status: StatusCode,
    retry_after: Option<u64>,
    body: Value,
) -> Response {
    let mut resp = (status, Json(body)).into_response();
    if status == StatusCode::TOO_MANY_REQUESTS {
        let secs = retry_after.unwrap_or(15).to_string();
        if let Ok(hv) = HeaderValue::from_str(&secs) {
            resp.headers_mut()
                .insert(HeaderName::from_static("retry-after"), hv);
        }
    }
    resp
}

fn build_protocol_error(
    caller_format: &str,
    status: u16,
    is_rate_limit: bool,
    retry_after: Option<u64>,
    message: &str,
) -> Response {
    let clean_msg = redact_secrets(message);
    let sc = StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_GATEWAY);
    let body = match caller_format {
        "anthropic" => json!({
            "type": "error",
            "error": {
                "type": map_anthropic_error_type(status, is_rate_limit),
                "message": clean_msg
            }
        }),
        "gemini" => json!({
            "error": {
                "code": status,
                "message": clean_msg,
                "status": if status == 401 { "UNAUTHENTICATED" } else if status == 429 { "RESOURCE_EXHAUSTED" } else { "INTERNAL" }
            }
        }),
        _ => json!({
            "error": {
                "message": clean_msg,
                "type": if status == 401 { "authentication_error" } else if status == 429 { "rate_limit_error" } else { "upstream_error" },
                "code": if status == 401 { "invalid_api_key" } else if status == 429 { "rate_limit_exceeded" } else { "upstream_error" }
            }
        }),
    };
    error_response_with_retry(sc, retry_after, body)
}

/// Candidate protocols to try on a single provider when `provider.protocol == Auto`:
/// if a New-API gateway returns 404/405/501 on `/v1beta/models/...` or `/v1/responses`,
/// automatically fall back to `/v1/chat/completions` on the SAME provider before failing over!
fn candidate_protocols_for_provider(
    provider: &ProviderEntry,
    upstream_model: &str,
) -> Vec<UpstreamProtocol> {
    let primary = resolve_effective_protocol(provider, upstream_model);
    if provider.protocol == UpstreamProtocol::Auto && primary != UpstreamProtocol::OpenAiChat {
        vec![primary, UpstreamProtocol::OpenAiChat]
    } else {
        vec![primary]
    }
}

struct CanonicalJsonResult {
    anth_json: Value,
    provider_name: String,
    upstream_model: String,
    protocol: UpstreamProtocol,
}

async fn execute_canonical_json(
    state: &Arc<BridgeState>,
    canonical_anth_req: &Value,
    session_id: Option<&str>,
    is_bg_title: bool,
) -> Result<CanonicalJsonResult, UpstreamBridgeError> {
    let cfg = state.config.read().unwrap().clone();
    let candidates = state.providers.read().unwrap().ordered_candidates();
    let primary_models = state
        .providers
        .read()
        .unwrap()
        .primary()
        .map(|p| p.models.clone())
        .unwrap_or_else(|| cfg.models.clone());

    if candidates.is_empty() {
        return Err(UpstreamBridgeError {
            message: "No enabled upstream provider configured in AuraBridge.".to_string(),
            status: 503,
            is_rate_limit: false,
            retry_after: None,
            upstream_status: None,
            code: None,
        });
    }

    let req_model_opt = canonical_anth_req.get("model").and_then(Value::as_str);
    let requested_model = req_model_opt.unwrap_or(&cfg.models.default).to_string();
    let has_backups = candidates.len() > 1;
    let mut last_err: Option<UpstreamBridgeError> = None;

    for (idx, provider) in candidates.iter().enumerate() {
        let upstream_model = resolve_model_for_provider(
            req_model_opt,
            provider,
            &primary_models,
            is_bg_title,
            idx > 0,
        );
        let protocols = candidate_protocols_for_provider(provider, &upstream_model);
        let has_next_provider = idx + 1 < candidates.len();
        let max_retries_override = if has_backups && has_next_provider {
            Some(cfg.max_upstream_retries.min(1))
        } else {
            None
        };

        let mut provider_err: Option<UpstreamBridgeError> = None;

        for (p_idx, proto) in protocols.iter().copied().enumerate() {
            let t0 = Instant::now();
            let (payload, is_heavy, tool_codec) = match proto {
                UpstreamProtocol::GeminiNative => {
                    let conv = convert_anthropic_to_gemini(
                        canonical_anth_req,
                        &upstream_model,
                        &cfg,
                        Some(&state.thought_sigs),
                    );
                    (conv.payload, conv.is_heavy_request, Some(conv.tool_codec))
                }
                UpstreamProtocol::OpenAiChat => {
                    let conv = convert_anthropic_to_chat(canonical_anth_req, &upstream_model, &cfg);
                    (conv.payload, conv.is_heavy_request, Some(conv.tool_codec))
                }
                UpstreamProtocol::AnthropicMessages => {
                    let mut body = canonical_anth_req.clone();
                    body["model"] = json!(upstream_model);
                    body["stream"] = json!(false);
                    let heavy = body
                        .get("tools")
                        .and_then(Value::as_array)
                        .is_some_and(|a| !a.is_empty());
                    (body, heavy, None)
                }
                UpstreamProtocol::OpenAiResponses | UpstreamProtocol::Auto => {
                    let mut p_cfg = cfg.clone();
                    p_cfg.models = provider.models.clone();
                    let mut body = canonical_anth_req.clone();
                    body["model"] = json!(upstream_model);
                    let conv = convert_anthropic_to_responses(&body, session_id, &p_cfg);
                    (conv.payload, conv.is_heavy_request, Some(conv.tool_codec))
                }
            };

            let st_retry = state.clone();
            match state
                .upstream
                .request_protocol_json(
                    &cfg,
                    provider,
                    proto,
                    &upstream_model,
                    &payload,
                    is_heavy,
                    max_retries_override,
                    move |is_rl| {
                        let mut t = st_retry.telemetry.lock().unwrap();
                        t.metrics.retries_total += 1;
                        if is_rl {
                            t.metrics.rate_limit_shield_hits += 1;
                        }
                    },
                )
                .await
            {
                Ok(resp_json) => {
                    let elapsed = t0.elapsed().as_millis() as u64;
                    state
                        .providers
                        .write()
                        .unwrap()
                        .record_success(&provider.id, elapsed);

                    let anth_json = match proto {
                        UpstreamProtocol::GeminiNative => convert_gemini_json_to_anthropic(
                            &resp_json,
                            &requested_model,
                            tool_codec.as_ref(),
                            Some(&state.thought_sigs),
                        ),
                        UpstreamProtocol::OpenAiChat => convert_chat_json_to_anthropic(
                            &resp_json,
                            &requested_model,
                            tool_codec.as_ref(),
                        ),
                        UpstreamProtocol::AnthropicMessages => resp_json,
                        UpstreamProtocol::OpenAiResponses | UpstreamProtocol::Auto => {
                            convert_responses_json_to_anthropic(
                                &resp_json,
                                &requested_model,
                                tool_codec.as_ref(),
                            )
                        }
                    };

                    return Ok(CanonicalJsonResult {
                        anth_json,
                        provider_name: provider.name.clone(),
                        upstream_model,
                        protocol: proto,
                    });
                }
                Err(err) => {
                    let up_st = err.upstream_status.unwrap_or(err.status);
                    let can_try_alt_proto =
                        p_idx + 1 < protocols.len() && matches!(up_st, 404 | 405 | 501);
                    if can_try_alt_proto {
                        continue;
                    }
                    provider_err = Some(err);
                    break;
                }
            }
        }

        if let Some(err) = provider_err {
            let can_failover = has_next_provider && should_failover_error(&err);
            state.providers.write().unwrap().record_failure(
                &provider.id,
                err.upstream_status.unwrap_or(err.status),
                &err.message,
                err.is_rate_limit,
                can_failover,
            );
            if can_failover {
                state.telemetry.lock().unwrap().metrics.failovers_total += 1;
                last_err = Some(err);
                continue;
            }
            return Err(err);
        }
    }

    Err(last_err.unwrap_or(UpstreamBridgeError {
        message: "All configured upstream providers failed.".to_string(),
        status: 502,
        is_rate_limit: false,
        retry_after: None,
        upstream_status: None,
        code: None,
    }))
}

struct CanonicalStreamHandle {
    rx: mpsc::Receiver<CanonicalStreamEvent>,
    provider_name: String,
    upstream_model: String,
    protocol: UpstreamProtocol,
}

enum CanonicalStreamEvent {
    Anthropic(String, Value),
    Error(UpstreamBridgeError),
}

async fn execute_canonical_stream(
    state: &Arc<BridgeState>,
    canonical_anth_req: &Value,
    session_id: Option<&str>,
    is_bg_title: bool,
) -> Result<CanonicalStreamHandle, UpstreamBridgeError> {
    let cfg = state.config.read().unwrap().clone();
    let candidates = state.providers.read().unwrap().ordered_candidates();
    let primary_models = state
        .providers
        .read()
        .unwrap()
        .primary()
        .map(|p| p.models.clone())
        .unwrap_or_else(|| cfg.models.clone());

    if candidates.is_empty() {
        return Err(UpstreamBridgeError {
            message: "No enabled upstream provider configured in AuraBridge.".to_string(),
            status: 503,
            is_rate_limit: false,
            retry_after: None,
            upstream_status: None,
            code: None,
        });
    }

    let req_model_opt = canonical_anth_req.get("model").and_then(Value::as_str);
    let requested_model = req_model_opt.unwrap_or(&cfg.models.default).to_string();
    let has_backups = candidates.len() > 1;
    let mut last_err: Option<UpstreamBridgeError> = None;

    for (idx, provider) in candidates.iter().enumerate() {
        let upstream_model = resolve_model_for_provider(
            req_model_opt,
            provider,
            &primary_models,
            is_bg_title,
            idx > 0,
        );
        let protocols = candidate_protocols_for_provider(provider, &upstream_model);
        let has_next_provider = idx + 1 < candidates.len();
        let max_retries_override = if has_backups && has_next_provider {
            Some(cfg.max_upstream_retries.min(1))
        } else {
            None
        };

        let mut provider_err: Option<UpstreamBridgeError> = None;

        for (p_idx, proto) in protocols.iter().copied().enumerate() {
            let t0 = Instant::now();
            let (payload, is_heavy, tool_codec) = match proto {
                UpstreamProtocol::GeminiNative => {
                    let conv = convert_anthropic_to_gemini(
                        canonical_anth_req,
                        &upstream_model,
                        &cfg,
                        Some(&state.thought_sigs),
                    );
                    (conv.payload, conv.is_heavy_request, Some(conv.tool_codec))
                }
                UpstreamProtocol::OpenAiChat => {
                    let conv = convert_anthropic_to_chat(canonical_anth_req, &upstream_model, &cfg);
                    (conv.payload, conv.is_heavy_request, Some(conv.tool_codec))
                }
                UpstreamProtocol::AnthropicMessages => {
                    let mut body = canonical_anth_req.clone();
                    body["model"] = json!(upstream_model);
                    body["stream"] = json!(true);
                    let heavy = body
                        .get("tools")
                        .and_then(Value::as_array)
                        .is_some_and(|a| !a.is_empty());
                    (body, heavy, None)
                }
                UpstreamProtocol::OpenAiResponses | UpstreamProtocol::Auto => {
                    let mut p_cfg = cfg.clone();
                    p_cfg.models = provider.models.clone();
                    let mut body = canonical_anth_req.clone();
                    body["model"] = json!(upstream_model);
                    let conv = convert_anthropic_to_responses(&body, session_id, &p_cfg);
                    (conv.payload, conv.is_heavy_request, Some(conv.tool_codec))
                }
            };

            let (up_tx, mut up_rx) = mpsc::channel::<StreamCallbackEvent>(64);
            let upstream = state.upstream.clone();
            let cfg_c = cfg.clone();
            let prov_c = provider.clone();
            let model_c = upstream_model.clone();
            let payload_c = payload.clone();
            let st_retry = state.clone();
            tokio::spawn(async move {
                upstream
                    .request_protocol_stream(
                        &cfg_c,
                        &prov_c,
                        proto,
                        &model_c,
                        &payload_c,
                        is_heavy,
                        max_retries_override,
                        up_tx,
                        move |is_rl| {
                            let mut t = st_retry.telemetry.lock().unwrap();
                            t.metrics.retries_total += 1;
                            if is_rl {
                                t.metrics.rate_limit_shield_hits += 1;
                            }
                        },
                    )
                    .await;
            });

            match up_rx.recv().await {
                Some(StreamCallbackEvent::Commit) => {
                    state
                        .providers
                        .write()
                        .unwrap()
                        .record_success(&provider.id, t0.elapsed().as_millis() as u64);

                    let (out_tx, out_rx) = mpsc::channel::<CanonicalStreamEvent>(128);
                    let req_m = requested_model.clone();
                    let sigs = state.thought_sigs.clone();
                    tokio::spawn(async move {
                        match proto {
                            UpstreamProtocol::GeminiNative => {
                                let mut proc = GeminiToAnthropicStreamProcessor::new(
                                    req_m,
                                    tool_codec.unwrap_or_default(),
                                    Some(sigs),
                                );
                                while let Some(ev) = up_rx.recv().await {
                                    match ev {
                                        StreamCallbackEvent::Frame(frame) => {
                                            if !frame.done {
                                                if let Some(ref dobj) = frame.data_obj {
                                                    for (en, d) in proc.handle_gemini_chunk(dobj) {
                                                        if out_tx
                                                            .send(CanonicalStreamEvent::Anthropic(
                                                                en, d,
                                                            ))
                                                            .await
                                                            .is_err()
                                                        {
                                                            return;
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        StreamCallbackEvent::Error(e) => {
                                            let _ =
                                                out_tx.send(CanonicalStreamEvent::Error(e)).await;
                                            return;
                                        }
                                        StreamCallbackEvent::Commit => {}
                                    }
                                }
                                for (en, d) in proc.finalize() {
                                    let _ =
                                        out_tx.send(CanonicalStreamEvent::Anthropic(en, d)).await;
                                }
                            }
                            UpstreamProtocol::OpenAiChat => {
                                let mut proc = ChatToAnthropicStreamProcessor::new(
                                    req_m,
                                    tool_codec.unwrap_or_default(),
                                );
                                while let Some(ev) = up_rx.recv().await {
                                    match ev {
                                        StreamCallbackEvent::Frame(frame) => {
                                            if !frame.done {
                                                if let Some(ref dobj) = frame.data_obj {
                                                    for (en, d) in proc.handle_chat_chunk(dobj) {
                                                        if out_tx
                                                            .send(CanonicalStreamEvent::Anthropic(
                                                                en, d,
                                                            ))
                                                            .await
                                                            .is_err()
                                                        {
                                                            return;
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        StreamCallbackEvent::Error(e) => {
                                            let _ =
                                                out_tx.send(CanonicalStreamEvent::Error(e)).await;
                                            return;
                                        }
                                        StreamCallbackEvent::Commit => {}
                                    }
                                }
                                for (en, d) in proc.finalize() {
                                    let _ =
                                        out_tx.send(CanonicalStreamEvent::Anthropic(en, d)).await;
                                }
                            }
                            UpstreamProtocol::AnthropicMessages => {
                                while let Some(ev) = up_rx.recv().await {
                                    match ev {
                                        StreamCallbackEvent::Frame(frame) => {
                                            if !frame.done {
                                                if let Some(dobj) = frame.data_obj {
                                                    let en = frame
                                                        .event_name
                                                        .or_else(|| {
                                                            dobj.get("type")
                                                                .and_then(Value::as_str)
                                                                .map(str::to_string)
                                                        })
                                                        .unwrap_or_else(|| "message".to_string());
                                                    if out_tx
                                                        .send(CanonicalStreamEvent::Anthropic(
                                                            en, dobj,
                                                        ))
                                                        .await
                                                        .is_err()
                                                    {
                                                        return;
                                                    }
                                                }
                                            }
                                        }
                                        StreamCallbackEvent::Error(e) => {
                                            let _ =
                                                out_tx.send(CanonicalStreamEvent::Error(e)).await;
                                            return;
                                        }
                                        StreamCallbackEvent::Commit => {}
                                    }
                                }
                            }
                            UpstreamProtocol::OpenAiResponses | UpstreamProtocol::Auto => {
                                let mut proc = ResponsesToAnthropicStreamProcessor::new(
                                    req_m,
                                    tool_codec.unwrap_or_default(),
                                );
                                while let Some(ev) = up_rx.recv().await {
                                    match ev {
                                        StreamCallbackEvent::Frame(frame) => {
                                            if !frame.done {
                                                if let Some(ref dobj) = frame.data_obj {
                                                    for (en, d) in proc.handle_responses_event(dobj)
                                                    {
                                                        if out_tx
                                                            .send(CanonicalStreamEvent::Anthropic(
                                                                en, d,
                                                            ))
                                                            .await
                                                            .is_err()
                                                        {
                                                            return;
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        StreamCallbackEvent::Error(e) => {
                                            let _ =
                                                out_tx.send(CanonicalStreamEvent::Error(e)).await;
                                            return;
                                        }
                                        StreamCallbackEvent::Commit => {}
                                    }
                                }
                                for (en, d) in proc.finalize() {
                                    let _ =
                                        out_tx.send(CanonicalStreamEvent::Anthropic(en, d)).await;
                                }
                            }
                        }
                    });

                    return Ok(CanonicalStreamHandle {
                        rx: out_rx,
                        provider_name: provider.name.clone(),
                        upstream_model,
                        protocol: proto,
                    });
                }
                Some(StreamCallbackEvent::Error(err)) => {
                    let up_st = err.upstream_status.unwrap_or(err.status);
                    let can_try_alt_proto =
                        p_idx + 1 < protocols.len() && matches!(up_st, 404 | 405 | 501);
                    if can_try_alt_proto {
                        continue;
                    }
                    provider_err = Some(err);
                    break;
                }
                _ => {
                    provider_err = Some(UpstreamBridgeError {
                        message: "Upstream stream closed unexpectedly before commit".to_string(),
                        status: 502,
                        is_rate_limit: false,
                        retry_after: None,
                        upstream_status: Some(502),
                        code: None,
                    });
                    break;
                }
            }
        }

        if let Some(err) = provider_err {
            let can_failover = has_next_provider && should_failover_error(&err);
            state.providers.write().unwrap().record_failure(
                &provider.id,
                err.upstream_status.unwrap_or(err.status),
                &err.message,
                err.is_rate_limit,
                can_failover,
            );
            if can_failover {
                state.telemetry.lock().unwrap().metrics.failovers_total += 1;
                last_err = Some(err);
                continue;
            }
            return Err(err);
        }
    }

    Err(last_err.unwrap_or(UpstreamBridgeError {
        message: "All configured upstream providers failed during stream setup.".to_string(),
        status: 502,
        is_rate_limit: false,
        retry_after: None,
        upstream_status: None,
        code: None,
    }))
}

async fn cors_middleware(req: Request<Body>, next: Next) -> Response {
    if req.method() == Method::OPTIONS {
        return (
            StatusCode::NO_CONTENT,
            [
                (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
                (
                    header::ACCESS_CONTROL_ALLOW_METHODS,
                    "GET, POST, PUT, DELETE, OPTIONS",
                ),
                (
                    header::ACCESS_CONTROL_ALLOW_HEADERS,
                    "Content-Type, Authorization, x-api-key, x-goog-api-key, anthropic-version, anthropic-beta, x-claude-code-session-id",
                ),
            ],
            "",
        )
            .into_response();
    }
    let mut resp = next.run(req).await;
    let h = resp.headers_mut();
    h.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static("GET, POST, PUT, DELETE, OPTIONS"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static(
            "Content-Type, Authorization, x-api-key, x-goog-api-key, anthropic-version, anthropic-beta, x-claude-code-session-id",
        ),
    );
    resp
}

async fn serve_index() -> Html<&'static str> {
    Html(UI_INDEX_HTML)
}

async fn serve_css() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        UI_STYLES_CSS,
    )
        .into_response()
}

async fn serve_app_js() -> Response {
    (
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        UI_APP_JS,
    )
        .into_response()
}

async fn serve_icons_js() -> Response {
    (
        StatusCode::OK,
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        UI_ICONS_JS,
    )
        .into_response()
}

async fn handle_health(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let cfg = state.config.read().unwrap().clone();
    let telem = state.telemetry.lock().unwrap().clone();
    let providers_pub = state.providers.read().unwrap().to_public_list();
    let active_provider = state
        .providers
        .read()
        .unwrap()
        .ordered_candidates()
        .first()
        .map(|p| p.name.clone())
        .unwrap_or_else(|| "None".to_string());
    let local_auth = state.local_auth.read().unwrap().clone();
    let ctx_opt = state.context_opt.read().unwrap().clone();
    let plat = state.platform_account.read().unwrap().to_public_json();

    Json(json!({
        "status": "ok",
        "service": "claude-switch-pro-bridge",
        "version": state.version,
        "pid": std::process::id(),
        "uptimeSeconds": state.started_at.elapsed().as_secs(),
        "listen": format!("http://{}:{}", cfg.host, cfg.port),
        "upstreamBaseUrl": cfg.upstream_base_url,
        "apiKeyMasked": mask_api_key(&cfg.upstream_api_key),
        "localBridgeKeyMasked": mask_api_key(&local_auth.primary_key),
        "requireLocalAuth": local_auth.require_local_auth,
        "activeProvider": active_provider,
        "providersCount": providers_pub.len(),
        "providers": providers_pub,
        "contextOptimizer": ctx_opt,
        "platformAccount": plat,
        "defaultReasoningEffort": cfg.default_reasoning_effort,
        "reasoningSummary": cfg.reasoning_summary,
        "maxUpstreamRetries": cfg.max_upstream_retries,
        "minReasoningTokenHeadroom": cfg.min_reasoning_token_headroom,
        "retryBaseDelayMs": cfg.retry_base_delay_ms,
        "maxConcurrentHeavyRequests": cfg.max_concurrent_heavy_requests,
        "models": cfg.models,
        "metrics": telem.metrics,
        "logs": telem.recent_logs,
    }))
}

async fn handle_app_status(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let cfg = state.config.read().unwrap().clone();
    Json(get_app_status(&cfg))
}

async fn handle_apply_desktop(State(state): State<Arc<BridgeState>>) -> Response {
    let cfg = state.config.read().unwrap().clone();
    match apply_claude_desktop(&cfg) {
        Ok(msg) => (StatusCode::OK, Json(json!({ "success": true, "message": msg }))).into_response(),
        Err((code, err)) => (
            StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({ "success": false, "error": err })),
        )
            .into_response(),
    }
}

async fn handle_apply_code(State(state): State<Arc<BridgeState>>) -> Response {
    let cfg = state.config.read().unwrap().clone();
    match apply_claude_code(&cfg) {
        Ok(msg) => (StatusCode::OK, Json(json!({ "success": true, "message": msg }))).into_response(),
        Err((code, err)) => (
            StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({ "success": false, "error": err })),
        )
            .into_response(),
    }
}

async fn handle_apply_dsh(State(state): State<Arc<BridgeState>>) -> Response {
    let cfg = state.config.read().unwrap().clone();
    match apply_deepseek_harness(&cfg) {
        Ok(msg) => (StatusCode::OK, Json(json!({ "success": true, "message": msg }))).into_response(),
        Err((code, err)) => (
            StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({ "success": false, "error": err })),
        )
            .into_response(),
    }
}

async fn handle_apply_gemini_cli(State(state): State<Arc<BridgeState>>) -> Response {
    let cfg = state.config.read().unwrap().clone();
    match apply_gemini_cli(&cfg) {
        Ok(msg) => (StatusCode::OK, Json(json!({ "success": true, "message": msg }))).into_response(),
        Err((code, err)) => (
            StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(json!({ "success": false, "error": err })),
        )
            .into_response(),
    }
}

async fn handle_apply_all(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let cfg = state.config.read().unwrap().clone();
    Json(json!({ "success": true, "results": apply_all_detected(&cfg) }))
}

async fn handle_save_provider(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let mut env_updates = BTreeMap::new();
    let cfg_snapshot = {
        let mut cfg = state.config.write().unwrap();
        if let Some(models) = body.get("models").and_then(Value::as_object) {
            if let Some(m) = models
                .get("opus")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                cfg.models.opus = m.to_string();
                env_updates.insert("MODEL_OPUS".to_string(), m.to_string());
            }
            if let Some(m) = models
                .get("sonnet")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                cfg.models.sonnet = m.to_string();
                env_updates.insert("MODEL_SONNET".to_string(), m.to_string());
            }
            if let Some(m) = models
                .get("haiku")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                cfg.models.haiku = m.to_string();
                env_updates.insert("MODEL_HAIKU".to_string(), m.to_string());
            }
            cfg.models.default = cfg.models.opus.clone();
            env_updates.insert("MODEL_DEFAULT".to_string(), cfg.models.default.clone());
        }
        if let Some(u) = body
            .get("upstreamBaseUrl")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let clean = u.trim_end_matches('/').to_string();
            cfg.upstream_base_url = clean.clone();
            env_updates.insert("UPSTREAM_BASE_URL".to_string(), clean);
        }
        if let Some(k) = body
            .get("upstreamApiKey")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            cfg.upstream_api_key = k.to_string();
            env_updates.insert("UPSTREAM_API_KEY".to_string(), k.to_string());
        }
        if let Some(eff) = body.get("defaultReasoningEffort").and_then(Value::as_str) {
            let e = eff.trim().to_ascii_lowercase();
            if matches!(
                e.as_str(),
                "none" | "minimal" | "low" | "medium" | "high" | "xhigh"
            ) {
                cfg.default_reasoning_effort = e.clone();
                env_updates.insert("DEFAULT_REASONING_EFFORT".to_string(), e);
            }
        }
        if let Some(sum) = body.get("reasoningSummary").and_then(Value::as_str) {
            let s = sum.trim().to_ascii_lowercase();
            if matches!(s.as_str(), "auto" | "concise" | "detailed" | "none") {
                cfg.reasoning_summary = s.clone();
                env_updates.insert("REASONING_SUMMARY".to_string(), s);
            }
        }
        cfg.clone()
    };
    state
        .providers
        .write()
        .unwrap()
        .sync_primary_from_config(&cfg_snapshot);
    let _ = persist_env_updates(&env_updates);
    Json(json!({
        "success": true,
        "models": cfg_snapshot.models,
        "upstreamBaseUrl": cfg_snapshot.upstream_base_url,
        "defaultReasoningEffort": cfg_snapshot.default_reasoning_effort,
        "reasoningSummary": cfg_snapshot.reasoning_summary,
        "apiKeyMasked": mask_api_key(&cfg_snapshot.upstream_api_key),
    }))
}

async fn handle_get_providers(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let pool = state.providers.read().unwrap();
    Json(json!({
        "success": true,
        "providers": pool.to_public_list(),
        "presets": builtin_provider_presets()
    }))
}

async fn handle_upsert_provider(
    State(state): State<Arc<BridgeState>>,
    Json(entry): Json<ProviderEntry>,
) -> Json<Value> {
    let saved = state.providers.write().unwrap().upsert_provider(entry);
    // Keep BridgeConfig primary fields synced with priority-1 provider
    let primary_opt = state.providers.read().unwrap().primary().cloned();
    if let Some(prim) = primary_opt {
        let mut cfg = state.config.write().unwrap();
        cfg.upstream_base_url = prim.base_url.clone();
        cfg.models = prim.models.clone();
        if !prim.api_key.is_empty() {
            cfg.upstream_api_key = prim.api_key.clone();
        }
        let mut updates = BTreeMap::new();
        updates.insert("UPSTREAM_BASE_URL".into(), cfg.upstream_base_url.clone());
        updates.insert("MODEL_OPUS".into(), cfg.models.opus.clone());
        updates.insert("MODEL_SONNET".into(), cfg.models.sonnet.clone());
        updates.insert("MODEL_HAIKU".into(), cfg.models.haiku.clone());
        updates.insert("MODEL_DEFAULT".into(), cfg.models.default.clone());
        let _ = persist_env_updates(&updates);
    }
    let list = state.providers.read().unwrap().to_public_list();
    Json(json!({
        "success": true,
        "providerId": saved.id,
        "providers": list
    }))
}

async fn handle_delete_provider(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Response {
    let id = body.get("id").and_then(Value::as_str).unwrap_or("");
    let removed = state.providers.write().unwrap().delete_provider(id);
    if !removed {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "success": false, "error": "Cannot delete the last remaining provider or provider ID not found." })),
        )
            .into_response();
    }
    let list = state.providers.read().unwrap().to_public_list();
    Json(json!({ "success": true, "providers": list })).into_response()
}

async fn handle_reset_provider_health(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = body.get("id").and_then(Value::as_str).filter(|s| !s.is_empty());
    state.providers.write().unwrap().reset_health(id);
    let list = state.providers.read().unwrap().to_public_list();
    Json(json!({ "success": true, "providers": list }))
}

async fn handle_probe_provider(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Response {
    let id = body.get("id").and_then(Value::as_str).unwrap_or("");
    let prov = state
        .providers
        .read()
        .unwrap()
        .providers
        .iter()
        .find(|p| p.id == id)
        .cloned();
    let Some(provider) = prov else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "success": false, "error": "Provider not found" })),
        )
            .into_response();
    };
    let cfg = state.config.read().unwrap().clone();
    let results = state.upstream.probe_provider_models(&provider, &cfg).await;
    Json(json!({ "success": true, "results": results })).into_response()
}

// Local Bridge Key Management endpoints
async fn handle_get_local_auth(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let auth = state.local_auth.read().unwrap().clone();
    let cfg = state.config.read().unwrap().clone();
    Json(json!({
        "success": true,
        "requireLocalAuth": auth.require_local_auth,
        "primaryKey": auth.primary_key,
        "primaryKeyMasked": mask_api_key(&auth.primary_key),
        "extraKeys": auth.extra_keys,
        "bridgeUrl": format!("http://{}:{}", cfg.host, cfg.port),
    }))
}

async fn handle_update_local_auth_settings(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    if let Some(req) = body.get("requireLocalAuth").and_then(Value::as_bool) {
        {
            let mut auth = state.local_auth.write().unwrap();
            auth.require_local_auth = req;
            let _ = auth.save();
        }
        {
            let mut cfg = state.config.write().unwrap();
            cfg.require_local_auth = req;
        }
        let mut updates = BTreeMap::new();
        updates.insert("REQUIRE_LOCAL_AUTH".into(), req.to_string());
        let _ = persist_env_updates(&updates);
    }
    handle_get_local_auth(State(state)).await
}

async fn handle_rotate_local_key(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let new_key = LocalAuthStore::generate_local_key();
    {
        let mut auth = state.local_auth.write().unwrap();
        auth.primary_key = new_key.clone();
        let _ = auth.save();
    }
    {
        let mut cfg = state.config.write().unwrap();
        cfg.local_bridge_key = new_key.clone();
    }
    let mut updates = BTreeMap::new();
    updates.insert("LOCAL_BRIDGE_KEY".into(), new_key.clone());
    let _ = persist_env_updates(&updates);
    Json(json!({
        "success": true,
        "primaryKey": new_key,
        "message": "Local bridge key rotated. Remember to re-sync your connected apps."
    }))
}

async fn handle_create_local_client_key(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let name = body
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Local Client")
        .to_string();
    let key = LocalClientKey {
        id: format!("lk-{}", &Uuid::new_v4().simple().to_string()[..10]),
        name,
        key: LocalAuthStore::generate_local_key(),
        enabled: true,
        created_at: Utc::now().to_rfc3339(),
        last_used_at: None,
        request_count: 0,
    };
    {
        let mut auth = state.local_auth.write().unwrap();
        auth.extra_keys.push(key.clone());
        let _ = auth.save();
    }
    Json(json!({ "success": true, "key": key }))
}

async fn handle_delete_local_client_key(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let id = body.get("id").and_then(Value::as_str).unwrap_or("");
    {
        let mut auth = state.local_auth.write().unwrap();
        auth.extra_keys.retain(|k| k.id != id);
        let _ = auth.save();
    }
    Json(json!({ "success": true }))
}

// Context Optimizer endpoints
async fn handle_get_context_opt(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let opt = state.context_opt.read().unwrap().clone();
    let saved_total = state.telemetry.lock().unwrap().metrics.tokens_saved_total;
    Json(json!({
        "success": true,
        "config": opt,
        "tokensSavedTotal": saved_total
    }))
}

async fn handle_save_context_opt(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let updated = {
        let mut opt = state.context_opt.write().unwrap();
        if let Some(preset_str) = body.get("applyPreset").and_then(Value::as_str) {
            let preset = match preset_str {
                "off" => ContextOptPreset::Off,
                "aggressive" => ContextOptPreset::Aggressive,
                "custom" => ContextOptPreset::Custom,
                _ => ContextOptPreset::Balanced,
            };
            *opt = ContextOptConfig::from_preset(preset);
        } else {
            if let Some(v) = body.get("enabled").and_then(Value::as_bool) {
                opt.enabled = v;
            }
            if let Some(v) = body.get("preset").and_then(Value::as_str) {
                opt.preset = match v {
                    "off" => ContextOptPreset::Off,
                    "aggressive" => ContextOptPreset::Aggressive,
                    "custom" => ContextOptPreset::Custom,
                    _ => ContextOptPreset::Balanced,
                };
            }
            if let Some(v) = body.get("deduplicateToolOutputs").and_then(Value::as_bool) {
                opt.deduplicate_tool_outputs = v;
            }
            if let Some(v) = body.get("pruneOldToolResults").and_then(Value::as_bool) {
                opt.prune_old_tool_results = v;
            }
            if let Some(v) = body.get("keepRecentTurns").and_then(Value::as_u64) {
                opt.keep_recent_turns = (v as usize).clamp(1, 30);
            }
            if let Some(v) = body.get("maxOldToolResultChars").and_then(Value::as_u64) {
                opt.max_old_tool_result_chars = (v as usize).clamp(200, 30_000);
            }
            if let Some(v) = body.get("maxSingleToolResultChars").and_then(Value::as_u64) {
                opt.max_single_tool_result_chars = (v as usize).clamp(2_000, 200_000);
            }
            if let Some(v) = body.get("trimWhitespace").and_then(Value::as_bool) {
                opt.trim_whitespace = v;
            }
            if let Some(v) = body.get("slimToolSchemas").and_then(Value::as_bool) {
                opt.slim_tool_schemas = v;
            }
            if let Some(v) = body.get("maxToolDescChars").and_then(Value::as_u64) {
                opt.max_tool_desc_chars = (v as usize).clamp(80, 4000);
            }
            if let Some(v) = body.get("maxContextTokens").and_then(Value::as_u64) {
                opt.max_context_tokens = v;
            }
            if let Some(v) = body.get("smartThinkingBudget").and_then(Value::as_bool) {
                opt.smart_thinking_budget = v;
            }
            if let Some(v) = body
                .get("enforcePromptCacheBreakpoints")
                .and_then(Value::as_bool)
            {
                opt.enforce_prompt_cache_breakpoints = v;
            }
        }
        let _ = opt.save();
        opt.clone()
    };
    Json(json!({ "success": true, "config": updated }))
}

// AgentRouter / New-API Platform Account Management endpoints
async fn handle_get_platform_config(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let plat = state.platform_account.read().unwrap().to_public_json();
    Json(json!({ "success": true, "account": plat }))
}

async fn handle_save_platform_config(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let pub_json = {
        let mut p = state.platform_account.write().unwrap();
        if let Some(u) = body
            .get("baseUrl")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            p.base_url = u.trim_end_matches('/').to_string();
        }
        if let Some(tok) = body
            .get("systemAccessToken")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            p.system_access_token = tok.to_string();
        }
        if let Some(uid) = body.get("userId").and_then(Value::as_str) {
            p.user_id = crate::platform_api::normalize_user_id(uid);
        }
        if let Some(v) = body.get("autoSyncModels").and_then(Value::as_bool) {
            p.auto_sync_models = v;
        }
        if let Some(v) = body.get("autoDailyCheckin").and_then(Value::as_bool) {
            p.auto_daily_checkin = v;
        }
        let _ = p.save();
        p.to_public_json()
    };
    Json(json!({ "success": true, "account": pub_json }))
}

async fn handle_platform_summary(State(state): State<Arc<BridgeState>>) -> Response {
    let cfg = state.platform_account.read().unwrap().clone();
    match state.platform_client.fetch_account_summary(&cfg).await {
        Ok(summary) => {
            {
                let mut w = state.platform_account.write().unwrap();
                w.quota_per_unit = summary.quota_per_unit;
                w.last_balance_usd = Some(summary.balance_usd);
                w.last_used_usd = Some(summary.used_usd);
                w.last_request_count = Some(summary.request_count);
                w.last_group = Some(summary.group.clone());
                w.last_username = Some(if summary.display_name.is_empty() {
                    summary.username.clone()
                } else {
                    summary.display_name.clone()
                });
                if w.user_id.trim().is_empty() && summary.user_id > 0 {
                    w.user_id = summary.user_id.to_string();
                }
                w.last_synced_at = Some(Utc::now().to_rfc3339());
                let _ = w.save();
            }
            Json(json!({ "success": true, "summary": summary })).into_response()
        }
        Err(err) => (
            StatusCode::from_u16(err.status).unwrap_or(StatusCode::BAD_GATEWAY),
            Json(json!({
                "success": false,
                "error": err.message,
                "wafOrBrowserRequired": err.waf_or_browser_required,
                "dashboardUrl": format!("{}/console/personal", cfg.base_url.trim_end_matches('/'))
            })),
        )
            .into_response(),
    }
}

async fn handle_platform_models(State(state): State<Arc<BridgeState>>) -> Response {
    let cfg = state.platform_account.read().unwrap().clone();
    match state.platform_client.fetch_available_models(&cfg).await {
        Ok(models) => {
            let suggested = suggest_tier_mapping(&models);
            {
                let mut w = state.platform_account.write().unwrap();
                w.last_models = models.clone();
                w.last_synced_at = Some(Utc::now().to_rfc3339());
                let _ = w.save();
            }
            {
                let mut pool = state.providers.write().unwrap();
                if let Some(p) = pool.providers.iter_mut().find(|p| {
                    p.base_url
                        .eq_ignore_ascii_case(cfg.base_url.trim_end_matches('/'))
                        || p.kind == ProviderKind::NewApi
                }) {
                    p.available_models = models.clone();
                    let _ = pool.save();
                }
            }
            Json(json!({
                "success": true,
                "models": models,
                "suggestedTiers": suggested
            }))
            .into_response()
        }
        Err(err) => (
            StatusCode::from_u16(err.status).unwrap_or(StatusCode::BAD_GATEWAY),
            Json(json!({
                "success": false,
                "error": err.message,
                "wafOrBrowserRequired": err.waf_or_browser_required
            })),
        )
            .into_response(),
    }
}

async fn handle_platform_models_auto_map(State(state): State<Arc<BridgeState>>) -> Response {
    let cfg = state.platform_account.read().unwrap().clone();
    let models = match state.platform_client.fetch_available_models(&cfg).await {
        Ok(m) if !m.is_empty() => m,
        _ => cfg.last_models.clone(),
    };
    if models.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "success": false, "error": "No models available yet. Refresh available models first." })),
        )
            .into_response();
    }
    let mapped = suggest_tier_mapping(&models);
    {
        let mut bc = state.config.write().unwrap();
        bc.models = mapped.clone();
    }
    {
        let mut pool = state.providers.write().unwrap();
        if let Some(p) = pool.providers.iter_mut().find(|p| {
            p.base_url
                .eq_ignore_ascii_case(cfg.base_url.trim_end_matches('/'))
                || p.kind == ProviderKind::NewApi
        }) {
            p.models = mapped.clone();
            p.available_models = models.clone();
            let _ = pool.save();
        }
    }
    let mut env_updates = BTreeMap::new();
    env_updates.insert("MODEL_OPUS".into(), mapped.opus.clone());
    env_updates.insert("MODEL_SONNET".into(), mapped.sonnet.clone());
    env_updates.insert("MODEL_HAIKU".into(), mapped.haiku.clone());
    env_updates.insert("MODEL_DEFAULT".into(), mapped.default.clone());
    let _ = persist_env_updates(&env_updates);

    Json(json!({
        "success": true,
        "models": mapped,
        "availableModels": models
    }))
    .into_response()
}

async fn handle_platform_tokens(State(state): State<Arc<BridgeState>>) -> Response {
    let cfg = state.platform_account.read().unwrap().clone();
    match state.platform_client.list_tokens(&cfg).await {
        Ok(tokens) => Json(json!({ "success": true, "tokens": tokens })).into_response(),
        Err(err) => (
            StatusCode::from_u16(err.status).unwrap_or(StatusCode::BAD_GATEWAY),
            Json(json!({
                "success": false,
                "error": err.message,
                "wafOrBrowserRequired": err.waf_or_browser_required
            })),
        )
            .into_response(),
    }
}

async fn handle_platform_token_create(
    State(state): State<Arc<BridgeState>>,
    Json(req): Json<TokenMutationRequest>,
) -> Response {
    let cfg = state.platform_account.read().unwrap().clone();
    match state.platform_client.create_token(&cfg, &req).await {
        Ok(data) => Json(json!({ "success": true, "result": data })).into_response(),
        Err(err) => (
            StatusCode::from_u16(err.status).unwrap_or(StatusCode::BAD_GATEWAY),
            Json(json!({ "success": false, "error": err.message })),
        )
            .into_response(),
    }
}

async fn handle_platform_token_update(
    State(state): State<Arc<BridgeState>>,
    Json(req): Json<TokenMutationRequest>,
) -> Response {
    let cfg = state.platform_account.read().unwrap().clone();
    match state.platform_client.update_token(&cfg, &req).await {
        Ok(data) => Json(json!({ "success": true, "result": data })).into_response(),
        Err(err) => (
            StatusCode::from_u16(err.status).unwrap_or(StatusCode::BAD_GATEWAY),
            Json(json!({ "success": false, "error": err.message })),
        )
            .into_response(),
    }
}

async fn handle_platform_token_delete(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Response {
    let Some(id) = body.get("id").and_then(Value::as_i64) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "success": false, "error": "Missing token id" })),
        )
            .into_response();
    };
    let cfg = state.platform_account.read().unwrap().clone();
    match state.platform_client.delete_token(&cfg, id).await {
        Ok(data) => Json(json!({ "success": true, "result": data })).into_response(),
        Err(err) => (
            StatusCode::from_u16(err.status).unwrap_or(StatusCode::BAD_GATEWAY),
            Json(json!({ "success": false, "error": err.message })),
        )
            .into_response(),
    }
}

/// Binds a chosen platform API key directly to the matching AgentRouter/New-API provider in ProviderPool.
async fn handle_platform_token_bind(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Response {
    let Some(key) = body
        .get("key")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "success": false, "error": "Missing key" })),
        )
            .into_response();
    };
    let plat_base = state.platform_account.read().unwrap().base_url.clone();
    {
        let mut pool = state.providers.write().unwrap();
        if let Some(p) = pool.providers.iter_mut().find(|p| {
            p.base_url
                .eq_ignore_ascii_case(plat_base.trim_end_matches('/'))
                || p.kind == ProviderKind::NewApi
        }) {
            p.api_key = key.to_string();
            let _ = pool.save();
        }
    }
    {
        let mut cfg = state.config.write().unwrap();
        cfg.upstream_api_key = key.to_string();
    }
    let mut updates = BTreeMap::new();
    updates.insert("UPSTREAM_API_KEY".into(), key.to_string());
    let _ = persist_env_updates(&updates);
    Json(json!({
        "success": true,
        "apiKeyMasked": mask_api_key(key),
        "message": "Platform API key bound to upstream provider internally (isolated from connected apps)."
    }))
    .into_response()
}

async fn handle_platform_logs(State(state): State<Arc<BridgeState>>) -> Response {
    let cfg = state.platform_account.read().unwrap().clone();
    match state.platform_client.fetch_usage_logs(&cfg, 25).await {
        Ok(logs) => Json(json!({ "success": true, "logs": logs })).into_response(),
        Err(err) => (
            StatusCode::from_u16(err.status).unwrap_or(StatusCode::BAD_GATEWAY),
            Json(json!({ "success": false, "error": err.message })),
        )
            .into_response(),
    }
}

async fn handle_platform_checkin(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let cfg = state.platform_account.read().unwrap().clone();
    let res = state.platform_client.trigger_daily_checkin(&cfg).await;
    {
        let mut w = state.platform_account.write().unwrap();
        if res.ok {
            w.last_checkin_date = Some(res.date.clone());
        }
        w.last_checkin_status = Some(res.status.clone());
        w.last_checkin_message = Some(res.message.clone());
        if let Some(bal) = res.balance_after_usd {
            w.last_balance_usd = Some(bal);
        }
        w.last_synced_at = Some(Utc::now().to_rfc3339());
        let _ = w.save();
    }
    Json(json!({ "success": res.ok, "checkin": res }))
}

async fn handle_save_shield(
    State(state): State<Arc<BridgeState>>,
    Json(body): Json<Value>,
) -> Json<Value> {
    let mut env_updates = BTreeMap::new();
    let parse_num = |v: &Value| -> Option<u64> {
        v.as_u64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u64>().ok()))
    };
    let resp_json = {
        let mut cfg = state.config.write().unwrap();
        if let Some(n) = body
            .get("maxUpstreamRetries")
            .and_then(parse_num)
            .filter(|&n| n <= 15)
        {
            cfg.max_upstream_retries = n as u32;
            env_updates.insert("MAX_UPSTREAM_RETRIES".to_string(), n.to_string());
        }
        if let Some(n) = body
            .get("minReasoningTokenHeadroom")
            .and_then(parse_num)
            .filter(|&n| (512..=32768).contains(&n))
        {
            cfg.min_reasoning_token_headroom = n;
            env_updates.insert("MIN_REASONING_TOKEN_HEADROOM".to_string(), n.to_string());
        }
        if let Some(n) = body
            .get("retryBaseDelayMs")
            .and_then(parse_num)
            .filter(|&n| (500..=30000).contains(&n))
        {
            cfg.retry_base_delay_ms = n;
            env_updates.insert("RETRY_BASE_DELAY_MS".to_string(), n.to_string());
        }
        if let Some(n) = body
            .get("maxConcurrentHeavyRequests")
            .and_then(parse_num)
            .filter(|&n| (1..=10).contains(&n))
        {
            cfg.max_concurrent_heavy_requests = n as usize;
            env_updates.insert("MAX_CONCURRENT_HEAVY_REQUESTS".to_string(), n.to_string());
        }
        json!({
            "success": true,
            "maxUpstreamRetries": cfg.max_upstream_retries,
            "minReasoningTokenHeadroom": cfg.min_reasoning_token_headroom,
            "retryBaseDelayMs": cfg.retry_base_delay_ms,
            "maxConcurrentHeavyRequests": cfg.max_concurrent_heavy_requests,
        })
    };
    let _ = persist_env_updates(&env_updates);
    Json(resp_json)
}

async fn handle_probe_models(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let cfg = state.config.read().unwrap().clone();
    let provider = state
        .providers
        .read()
        .unwrap()
        .ordered_candidates()
        .into_iter()
        .next();
    let results = match provider {
        Some(p) => state.upstream.probe_provider_models(&p, &cfg).await,
        None => Vec::new(),
    };
    Json(json!({ "success": true, "results": results }))
}

async fn handle_clear_logs(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    state.telemetry.lock().unwrap().clear();
    Json(json!({ "success": true }))
}

async fn handle_restart(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    state.reload_config();
    Json(json!({ "success": true, "message": "Bridge configuration reloaded in-process" }))
}

async fn handle_update_check(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let res = check_github_updates(&state.version, None).await;
    Json(serde_json::to_value(res).unwrap_or_else(|_| json!({ "updateAvailable": false })))
}

fn collect_advertised_models(state: &BridgeState) -> Vec<String> {
    let cfg = state.config.read().unwrap().clone();
    let mut unique = Vec::new();
    let mut push = |id: &str| {
        let s = id.trim();
        if !s.is_empty() && !unique.iter().any(|u| u == s) {
            unique.push(s.to_string());
        }
    };
    push(&cfg.models.opus);
    push(&cfg.models.sonnet);
    push(&cfg.models.haiku);
    {
        let pool = state.providers.read().unwrap();
        for p in &pool.providers {
            if p.enabled {
                push(&p.models.opus);
                push(&p.models.sonnet);
                push(&p.models.haiku);
                for m in &p.available_models {
                    push(m);
                }
            }
        }
    }
    for alias in [
        "claude-opus-4-6",
        "claude-sonnet-4-6",
        "claude-haiku-4-5-20251001",
        "gemini-4-neon",
        "gemini-4-carbon",
        "deepseek-v4.1-flash",
    ] {
        push(alias);
    }
    unique
}

async fn handle_list_models(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let data: Vec<Value> = collect_advertised_models(&state)
        .into_iter()
        .map(|id| {
            json!({
                "id": id,
                "object": "model",
                "created": 1767225600,
                "owned_by": "aurabridge"
            })
        })
        .collect();
    Json(json!({ "object": "list", "data": data }))
}

async fn handle_list_gemini_models(State(state): State<Arc<BridgeState>>) -> Json<Value> {
    let models: Vec<Value> = collect_advertised_models(&state)
        .into_iter()
        .map(|id| {
            json!({
                "name": format!("models/{id}"),
                "displayName": id,
                "inputTokenLimit": 1048576,
                "outputTokenLimit": 65536,
                "supportedGenerationMethods": ["generateContent", "streamGenerateContent", "countTokens"]
            })
        })
        .collect();
    Json(json!({ "models": models }))
}

async fn handle_count_tokens(
    State(state): State<Arc<BridgeState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(msg) = verify_local_client_auth(&state, &headers, None) {
        return build_protocol_error("anthropic", 401, false, None, &msg);
    }
    {
        let mut t = state.telemetry.lock().unwrap();
        t.metrics.requests_total += 1;
        t.metrics.count_tokens_requests += 1;
    }
    Json(json!({ "input_tokens": estimate_anthropic_input_tokens(&body) })).into_response()
}

// ============================================================================
// INBOUND 1: Anthropic Messages API (/v1/messages, /messages)
// ============================================================================
async fn handle_messages(
    State(state): State<Arc<BridgeState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(msg) = verify_local_client_auth(&state, &headers, None) {
        return build_protocol_error("anthropic", 401, false, None, &msg);
    }
    {
        let mut t = state.telemetry.lock().unwrap();
        t.metrics.requests_total += 1;
        t.metrics.messages_requests += 1;
    }

    let cfg = state.config.read().unwrap().clone();
    let ctx_cfg = state.context_opt.read().unwrap().clone();
    let (opt_body, opt_report) = optimize_anthropic_request(&body, &ctx_cfg);

    let session_id = headers
        .get("x-claude-code-session-id")
        .or_else(|| headers.get("x-session-id"))
        .and_then(|v| v.to_str().ok());
    let has_tools = opt_body
        .get("tools")
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty());
    let max_tok = opt_body
        .get("max_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(16384);
    let is_bg_title = !has_tools && max_tok > 0 && max_tok <= 256;
    let req_model = opt_body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or(&cfg.models.default)
        .to_string();
    let is_stream = opt_body
        .get("stream")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    if !is_stream {
        let t0 = Instant::now();
        match execute_canonical_json(&state, &opt_body, session_id, is_bg_title).await {
            Ok(res) => {
                let client_agent = detect_client_agent_with_config(
                    &headers,
                    &req_model,
                    &res.upstream_model,
                    "anthropic",
                    &cfg,
                );
                let in_tok = res.anth_json["usage"]["input_tokens"].as_u64().unwrap_or(0);
                let out_tok = res.anth_json["usage"]["output_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                let cached = res.anth_json["usage"]["cache_read_input_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                state.telemetry.lock().unwrap().add_log_full(
                    Uuid::new_v4().to_string(),
                    client_agent,
                    &res.upstream_model,
                    &res.provider_name,
                    res.protocol.as_str(),
                    200,
                    in_tok,
                    out_tok,
                    cached,
                    opt_report.tokens_saved,
                    t0.elapsed().as_millis() as u64,
                    false,
                );
                (StatusCode::OK, Json(res.anth_json)).into_response()
            }
            Err(err) => {
                let status = if err.is_rate_limit { 429 } else { err.status };
                state.telemetry.lock().unwrap().metrics.errors_total += 1;
                build_protocol_error("anthropic", status, err.is_rate_limit, err.retry_after, &err.message)
            }
        }
    } else {
        let t0 = Instant::now();
        match execute_canonical_stream(&state, &opt_body, session_id, is_bg_title).await {
            Ok(mut handle) => {
                let log_id = Uuid::new_v4().to_string();
                let client_agent = detect_client_agent_with_config(
                    &headers,
                    &req_model,
                    &handle.upstream_model,
                    "anthropic",
                    &cfg,
                );
                state.telemetry.lock().unwrap().add_log_full(
                    log_id.clone(),
                    client_agent,
                    &handle.upstream_model,
                    &handle.provider_name,
                    handle.protocol.as_str(),
                    200,
                    opt_report.tokens_after,
                    0,
                    0,
                    opt_report.tokens_saved,
                    t0.elapsed().as_millis() as u64,
                    true,
                );

                let (sse_tx, sse_rx) = mpsc::channel::<Result<Event, Infallible>>(128);
                let st_stream = state.clone();
                tokio::spawn(async move {
                    while let Some(ev) = handle.rx.recv().await {
                        match ev {
                            CanonicalStreamEvent::Anthropic(ename, data) => {
                                if ename == "message_delta" {
                                    if let Some(usage) = data.get("usage") {
                                        st_stream
                                            .telemetry
                                            .lock()
                                            .unwrap()
                                            .settle_stream_usage(&log_id, usage);
                                    }
                                }
                                let event = Event::default().event(ename).data(data.to_string());
                                if sse_tx.send(Ok(event)).await.is_err() {
                                    return;
                                }
                            }
                            CanonicalStreamEvent::Error(err) => {
                                let status = if err.is_rate_limit { 429 } else { err.status };
                                let data = json!({
                                    "type": "error",
                                    "error": {
                                        "type": map_anthropic_error_type(status, err.is_rate_limit),
                                        "message": redact_secrets(&err.message)
                                    }
                                });
                                let _ = sse_tx
                                    .send(Ok(Event::default().event("error").data(data.to_string())))
                                    .await;
                                return;
                            }
                        }
                    }
                });

                Sse::new(ReceiverStream::new(sse_rx))
                    .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)).text("ping"))
                    .into_response()
            }
            Err(err) => {
                let status = if err.is_rate_limit { 429 } else { err.status };
                state.telemetry.lock().unwrap().metrics.errors_total += 1;
                build_protocol_error("anthropic", status, err.is_rate_limit, err.retry_after, &err.message)
            }
        }
    }
}

// ============================================================================
// INBOUND 2: Native Google Gemini API (/v1beta/models/{*model_action})
// ============================================================================
async fn handle_gemini_action(
    State(state): State<Arc<BridgeState>>,
    AxumPath(model_action): AxumPath<String>,
    Query(query): Query<AuthQuery>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(msg) = verify_local_client_auth(&state, &headers, query.key.as_deref()) {
        return build_protocol_error("gemini", 401, false, None, &msg);
    }

    let (raw_model, action) = match model_action.rsplit_once(':') {
        Some((m, a)) => (m.trim_start_matches("models/"), a),
        None => (model_action.trim_start_matches("models/"), "generateContent"),
    };

    if action == "countTokens" {
        {
            let mut t = state.telemetry.lock().unwrap();
            t.metrics.requests_total += 1;
            t.metrics.count_tokens_requests += 1;
        }
        return Json(json!({ "totalTokens": estimate_generic_json_tokens(&body) })).into_response();
    }

    {
        let mut t = state.telemetry.lock().unwrap();
        t.metrics.requests_total += 1;
        t.metrics.gemini_requests += 1;
    }

    let is_stream = action == "streamGenerateContent"
        || query.alt.as_deref() == Some("sse");
    let cfg = state.config.read().unwrap().clone();
    let ctx_cfg = state.context_opt.read().unwrap().clone();
    let anth_req = convert_gemini_to_anthropic_request(&body, raw_model, is_stream);
    let (opt_body, opt_report) = optimize_anthropic_request(&anth_req, &ctx_cfg);

    if !is_stream {
        let t0 = Instant::now();
        match execute_canonical_json(&state, &opt_body, None, false).await {
            Ok(res) => {
                let client_agent = detect_client_agent_with_config(
                    &headers,
                    raw_model,
                    &res.upstream_model,
                    "gemini",
                    &cfg,
                );
                let in_tok = res.anth_json["usage"]["input_tokens"].as_u64().unwrap_or(0);
                let out_tok = res.anth_json["usage"]["output_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                let cached = res.anth_json["usage"]["cache_read_input_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                state.telemetry.lock().unwrap().add_log_full(
                    Uuid::new_v4().to_string(),
                    client_agent,
                    &res.upstream_model,
                    &res.provider_name,
                    res.protocol.as_str(),
                    200,
                    in_tok,
                    out_tok,
                    cached,
                    opt_report.tokens_saved,
                    t0.elapsed().as_millis() as u64,
                    false,
                );
                let gem_resp = convert_anthropic_json_to_gemini_response(&res.anth_json);
                (StatusCode::OK, Json(gem_resp)).into_response()
            }
            Err(err) => {
                let status = if err.is_rate_limit { 429 } else { err.status };
                state.telemetry.lock().unwrap().metrics.errors_total += 1;
                build_protocol_error("gemini", status, err.is_rate_limit, err.retry_after, &err.message)
            }
        }
    } else {
        let t0 = Instant::now();
        match execute_canonical_stream(&state, &opt_body, None, false).await {
            Ok(mut handle) => {
                let log_id = Uuid::new_v4().to_string();
                let client_agent = detect_client_agent_with_config(
                    &headers,
                    raw_model,
                    &handle.upstream_model,
                    "gemini",
                    &cfg,
                );
                state.telemetry.lock().unwrap().add_log_full(
                    log_id.clone(),
                    client_agent,
                    &handle.upstream_model,
                    &handle.provider_name,
                    handle.protocol.as_str(),
                    200,
                    opt_report.tokens_after,
                    0,
                    0,
                    opt_report.tokens_saved,
                    t0.elapsed().as_millis() as u64,
                    true,
                );

                let (sse_tx, sse_rx) = mpsc::channel::<Result<Event, Infallible>>(128);
                let st_stream = state.clone();
                tokio::spawn(async move {
                    let mut adapter = AnthropicToGeminiStreamAdapter::default();
                    while let Some(ev) = handle.rx.recv().await {
                        match ev {
                            CanonicalStreamEvent::Anthropic(ename, data) => {
                                if ename == "message_delta" {
                                    if let Some(usage) = data.get("usage") {
                                        st_stream
                                            .telemetry
                                            .lock()
                                            .unwrap()
                                            .settle_stream_usage(&log_id, usage);
                                    }
                                }
                                for chunk in adapter.handle_anthropic_event(&ename, &data) {
                                    if sse_tx
                                        .send(Ok(Event::default().data(chunk.to_string())))
                                        .await
                                        .is_err()
                                    {
                                        return;
                                    }
                                }
                            }
                            CanonicalStreamEvent::Error(err) => {
                                let err_chunk = json!({
                                    "error": {
                                        "code": err.status,
                                        "message": redact_secrets(&err.message)
                                    }
                                });
                                let _ = sse_tx
                                    .send(Ok(Event::default().data(err_chunk.to_string())))
                                    .await;
                                return;
                            }
                        }
                    }
                });

                Sse::new(ReceiverStream::new(sse_rx))
                    .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)).text("ping"))
                    .into_response()
            }
            Err(err) => {
                let status = if err.is_rate_limit { 429 } else { err.status };
                state.telemetry.lock().unwrap().metrics.errors_total += 1;
                build_protocol_error("gemini", status, err.is_rate_limit, err.retry_after, &err.message)
            }
        }
    }
}

// ============================================================================
// INBOUND 3: OpenAI Chat Completions API (/v1/chat/completions)
// ============================================================================
async fn handle_chat_completions(
    State(state): State<Arc<BridgeState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(msg) = verify_local_client_auth(&state, &headers, None) {
        return build_protocol_error("openai", 401, false, None, &msg);
    }
    {
        let mut t = state.telemetry.lock().unwrap();
        t.metrics.requests_total += 1;
        t.metrics.chat_completions_requests += 1;
    }

    let cfg = state.config.read().unwrap().clone();
    let ctx_cfg = state.context_opt.read().unwrap().clone();
    let anth_req = convert_chat_to_anthropic_request(&body);
    let (opt_body, opt_report) = optimize_anthropic_request(&anth_req, &ctx_cfg);
    let req_model = body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or(&cfg.models.default)
        .to_string();
    let is_stream = body.get("stream").and_then(Value::as_bool).unwrap_or(false);

    if !is_stream {
        let t0 = Instant::now();
        match execute_canonical_json(&state, &opt_body, None, false).await {
            Ok(res) => {
                let client_agent = detect_client_agent_with_config(
                    &headers,
                    &req_model,
                    &res.upstream_model,
                    "chat",
                    &cfg,
                );
                let in_tok = res.anth_json["usage"]["input_tokens"].as_u64().unwrap_or(0);
                let out_tok = res.anth_json["usage"]["output_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                let cached = res.anth_json["usage"]["cache_read_input_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                state.telemetry.lock().unwrap().add_log_full(
                    Uuid::new_v4().to_string(),
                    client_agent,
                    &res.upstream_model,
                    &res.provider_name,
                    res.protocol.as_str(),
                    200,
                    in_tok,
                    out_tok,
                    cached,
                    opt_report.tokens_saved,
                    t0.elapsed().as_millis() as u64,
                    false,
                );
                let chat_resp =
                    convert_anthropic_json_to_chat_response(&res.anth_json, &res.upstream_model);
                (StatusCode::OK, Json(chat_resp)).into_response()
            }
            Err(err) => {
                let status = if err.is_rate_limit { 429 } else { err.status };
                state.telemetry.lock().unwrap().metrics.errors_total += 1;
                build_protocol_error("openai", status, err.is_rate_limit, err.retry_after, &err.message)
            }
        }
    } else {
        let t0 = Instant::now();
        match execute_canonical_stream(&state, &opt_body, None, false).await {
            Ok(mut handle) => {
                let log_id = Uuid::new_v4().to_string();
                let client_agent = detect_client_agent_with_config(
                    &headers,
                    &req_model,
                    &handle.upstream_model,
                    "chat",
                    &cfg,
                );
                let stream_model = handle.upstream_model.clone();
                state.telemetry.lock().unwrap().add_log_full(
                    log_id.clone(),
                    client_agent,
                    &handle.upstream_model,
                    &handle.provider_name,
                    handle.protocol.as_str(),
                    200,
                    opt_report.tokens_after,
                    0,
                    0,
                    opt_report.tokens_saved,
                    t0.elapsed().as_millis() as u64,
                    true,
                );

                let (raw_tx, raw_rx) = mpsc::channel::<Result<bytes::Bytes, Infallible>>(128);
                let st_stream = state.clone();
                tokio::spawn(async move {
                    let mut adapter = AnthropicToChatStreamAdapter::new(stream_model);
                    while let Some(ev) = handle.rx.recv().await {
                        match ev {
                            CanonicalStreamEvent::Anthropic(ename, data) => {
                                if ename == "message_delta" {
                                    if let Some(usage) = data.get("usage") {
                                        st_stream
                                            .telemetry
                                            .lock()
                                            .unwrap()
                                            .settle_stream_usage(&log_id, usage);
                                    }
                                }
                                for chunk in adapter.handle_anthropic_event(&ename, &data) {
                                    let line = format!("data: {chunk}\n\n");
                                    if raw_tx.send(Ok(bytes::Bytes::from(line))).await.is_err() {
                                        return;
                                    }
                                }
                            }
                            CanonicalStreamEvent::Error(err) => {
                                let err_json = json!({
                                    "error": { "message": redact_secrets(&err.message), "type": "upstream_error" }
                                });
                                let _ = raw_tx
                                    .send(Ok(bytes::Bytes::from(format!("data: {err_json}\n\n"))))
                                    .await;
                                return;
                            }
                        }
                    }
                    let _ = raw_tx
                        .send(Ok(bytes::Bytes::from("data: [DONE]\n\n")))
                        .await;
                });

                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/event-stream; charset=utf-8")
                    .header(header::CACHE_CONTROL, "no-cache, no-transform")
                    .header("X-Accel-Buffering", "no")
                    .body(Body::from_stream(ReceiverStream::new(raw_rx)))
                    .unwrap()
            }
            Err(err) => {
                let status = if err.is_rate_limit { 429 } else { err.status };
                state.telemetry.lock().unwrap().metrics.errors_total += 1;
                build_protocol_error("openai", status, err.is_rate_limit, err.retry_after, &err.message)
            }
        }
    }
}

// ============================================================================
// INBOUND 4: OpenAI Responses API (/v1/responses, /responses)
// ============================================================================
async fn handle_responses(
    State(state): State<Arc<BridgeState>>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if let Err(msg) = verify_local_client_auth(&state, &headers, None) {
        return build_protocol_error("openai", 401, false, None, &msg);
    }
    {
        let mut t = state.telemetry.lock().unwrap();
        t.metrics.requests_total += 1;
        t.metrics.responses_pass_through_requests += 1;
    }

    let cfg = state.config.read().unwrap().clone();
    let ctx_cfg = state.context_opt.read().unwrap().clone();
    let anth_req = convert_responses_to_anthropic_request(&body);
    let (opt_body, opt_report) = optimize_anthropic_request(&anth_req, &ctx_cfg);

    let session_id = headers
        .get("x-claude-code-session-id")
        .or_else(|| headers.get("x-session-id"))
        .and_then(|v| v.to_str().ok());
    let req_model = body
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or(&cfg.models.default)
        .to_string();
    let is_stream = body.get("stream").and_then(Value::as_bool).unwrap_or(false);

    if !is_stream {
        let t0 = Instant::now();
        match execute_canonical_json(&state, &opt_body, session_id, false).await {
            Ok(res) => {
                let client_agent = detect_client_agent_with_config(
                    &headers,
                    &req_model,
                    &res.upstream_model,
                    "responses",
                    &cfg,
                );
                let in_tok = res.anth_json["usage"]["input_tokens"].as_u64().unwrap_or(0);
                let out_tok = res.anth_json["usage"]["output_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                let cached = res.anth_json["usage"]["cache_read_input_tokens"]
                    .as_u64()
                    .unwrap_or(0);
                state.telemetry.lock().unwrap().add_log_full(
                    Uuid::new_v4().to_string(),
                    client_agent,
                    &res.upstream_model,
                    &res.provider_name,
                    res.protocol.as_str(),
                    200,
                    in_tok,
                    out_tok,
                    cached,
                    opt_report.tokens_saved,
                    t0.elapsed().as_millis() as u64,
                    false,
                );
                let resp_json =
                    convert_anthropic_json_to_responses(&res.anth_json, &res.upstream_model);
                (StatusCode::OK, Json(resp_json)).into_response()
            }
            Err(err) => {
                let status = if err.is_rate_limit { 429 } else { err.status };
                state.telemetry.lock().unwrap().metrics.errors_total += 1;
                build_protocol_error("openai", status, err.is_rate_limit, err.retry_after, &err.message)
            }
        }
    } else {
        let t0 = Instant::now();
        match execute_canonical_stream(&state, &opt_body, session_id, false).await {
            Ok(mut handle) => {
                let log_id = Uuid::new_v4().to_string();
                let client_agent = detect_client_agent_with_config(
                    &headers,
                    &req_model,
                    &handle.upstream_model,
                    "responses",
                    &cfg,
                );
                let stream_model = handle.upstream_model.clone();
                state.telemetry.lock().unwrap().add_log_full(
                    log_id.clone(),
                    client_agent,
                    &handle.upstream_model,
                    &handle.provider_name,
                    handle.protocol.as_str(),
                    200,
                    opt_report.tokens_after,
                    0,
                    0,
                    opt_report.tokens_saved,
                    t0.elapsed().as_millis() as u64,
                    true,
                );

                let (raw_tx, raw_rx) = mpsc::channel::<Result<bytes::Bytes, Infallible>>(128);
                let st_stream = state.clone();
                tokio::spawn(async move {
                    let mut adapter = AnthropicToResponsesStreamAdapter::new(stream_model);
                    while let Some(ev) = handle.rx.recv().await {
                        match ev {
                            CanonicalStreamEvent::Anthropic(ename, data) => {
                                if ename == "message_delta" {
                                    if let Some(usage) = data.get("usage") {
                                        st_stream
                                            .telemetry
                                            .lock()
                                            .unwrap()
                                            .settle_stream_usage(&log_id, usage);
                                    }
                                }
                                for (r_event, r_data) in
                                    adapter.handle_anthropic_event(&ename, &data)
                                {
                                    let chunk = format!("event: {r_event}\ndata: {r_data}\n\n");
                                    if raw_tx.send(Ok(bytes::Bytes::from(chunk))).await.is_err() {
                                        return;
                                    }
                                }
                            }
                            CanonicalStreamEvent::Error(err) => {
                                let data = json!({
                                    "type": "error",
                                    "error": {
                                        "type": if err.is_rate_limit { "rate_limit_error" } else { "upstream_error" },
                                        "message": redact_secrets(&err.message)
                                    }
                                });
                                let chunk = format!("event: error\ndata: {data}\n\n");
                                let _ = raw_tx.send(Ok(bytes::Bytes::from(chunk))).await;
                                return;
                            }
                        }
                    }
                });

                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/event-stream; charset=utf-8")
                    .header(header::CACHE_CONTROL, "no-cache, no-transform")
                    .header("X-Accel-Buffering", "no")
                    .body(Body::from_stream(ReceiverStream::new(raw_rx)))
                    .unwrap()
            }
            Err(err) => {
                let status = if err.is_rate_limit { 429 } else { err.status };
                state.telemetry.lock().unwrap().metrics.errors_total += 1;
                build_protocol_error("openai", status, err.is_rate_limit, err.retry_after, &err.message)
            }
        }
    }
}

async fn not_found_handler(req: Request<Body>) -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "error": {
                "message": format!("Unsupported route: {} {}", req.method(), req.uri().path())
            }
        })),
    )
        .into_response()
}

pub fn build_router(state: Arc<BridgeState>) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/dashboard", get(serve_index))
        .route("/ui", get(serve_index))
        .route("/styles.css", get(serve_css))
        .route("/ui/styles.css", get(serve_css))
        .route("/app.js", get(serve_app_js))
        .route("/ui/app.js", get(serve_app_js))
        .route("/icons.js", get(serve_icons_js))
        .route("/ui/icons.js", get(serve_icons_js))
        .route("/health", get(handle_health))
        .route("/status", get(handle_health))
        .route("/api/stats", get(handle_health))
        .route("/api/health", get(handle_health))
        .route("/api/app-status", get(handle_app_status))
        .route("/app-status", get(handle_app_status))
        .route("/api/apply/claude-desktop", post(handle_apply_desktop))
        .route("/api/apply/claude-code", post(handle_apply_code))
        .route("/api/apply/deepseek-harness", post(handle_apply_dsh))
        .route("/api/apply/gemini-cli", post(handle_apply_gemini_cli))
        .route("/api/apply/all", post(handle_apply_all))
        .route("/api/config", post(handle_save_provider))
        .route("/api/provider", post(handle_save_provider))
        .route(
            "/api/providers",
            get(handle_get_providers).post(handle_upsert_provider),
        )
        .route("/api/providers/delete", post(handle_delete_provider))
        .route(
            "/api/providers/reset-health",
            post(handle_reset_provider_health),
        )
        .route("/api/providers/probe", post(handle_probe_provider))
        .route("/api/local-auth", get(handle_get_local_auth))
        .route(
            "/api/local-auth/settings",
            post(handle_update_local_auth_settings),
        )
        .route("/api/local-auth/rotate", post(handle_rotate_local_key))
        .route("/api/local-auth/keys", post(handle_create_local_client_key))
        .route(
            "/api/local-auth/keys/delete",
            post(handle_delete_local_client_key),
        )
        .route(
            "/api/context-optimizer",
            get(handle_get_context_opt).post(handle_save_context_opt),
        )
        .route(
            "/api/platform/config",
            get(handle_get_platform_config).post(handle_save_platform_config),
        )
        .route("/api/platform/summary", get(handle_platform_summary))
        .route("/api/platform/models", get(handle_platform_models))
        .route(
            "/api/platform/models/auto-map",
            post(handle_platform_models_auto_map),
        )
        .route("/api/platform/tokens", get(handle_platform_tokens))
        .route(
            "/api/platform/tokens/create",
            post(handle_platform_token_create),
        )
        .route(
            "/api/platform/tokens/update",
            post(handle_platform_token_update),
        )
        .route(
            "/api/platform/tokens/delete",
            post(handle_platform_token_delete),
        )
        .route(
            "/api/platform/tokens/bind",
            post(handle_platform_token_bind),
        )
        .route("/api/platform/logs", get(handle_platform_logs))
        .route("/api/platform/checkin", post(handle_platform_checkin))
        .route("/api/shield", post(handle_save_shield))
        .route("/api/probe-models", post(handle_probe_models))
        .route("/api/logs/clear", post(handle_clear_logs))
        .route("/api/restart", post(handle_restart))
        .route("/api/update/check", get(handle_update_check))
        // Inference routes (Anthropic, OpenAI Chat, OpenAI Responses, Google Gemini Native)
        .route("/v1/models", get(handle_list_models))
        .route("/models", get(handle_list_models))
        .route("/v1beta/models", get(handle_list_gemini_models))
        .route("/v1beta/models/{*model_action}", post(handle_gemini_action))
        .route("/v1/models/{*model_action}", post(handle_gemini_action))
        .route("/v1/messages/count_tokens", post(handle_count_tokens))
        .route("/messages/count_tokens", post(handle_count_tokens))
        .route("/v1/messages", post(handle_messages))
        .route("/messages", post(handle_messages))
        .route("/v1/chat/completions", post(handle_chat_completions))
        .route("/chat/completions", post(handle_chat_completions))
        .route("/v1/responses", post(handle_responses))
        .route("/responses", post(handle_responses))
        .fallback(not_found_handler)
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024))
        .layer(middleware::from_fn(cors_middleware))
        .with_state(state)
}

pub async fn start_bridge_on_listener(
    listener: tokio::net::TcpListener,
    state: Arc<BridgeState>,
) -> std::io::Result<()> {
    state.spawn_background_scheduler();
    let app = build_router(state);
    axum::serve(listener, app).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ModelConfig;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn serves_embedded_ui_and_health_json() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let state = BridgeState::new("2.2.0".to_string());
        let srv = tokio::spawn(async move {
            let _ = start_bridge_on_listener(listener, state).await;
        });

        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream
            .write_all(b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut resp = String::new();
        stream.read_to_string(&mut resp).await.unwrap();
        assert!(resp.contains("200 OK"));
        assert!(resp.contains("\"version\":\"2.2.0\""));
        assert!(resp.contains("localBridgeKeyMasked"));

        let mut html_stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        html_stream
            .write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut html_resp = String::new();
        html_stream.read_to_string(&mut html_resp).await.unwrap();
        assert!(html_resp.contains("200 OK"));
        assert!(html_resp.contains("AuraBridge"));
        assert!(!html_resp.contains("fonts.googleapis.com"));

        srv.abort();
    }

    #[tokio::test]
    async fn enforces_local_key_and_fails_over_from_broken_primary_to_gemini_backup() {
        // Mock Provider 1 (returns 429 rate limit)
        let p1_app = Router::new().route(
            "/v1beta/models/{*action}",
            post(|| async {
                (
                    StatusCode::TOO_MANY_REQUESTS,
                    Json(json!({ "error": { "message": "rate limit exceeded" } })),
                )
            }),
        );
        let p1_l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let p1_addr = p1_l.local_addr().unwrap();
        let p1_srv = tokio::spawn(async move {
            axum::serve(p1_l, p1_app).await.unwrap();
        });

        // Mock Provider 2 (healthy Google Gemini Native — verifies upstream secret key is NOT the local key!)
        let p2_app = Router::new().route(
            "/v1beta/models/{*action}",
            post(|headers: HeaderMap| async move {
                let got_key = headers
                    .get("x-goog-api-key")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                assert_eq!(got_key, "AIzaSyRealBackupSecretKey123456");
                Json(json!({
                    "responseId": "gem_ok_1",
                    "candidates": [{
                        "content": {
                            "role": "model",
                            "parts": [{ "text": "Hello from Gemini Backup!" }]
                        },
                        "finishReason": "STOP"
                    }],
                    "usageMetadata": {
                        "promptTokenCount": 30,
                        "candidatesTokenCount": 12
                    }
                }))
            }),
        );
        let p2_l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let p2_addr = p2_l.local_addr().unwrap();
        let p2_srv = tokio::spawn(async move {
            axum::serve(p2_l, p2_app).await.unwrap();
        });

        // Bridge server with fast retry delays and two providers
        let state = BridgeState::new("2.2.0".to_string());
        {
            let mut cfg = state.config.write().unwrap();
            cfg.retry_base_delay_ms = 10;
            cfg.retry_max_delay_ms = 20;
            cfg.max_upstream_retries = 1;
        }
        {
            let mut auth = state.local_auth.write().unwrap();
            auth.require_local_auth = true;
            auth.primary_key = "ab-local-testclientkey0000000000000000".to_string();
        }
        {
            let mut pool = state.providers.write().unwrap();
            pool.providers = vec![
                ProviderEntry {
                    id: "p1".into(),
                    name: "Primary Down".into(),
                    kind: ProviderKind::NewApi,
                    protocol: UpstreamProtocol::GeminiNative,
                    base_url: format!("http://{p1_addr}"),
                    api_key: "sk-primary-secret-key-12345678".into(),
                    enabled: true,
                    priority: 1,
                    user_agent: None,
                    models: ModelConfig {
                        opus: "gemini-4-neon".into(),
                        sonnet: "gemini-4-carbon".into(),
                        haiku: "deepseek-v4.1-flash".into(),
                        default: "gemini-4-neon".into(),
                    },
                    available_models: vec![],
                    cooldown_secs: 60,
                    timeout_ms: Some(5000),
                },
                ProviderEntry {
                    id: "p2".into(),
                    name: "Gemini Backup".into(),
                    kind: ProviderKind::GoogleGemini,
                    protocol: UpstreamProtocol::GeminiNative,
                    base_url: format!("http://{p2_addr}"),
                    api_key: "AIzaSyRealBackupSecretKey123456".into(),
                    enabled: true,
                    priority: 2,
                    user_agent: None,
                    models: ModelConfig {
                        opus: "gemini-2.5-pro".into(),
                        sonnet: "gemini-2.5-flash".into(),
                        haiku: "gemini-2.5-flash-lite".into(),
                        default: "gemini-2.5-pro".into(),
                    },
                    available_models: vec!["gemini-2.5-pro".into()],
                    cooldown_secs: 60,
                    timeout_ms: Some(5000),
                },
            ];
            pool.health.clear();
        }

        let b_l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let b_addr = b_l.local_addr().unwrap();
        let st_c = state.clone();
        let b_srv = tokio::spawn(async move {
            let _ = axum::serve(b_l, build_router(st_c)).await;
        });

        let client = reqwest::Client::new();

        // 1) Request with WRONG key must be rejected with 401
        let unauth = client
            .post(format!("http://{b_addr}/v1/messages"))
            .header("x-api-key", "sk-wrong-key")
            .json(&json!({
                "model": "claude-opus-4-6",
                "max_tokens": 128,
                "messages": [{ "role": "user", "content": "Hi" }]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth.status().as_u16(), 401);

        // 2) Request with LOCAL bridge key succeeds via automatic failover to Gemini Backup!
        let ok_resp = client
            .post(format!("http://{b_addr}/v1/messages"))
            .header("x-api-key", "ab-local-testclientkey0000000000000000")
            .json(&json!({
                "model": "claude-opus-4-6",
                "max_tokens": 128,
                "messages": [{ "role": "user", "content": "Hi" }]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(ok_resp.status().as_u16(), 200);
        let body: Value = ok_resp.json().await.unwrap();
        assert_eq!(body["content"][0]["text"], "Hello from Gemini Backup!");
        assert!(state.telemetry.lock().unwrap().metrics.failovers_total >= 1);

        // 3) Inbound native Gemini CLI endpoint also works with local key!
        let gem_resp = client
            .post(format!(
                "http://{b_addr}/v1beta/models/gemini-4-neon:generateContent"
            ))
            .header("x-goog-api-key", "ab-local-testclientkey0000000000000000")
            .json(&json!({
                "contents": [{ "role": "user", "parts": [{ "text": "Hello" }] }]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(gem_resp.status().as_u16(), 200);
        let gem_body: Value = gem_resp.json().await.unwrap();
        assert_eq!(
            gem_body["candidates"][0]["content"]["parts"][0]["text"],
            "Hello from Gemini Backup!"
        );

        b_srv.abort();
        p1_srv.abort();
        p2_srv.abort();
    }

    #[tokio::test]
    async fn streams_sse_with_auto_protocol_fallback_and_context_optimizer_savings() {
        // Mock gateway that returns 404 on /v1beta (testing Auto fallback to /v1/chat/completions!)
        // and streams SSE from /v1/chat/completions!
        let gw_app = Router::new()
            .route(
                "/v1beta/models/{*action}",
                post(|| async {
                    (
                        StatusCode::NOT_FOUND,
                        Json(json!({ "error": { "message": "v1beta not enabled on this gateway" } })),
                    )
                }),
            )
            .route(
                "/v1/chat/completions",
                post(|| async {
                    let sse = "data: {\"id\":\"chatcmpl-9\",\"choices\":[{\"index\":0,\"delta\":{\"reasoning_content\":\"Thinking...\"}}]}\n\ndata: {\"id\":\"chatcmpl-9\",\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Streamed OK!\"}}]}\n\ndata: {\"id\":\"chatcmpl-9\",\"choices\":[{\"index\":0,\"delta\":{},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":20,\"prompt_tokens_details\":{\"cached_tokens\":40}}}\n\ndata: [DONE]\n\n";
                    (
                        [(axum::http::header::CONTENT_TYPE, "text/event-stream")],
                        sse,
                    )
                }),
            );
        let gw_l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let gw_addr = gw_l.local_addr().unwrap();
        let gw_srv = tokio::spawn(async move {
            axum::serve(gw_l, gw_app).await.unwrap();
        });

        let state = BridgeState::new("2.2.0".to_string());
        {
            let mut auth = state.local_auth.write().unwrap();
            auth.require_local_auth = true;
            auth.primary_key = "ab-local-streamtestkey0000000000000000".into();
        }
        {
            let mut copt = state.context_opt.write().unwrap();
            *copt = ContextOptConfig::from_preset(ContextOptPreset::Aggressive);
        }
        {
            let mut pool = state.providers.write().unwrap();
            pool.providers = vec![ProviderEntry {
                id: "gw1".into(),
                name: "Auto Gateway".into(),
                kind: ProviderKind::NewApi,
                protocol: UpstreamProtocol::Auto,
                base_url: format!("http://{gw_addr}"),
                api_key: "sk-gw-secret-key-12345678".into(),
                enabled: true,
                priority: 1,
                user_agent: None,
                models: ModelConfig::default(),
                available_models: vec![],
                cooldown_secs: 60,
                timeout_ms: Some(5000),
            }];
            pool.health.clear();
        }

        let b_l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let b_addr = b_l.local_addr().unwrap();
        let st_c = state.clone();
        let b_srv = tokio::spawn(async move {
            let _ = axum::serve(b_l, build_router(st_c)).await;
        });

        let dup_output = "Repeated log line from build output.\n".repeat(100);
        let client = reqwest::Client::new();
        let resp = client
            .post(format!("http://{b_addr}/v1/messages"))
            .header("x-api-key", "ab-local-streamtestkey0000000000000000")
            .json(&json!({
                "model": "claude-opus-4-6",
                "max_tokens": 512,
                "stream": true,
                "messages": [
                    { "role": "user", "content": "Check logs" },
                    { "role": "assistant", "content": [{ "type": "tool_use", "id": "c1", "name": "read", "input": {} }] },
                    { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "c1", "content": dup_output }] },
                    { "role": "assistant", "content": "Checked" },
                    { "role": "user", "content": "Again" },
                    { "role": "assistant", "content": [{ "type": "tool_use", "id": "c2", "name": "read", "input": {} }] },
                    { "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "c2", "content": dup_output }] }
                ]
            }))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status().as_u16(), 200);
        let sse_body = resp.text().await.unwrap();
        assert!(sse_body.contains("thinking_delta"));
        assert!(sse_body.contains("Streamed OK!"));
        assert!(sse_body.contains("message_stop"));
        assert!(state.telemetry.lock().unwrap().metrics.tokens_saved_total > 200);

        // Also test OpenAI Chat Completions inbound route (/v1/chat/completions)
        let chat_resp = client
            .post(format!("http://{b_addr}/v1/chat/completions"))
            .header("Authorization", "Bearer ab-local-streamtestkey0000000000000000")
            .json(&json!({
                "model": "gemini-4-neon",
                "stream": true,
                "messages": [{ "role": "user", "content": "Hello from Cursor" }]
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(chat_resp.status().as_u16(), 200);
        let chat_sse = chat_resp.text().await.unwrap();
        assert!(chat_sse.contains("Streamed OK!"));
        assert!(chat_sse.contains("[DONE]"));

        b_srv.abort();
        gw_srv.abort();
    }
}
