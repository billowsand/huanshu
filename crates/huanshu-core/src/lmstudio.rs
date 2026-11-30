use anyhow::{bail, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Clone)]
pub struct LmStudioClient {
    client: Client,
    base_url: String,
    api_key: Option<String>,
}

/// Optimistic first batch size for `/v1/embeddings`; see [`LmStudioClient::embed`].
const MAX_EMBED_BATCH: usize = 128;

/// The provider's batch cap, once one of its 400s has told us. Starting the next
/// call at the learned cap saves one rejected request per call (the icon search
/// embeds a whole catalogue for every page).
static LEARNED_EMBED_BATCH: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(MAX_EMBED_BATCH);

/// True when the provider rejected the request because the batch was too large.
/// DashScope's text-embedding-v3 answers 400 with "batch size is invalid, it should
/// not be larger than 10.: input.contents".
fn is_batch_size_rejection(error: &anyhow::Error) -> bool {
    let message = error.to_string().to_ascii_lowercase();
    message.contains("batch size") || message.contains("batch_size")
}

/// Pull the provider's stated batch cap out of the error, if it names one. Providers
/// phrase it differently ("should not be larger than 10", "maximum of 16", ...), so a
/// miss is fine: the caller halves the batch instead.
fn batch_limit_from_rejection(error: &anyhow::Error) -> Option<usize> {
    let message = error.to_string();
    let lower = message.to_ascii_lowercase();
    for marker in [
        "larger than ",
        "less than or equal to ",
        "at most ",
        "no more than ",
        "maximum of ",
        "maximum is ",
        "up to ",
    ] {
        if let Some(position) = lower.find(marker) {
            let rest = &message[position + marker.len()..];
            let digits: String = rest
                .chars()
                .take_while(|character| character.is_ascii_digit())
                .collect();
            if let Ok(limit) = digits.parse::<usize>() {
                if limit > 0 {
                    return Some(limit);
                }
            }
        }
    }
    None
}

impl LmStudioClient {
    pub fn from_service(service: &crate::config::ModelServiceSettings) -> Result<Self> {
        Ok(Self {
            client: crate::network::build_client(&service.proxy)?,
            base_url: service
                .base_url
                .trim_end_matches('/')
                .trim_end_matches("/v1")
                .to_string(),
            api_key: None,
        }
        .with_api_key(&service.api_key))
    }

    pub fn with_api_key(mut self, key: impl Into<String>) -> Self {
        let k = key.into();
        self.api_key = if k.trim().is_empty() { None } else { Some(k) };
        self
    }

    fn apply_auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.api_key {
            Some(key) => req.bearer_auth(key),
            None => req,
        }
    }

    pub async fn list_models(&self) -> Result<Vec<String>> {
        let resp = self
            .apply_auth(self.client.get(format!("{}/v1/models", self.base_url)))
            .send()
            .await
            .context("failed to call LM Studio models endpoint")?;
        let status = resp.status();
        let body = resp.text().await?;
        if !status.is_success() {
            bail!("LM Studio models endpoint failed: {status} {body}");
        }
        let parsed: ModelsResponse =
            serde_json::from_str(&body).context("failed to parse models response")?;
        Ok(parsed.data.into_iter().map(|m| m.id).collect())
    }

    pub async fn generate_text(&self, model: &str, system: &str, user: &str) -> Result<String> {
        let mut payload = json!({
            "model": model,
            "temperature": 0.2,
            "stream": false,
            "messages": [
                { "role": "system", "content": system },
                { "role": "user", "content": user }
            ]
        });
        self.disable_thinking(model, &mut payload);
        let _audit = RequestAudit::start(model, &payload);
        let resp = self
            .apply_auth(
                self.client
                    .post(format!("{}/v1/chat/completions", self.base_url)),
            )
            .json(&payload)
            .send()
            .await
            .context("failed to call LM Studio chat completions")?;
        let status = resp.status();
        let body = resp.text().await?;
        if !status.is_success() {
            bail!("LM Studio chat completions failed: {status} {body}");
        }
        let parsed: ChatCompletionResponse =
            serde_json::from_str(&body).context("failed to parse chat response")?;
        ensure_direct_response(&parsed)?;
        let content = parsed
            .choices
            .into_iter()
            .next()
            .and_then(|choice| choice.message.content)
            .ok_or_else(|| anyhow::anyhow!("chat response contained no content"))?;
        Ok(content)
    }

    pub async fn embed(&self, model: &str, inputs: &[String]) -> Result<Vec<Vec<f32>>> {
        let no_progress = |_: usize, _: usize| {};
        self.embed_with_progress(model, inputs, &no_progress).await
    }

    /// Like [`Self::embed`], but reports `(done, total)` after every successfully
    /// embedded batch, so a long icon-cache build can show real progress.
    pub async fn embed_with_progress(
        &self,
        model: &str,
        inputs: &[String],
        progress: &(dyn Fn(usize, usize) + Send + Sync),
    ) -> Result<Vec<Vec<f32>>> {
        // Most OpenAI-compatible providers take a large array, but some cap the batch
        // (DashScope's text-embedding-v3 rejects anything above 10 with a 400). Start
        // at the cap learned from an earlier call (if any), otherwise optimistically,
        // then shrink the batch when the provider says it is too big and retry the
        // same inputs from the same offset: no input is skipped or reordered.
        let mut output = Vec::with_capacity(inputs.len());
        let mut batch_limit = LEARNED_EMBED_BATCH
            .load(std::sync::atomic::Ordering::Relaxed)
            .clamp(1, MAX_EMBED_BATCH);
        let mut index = 0;
        while index < inputs.len() {
            let end = (index + batch_limit).min(inputs.len());
            match self.embed_batch(model, &inputs[index..end]).await {
                Ok(vectors) => {
                    output.extend(vectors);
                    index = end;
                    progress(index, inputs.len());
                }
                Err(error) if end - index > 1 && is_batch_size_rejection(&error) => {
                    let current = end - index;
                    // Only trust a parsed cap that is actually smaller than the batch that
                    // just failed; otherwise halve, so a stray number in the message can
                    // never make the retry shrink by one input at a time.
                    let next = match batch_limit_from_rejection(&error) {
                        Some(limit) if limit < current => limit,
                        _ => current / 2,
                    }
                    .clamp(1, current - 1);
                    eprintln!(
                        "[embeddings] provider rejected a batch of {current}: {error}; retrying with {next}"
                    );
                    batch_limit = next;
                    // Remember it for the rest of the process: the icon search embeds
                    // the catalogue once per page, so a per-call discovery costs one
                    // wasted request each time.
                    let learned = LEARNED_EMBED_BATCH.load(std::sync::atomic::Ordering::Relaxed);
                    LEARNED_EMBED_BATCH
                        .store(learned.min(next), std::sync::atomic::Ordering::Relaxed);
                }
                Err(error) => return Err(error),
            }
        }
        if let Some(first) = output.first() {
            if first.is_empty()
                || output
                    .iter()
                    .any(|row| row.len() != first.len() || row.iter().any(|v| !v.is_finite()))
            {
                bail!("embedding response has invalid or inconsistent dimensions");
            }
        }
        Ok(output)
    }

    async fn embed_batch(&self, model: &str, inputs: &[String]) -> Result<Vec<Vec<f32>>> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let payload = json!({
            "model": model,
            "input": inputs,
        });
        let resp = self
            .apply_auth(self.client.post(format!("{}/v1/embeddings", self.base_url)))
            .json(&payload)
            .send()
            .await
            .context("failed to call LM Studio embeddings")?;
        let status = resp.status();
        let body = resp.text().await?;
        if !status.is_success() {
            bail!("LM Studio embeddings failed: {status} {body}");
        }
        let mut parsed: EmbeddingResponse =
            serde_json::from_str(&body).context("failed to parse embeddings response")?;
        if parsed.data.len() != inputs.len() {
            bail!(
                "embedding count mismatch: sent {}, got {}",
                inputs.len(),
                parsed.data.len()
            );
        }
        if parsed.data.iter().any(|item| item.index.is_some()) {
            parsed.data.sort_by_key(|item| item.index);
            if parsed
                .data
                .iter()
                .enumerate()
                .any(|(i, item)| item.index != Some(i))
            {
                bail!("embedding response has missing or duplicate indices");
            }
        }
        Ok(parsed.data.into_iter().map(|item| item.embedding).collect())
    }

    /// Send one image plus a text prompt to the multimodal model and return its answer.
    pub async fn generate_vision(
        &self,
        model: &str,
        image_path: &str,
        prompt: &str,
    ) -> Result<String> {
        let image_data = std::fs::read(image_path)?;
        let base64_image = base64_encode(&image_data);
        let image_url = format!(
            "data:{};base64,{}",
            image_mime_type(image_path),
            base64_image
        );

        let mut payload = json!({
            "model": model,
            "temperature": 0.3,
            "stream": false,
            "messages": [
                {
                    "role": "user",
                    "content": [
                        {
                            "type": "text",
                            "text": prompt
                        },
                        {
                            "type": "image_url",
                            "image_url": {
                                "url": image_url
                            }
                        }
                    ]
                }
            ]
        });
        self.disable_thinking(model, &mut payload);
        let _audit = RequestAudit::start(model, &payload);

        let resp = self
            .apply_auth(
                self.client
                    .post(format!("{}/v1/chat/completions", self.base_url)),
            )
            .json(&payload)
            .send()
            .await
            .context("failed to call the vision model")?;
        let status = resp.status();
        let body = resp.text().await?;
        if !status.is_success() {
            bail!("Vision request failed: {status} {body}");
        }
        let parsed: ChatCompletionResponse =
            serde_json::from_str(&body).context("failed to parse the vision response")?;
        ensure_direct_response(&parsed)?;
        let content = parsed
            .choices
            .into_iter()
            .next()
            .and_then(|choice| choice.message.content)
            .ok_or_else(|| anyhow::anyhow!("vision response contained no content"))?;
        Ok(content)
    }

    /// One-off description of a single image, used when an asset is imported.
    pub async fn generate_image_caption(&self, model: &str, image_path: &str) -> Result<String> {
        self.generate_vision(
            model,
            image_path,
            "请描述这张图片的内容，用中文简短回答（50字以内）。只描述图像内容，不要有其他解释。",
        )
        .await
    }

    fn disable_thinking(&self, model: &str, payload: &mut serde_json::Value) {
        // Qwen-compatible cloud HTTP APIs require this at the top level, not
        // inside an SDK's extra_body or LM Studio's template options.
        let host = reqwest::Url::parse(&self.base_url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        let local = matches!(host.as_str(), "127.0.0.1" | "localhost" | "::1");
        if model.to_ascii_lowercase().contains("qwen")
            || host.ends_with("dmxapi.cn")
            || host.contains("dashscope")
        {
            payload["enable_thinking"] = json!(false);
        }
        if local {
            payload["chat_template_kwargs"] = json!({"enable_thinking":false});
        }
    }
}

fn ensure_direct_response(response: &ChatCompletionResponse) -> Result<()> {
    let reasoning_tokens = response
        .usage
        .pointer("/completion_tokens_details/reasoning_tokens")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let reasoning = response.choices.iter().any(|choice| {
        let message = &choice.message;
        message.reasoning_content.as_ref().is_some_and(nonempty)
            || message.reasoning.as_ref().is_some_and(nonempty)
            || message
                .content
                .as_ref()
                .is_some_and(|s| s.contains("<think>") || s.contains("<thinking>"))
    });
    audit_record(
        json!({"event":"response","reasoning_present":reasoning,"reasoning_tokens":reasoning_tokens}),
    );
    if reasoning || reasoning_tokens > 0 {
        bail!("model returned thinking despite direct-response mode; check provider/model compatibility");
    }
    Ok(())
}

fn nonempty(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => false,
        serde_json::Value::String(s) => !s.trim().is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
        _ => true,
    }
}

// Opt-in diagnostics contain request metadata only, never credentials or prompts.
fn audit_record(mut value: serde_json::Value) {
    use std::io::Write;
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let Some(path) = std::env::var_os("HUANSHU_MODEL_AUDIT") else {
        return;
    };
    let Ok(_guard) = LOCK.lock() else {
        return;
    };
    value["timestamp_ms"] = json!(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis());
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "{value}");
    }
}
struct RequestAudit(usize);
impl RequestAudit {
    fn start(model: &str, payload: &serde_json::Value) -> Self {
        static ID: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let id = ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        audit_record(
            json!({"event":"start","id":id,"model":model,"stream":payload["stream"],"enable_thinking":payload["enable_thinking"],"chat_template_kwargs":payload["chat_template_kwargs"]}),
        );
        Self(id)
    }
}
impl Drop for RequestAudit {
    fn drop(&mut self) {
        audit_record(json!({"event":"end","id":self.0}));
    }
}

/// MIME type from the file extension, for the data URL handed to the vision model.
fn image_mime_type(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else {
        "image/jpeg"
    }
}

fn base64_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::new();
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        result.push(ALPHABET[b0 >> 2] as char);
        result.push(ALPHABET[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        if chunk.len() > 1 {
            result.push(ALPHABET[((b1 & 0x0f) << 2) | (b2 >> 6)] as char);
        } else {
            result.push('=');
        }
        if chunk.len() > 2 {
            result.push(ALPHABET[b2 & 0x3f] as char);
        } else {
            result.push('=');
        }
    }
    result
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
    #[serde(default)]
    usage: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Debug, Deserialize)]
struct ChatMessage {
    content: Option<String>,
    #[serde(default)]
    reasoning_content: Option<serde_json::Value>,
    #[serde(default)]
    reasoning: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize, Serialize)]
struct EmbeddingResponse {
    data: Vec<EmbeddingItem>,
}

#[derive(Debug, Deserialize, Serialize)]
struct EmbeddingItem {
    embedding: Vec<f32>,
    #[serde(default)]
    index: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct ModelsResponse {
    data: Vec<ModelItem>,
}

#[derive(Debug, Deserialize)]
struct ModelItem {
    id: String,
}

#[cfg(test)]
mod direct_response_tests {
    use super::*;
    #[test]
    fn cloud_qwen_uses_top_level_switch_and_accepts_v1_base_url() {
        let service = crate::config::ModelServiceSettings::new(
            "https://www.dmxapi.cn/v1/",
            "test-key",
            "qwen3.8-flash",
        );
        let client = LmStudioClient::from_service(&service).unwrap();
        assert_eq!(client.base_url, "https://www.dmxapi.cn");
        let mut payload = json!({"model":"qwen3.8-flash","stream":false});
        client.disable_thinking("qwen3.8-flash", &mut payload);
        assert_eq!(payload["enable_thinking"], false);
        assert!(payload.get("chat_template_kwargs").is_none());
        assert!(payload.get("reasoning_effort").is_none());
    }
    #[test]
    fn local_qwen_disables_both_template_and_server_thinking() {
        let client = LmStudioClient::from_service(&crate::config::ModelServiceSettings::new(
            "http://127.0.0.1:12345",
            "",
            "qwen/local",
        ))
        .unwrap();
        let mut payload = json!({});
        client.disable_thinking("qwen/local", &mut payload);
        assert_eq!(payload["chat_template_kwargs"]["enable_thinking"], false);
        assert_eq!(payload["enable_thinking"], false);
    }
    #[test]
    fn reasoning_is_rejected_instead_of_silently_discarded() {
        for message in [
            json!({"content":"ok","reasoning_content":"reasoning"}),
            json!({"content":"ok","reasoning":[{"text":"reasoning"}]}),
            json!({"content":"<think>reasoning</think>ok"}),
        ] {
            let response: ChatCompletionResponse =
                serde_json::from_value(json!({"choices":[{"message":message}]})).unwrap();
            assert!(ensure_direct_response(&response).is_err());
        }
        let response:ChatCompletionResponse=serde_json::from_value(json!({"choices":[{"message":{"content":"ok"}}],"usage":{"completion_tokens_details":{"reasoning_tokens":12}}})).unwrap();
        assert!(ensure_direct_response(&response).is_err());
    }
    #[test]
    fn empty_reasoning_fields_are_valid_for_non_thinking_responses() {
        let response:ChatCompletionResponse=serde_json::from_value(json!({"choices":[{"message":{"content":"ok","reasoning_content":"","reasoning":null}}],"usage":{"completion_tokens_details":{"reasoning_tokens":0}}})).unwrap();
        ensure_direct_response(&response).unwrap();
    }
}

#[cfg(test)]
mod adaptive_embedding_batch_tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// A provider that caps `/v1/embeddings` at 3 inputs (DashScope caps at 10 and answers
    /// 400 "batch size is invalid, it should not be larger than 10."): the client must shrink
    /// the batch, retry from the same offset, and keep every vector aligned with its input.
    #[tokio::test]
    async fn embedding_batches_shrink_to_the_provider_cap() {
        const CAP: usize = 3;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock embeddings server");
        listener
            .set_nonblocking(true)
            .expect("nonblocking listener");
        let address = listener.local_addr().expect("mock address");
        let stop = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(Mutex::new(Vec::<usize>::new()));
        let server_stop = stop.clone();
        let server_seen = seen.clone();
        let server = std::thread::spawn(move || {
            while !server_stop.load(Ordering::SeqCst) {
                let (mut stream, _) = match listener.accept() {
                    Ok(accepted) => accepted,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                        continue;
                    }
                    Err(error) => panic!("mock accept failed: {error}"),
                };
                stream.set_nonblocking(false).expect("blocking stream");
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .expect("read timeout");

                let mut header = Vec::new();
                let mut byte = [0u8; 1];
                while !header.ends_with(b"\r\n\r\n") {
                    stream.read_exact(&mut byte).expect("read request header");
                    header.push(byte[0]);
                    assert!(header.len() < 64 * 1024, "request header too large");
                }
                let header = String::from_utf8(header).expect("utf-8 header");
                let length = header
                    .lines()
                    .find_map(|line| {
                        line.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|value| value.trim().parse::<usize>().expect("content length"))
                    })
                    .unwrap_or(0);
                let mut body = vec![0u8; length];
                stream.read_exact(&mut body).expect("read request body");
                let payload: serde_json::Value =
                    serde_json::from_slice(&body).expect("request JSON");
                let inputs: Vec<&str> = payload["input"]
                    .as_array()
                    .expect("input array")
                    .iter()
                    .map(|value| value.as_str().expect("input string"))
                    .collect();
                server_seen.lock().unwrap().push(inputs.len());

                let (status, body) = if inputs.len() > CAP {
                    (
                        "400 Bad Request",
                        r#"{"error":{"message":"Value error, batch size is invalid, it should not be larger than 3.: input.contents","type":"InvalidParameter"}}"#.to_string(),
                    )
                } else {
                    let data: Vec<serde_json::Value> = inputs
                        .iter()
                        .enumerate()
                        .map(|(index, text)| {
                            json!({
                                "index": index,
                                "embedding": [
                                    text.chars().count() as f64,
                                    text.chars().next().unwrap() as u32 as f64,
                                ],
                            })
                        })
                        .collect();
                    ("200 OK", json!({ "data": data }).to_string())
                };
                write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .expect("write response");
                stream.flush().ok();
            }
        });

        let client = LmStudioClient::from_service(&crate::config::ModelServiceSettings::new(
            format!("http://{address}"),
            "",
            "mock-embed",
        ))
        .expect("build client");
        let inputs: Vec<String> = ["alpha", "b", "cc", "ddd", "eeee", "fffff", "gggggg"]
            .iter()
            .map(|value| value.to_string())
            .collect();
        let reported = Arc::new(Mutex::new(Vec::<(usize, usize)>::new()));
        let reported_sink = reported.clone();
        let on_progress = move |done: usize, total: usize| {
            reported_sink.lock().unwrap().push((done, total));
        };
        let vectors = client
            .embed_with_progress("mock-embed", &inputs, &on_progress)
            .await
            .expect("adaptive batches must succeed");

        stop.store(true, Ordering::SeqCst);
        let _ = std::net::TcpStream::connect(address);
        server.join().expect("mock server thread");

        assert_eq!(
            reported.lock().unwrap().as_slice(),
            &[(3, 7), (6, 7), (7, 7)],
            "progress is reported after every successfully embedded batch"
        );

        assert_eq!(vectors.len(), inputs.len());
        for (vector, text) in vectors.iter().zip(inputs.iter()) {
            assert_eq!(
                vector,
                &vec![
                    text.chars().count() as f32,
                    text.chars().next().unwrap() as u32 as f32,
                ],
                "vectors must stay aligned with their inputs"
            );
        }
        let batches = seen.lock().unwrap().clone();
        assert_eq!(
            batches[0],
            inputs.len(),
            "the first attempt uses the optimistic batch"
        );
        assert!(
            batches[1..].iter().all(|size| *size <= CAP),
            "every retried batch must respect the provider cap: {batches:?}"
        );
        assert_eq!(
            batches.iter().filter(|size| **size <= CAP).sum::<usize>(),
            inputs.len(),
            "every input is embedded exactly once"
        );
    }
}
