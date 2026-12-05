//! Scryfall card image downloader with disk caching, API-only rate limiting,
//! bounded concurrency, automatic retries on 429/5xx, token lookup, fuzzy fallback,
//! and earliest-available-version selection.

use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, RETRY_AFTER, USER_AGENT};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::sync::{Mutex, Semaphore};
use tracing::{debug, warn};
use uuid::Uuid;

pub const SCRYFALL_API_BASE: &str = "https://api.scryfall.com";
pub const DEFAULT_MIN_REQUEST_SPACING: Duration = Duration::from_millis(100);
pub const DEFAULT_RETRY_BASE_DELAY: Duration = Duration::from_millis(250);
pub const DEFAULT_API_CONCURRENCY: usize = 4;
pub const DEFAULT_CDN_CONCURRENCY: usize = 12;
const MAX_RETRIES: usize = 3;
const RETRY_MULTIPLIERS: [u32; MAX_RETRIES] = [1, 3, 6]; // 250ms, 750ms, 1500ms at default base

#[derive(Debug, Error)]
pub enum ImageError {
    #[error("Either 'name' or both 'set' and 'collector' query parameters are required")]
    InvalidRequest,
    #[error("No image available for card")]
    NotFound,
    #[error("Upstream Scryfall request failed: {0}")]
    Upstream(String),
    #[error("Cache I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Query parameters accepted by `GET /api/cards/image`.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CardImageQuery {
    pub name: Option<String>,
    pub set: Option<String>,
    pub collector: Option<String>,
}

/// Minimal subset of Scryfall's `image_uris` object.
#[derive(Debug, Clone, Deserialize)]
pub struct ScryfallImageUris {
    pub normal: Option<String>,
    pub large: Option<String>,
    pub small: Option<String>,
}

impl ScryfallImageUris {
    pub fn best_url(&self) -> Option<&str> {
        self.normal
            .as_deref()
            .or(self.large.as_deref())
            .or(self.small.as_deref())
            .filter(|u| !u.trim().is_empty())
    }
}

/// Minimal subset of a Scryfall `card_face` object for double-faced / split cards.
#[derive(Debug, Clone, Deserialize)]
pub struct ScryfallCardFace {
    pub image_uris: Option<ScryfallImageUris>,
}

/// Minimal subset of a Scryfall `Card` JSON payload.
#[derive(Debug, Clone, Deserialize)]
pub struct ScryfallCard {
    pub name: Option<String>,
    pub set: Option<String>,
    pub collector_number: Option<String>,
    pub released_at: Option<String>,
    pub image_status: Option<String>,
    pub image_uris: Option<ScryfallImageUris>,
    pub card_faces: Option<Vec<ScryfallCardFace>>,
}

/// Minimal subset of a Scryfall `/cards/search` list payload.
#[derive(Debug, Clone, Deserialize)]
pub struct ScryfallSearchList {
    #[serde(default)]
    pub data: Vec<ScryfallCard>,
}

/// Extracts the best usable image URL (`image_uris.normal` or front face of DFCs)
/// from a Scryfall card object, skipping missing/placeholder scans.
pub fn extract_image_url(card: &ScryfallCard) -> Option<&str> {
    if matches!(
        card.image_status.as_deref(),
        Some("missing") | Some("placeholder")
    ) {
        return None;
    }
    if let Some(url) = card.image_uris.as_ref().and_then(ScryfallImageUris::best_url) {
        return Some(url);
    }
    card.card_faces
        .as_ref()
        .and_then(|faces| faces.first())
        .and_then(|face| face.image_uris.as_ref())
        .and_then(ScryfallImageUris::best_url)
}

/// Picks the first printing in release order that has a real card image.
pub fn select_first_available_image_url(list: &ScryfallSearchList) -> Option<&str> {
    list.data.iter().find_map(extract_image_url)
}

/// Detects XMage-style token names ending in `" Token"` (case-insensitive) and returns the base name.
pub fn strip_token_suffix(name: &str) -> Option<&str> {
    let trimmed = name.trim();
    if trimmed.len() <= 6 {
        return None;
    }
    let suffix_start = trimmed.len() - 6;
    if !trimmed.is_char_boundary(suffix_start) {
        return None;
    }
    if trimmed[suffix_start..].eq_ignore_ascii_case(" token") {
        let base = trimmed[..suffix_start].trim();
        if !base.is_empty() {
            return Some(base);
        }
    }
    None
}

/// Sanitizes an arbitrary string into a safe filesystem path segment (prevents traversal).
pub fn sanitize_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_underscore = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if ch == '-' {
            out.push('-');
            prev_underscore = false;
        } else if !prev_underscore && !out.is_empty() {
            out.push('_');
            prev_underscore = true;
        }
    }
    while out.ends_with('_') || out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "unknown".to_string()
    } else if out.len() > 96 {
        out[..96].to_string()
    } else {
        out
    }
}

/// Computes the deterministic relative cache key and full disk path for a card image request.
pub fn cache_path_for(
    cache_dir: &Path,
    name: Option<&str>,
    set: Option<&str>,
    collector: Option<&str>,
) -> (String, PathBuf) {
    let clean_name = name.map(str::trim).filter(|s| !s.is_empty());
    let clean_set = set.map(str::trim).filter(|s| !s.is_empty());
    let clean_collector = collector.map(str::trim).filter(|s| !s.is_empty());

    let (dir_seg, file_stem) = match (clean_set, clean_collector, clean_name) {
        (Some(s), Some(c), Some(n)) => (
            sanitize_segment(s),
            format!("{}_{}", sanitize_segment(c), sanitize_segment(n)),
        ),
        (Some(s), Some(c), None) => (sanitize_segment(s), sanitize_segment(c)),
        (Some(s), None, Some(n)) => (sanitize_segment(s), sanitize_segment(n)),
        (None, _, Some(n)) => ("_fallback".to_string(), sanitize_segment(n)),
        _ => ("_fallback".to_string(), "unknown".to_string()),
    };

    let key = format!("{dir_seg}/{file_stem}.jpg");
    let path = cache_dir.join(&dir_seg).join(format!("{file_stem}.jpg"));
    (key, path)
}

/// Async token-spacing rate limiter keeping Scryfall API metadata calls politely spaced.
pub struct RateLimiter {
    min_spacing: Duration,
    last_request: Mutex<Option<Instant>>,
}

impl RateLimiter {
    pub fn new(min_spacing: Duration) -> Self {
        Self {
            min_spacing,
            last_request: Mutex::new(None),
        }
    }

    pub async fn wait(&self) {
        if self.min_spacing.is_zero() {
            return;
        }
        let mut guard = self.last_request.lock().await;
        if let Some(prev) = *guard {
            let elapsed = prev.elapsed();
            if elapsed < self.min_spacing {
                tokio::time::sleep(self.min_spacing - elapsed).await;
            }
        }
        *guard = Some(Instant::now());
    }
}

/// Thread-safe on-disk Scryfall image cache with API-only rate limiting, bounded concurrency,
/// automatic retries on 429/5xx, and per-key in-flight deduplication.
pub struct ImageCache {
    cache_dir: PathBuf,
    api_base: String,
    client: reqwest::Client,
    limiter: RateLimiter,
    api_semaphore: Arc<Semaphore>,
    cdn_semaphore: Arc<Semaphore>,
    retry_base_delay: Duration,
    key_locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl ImageCache {
    /// Creates an `ImageCache` targeting the live Scryfall API with polite 100ms API spacing.
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self::with_options(
            cache_dir,
            SCRYFALL_API_BASE.to_string(),
            DEFAULT_MIN_REQUEST_SPACING,
            DEFAULT_RETRY_BASE_DELAY,
        )
    }

    /// Creates an `ImageCache` with a custom API base URL and rate-limit spacing (used in tests).
    pub fn with_api_base(
        cache_dir: impl Into<PathBuf>,
        api_base: impl Into<String>,
        min_spacing: Duration,
    ) -> Self {
        Self::with_options(cache_dir, api_base, min_spacing, Duration::from_millis(5))
    }

    /// Creates an `ImageCache` with explicit API base URL, rate-limit spacing, and retry backoff base.
    pub fn with_options(
        cache_dir: impl Into<PathBuf>,
        api_base: impl Into<String>,
        min_spacing: Duration,
        retry_base_delay: Duration,
    ) -> Self {
        let mut headers = HeaderMap::new();
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static("XMageRust/0.1.0 (+https://github.com/magefree/mage)"),
        );
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/json;q=0.9,*/*;q=0.8"),
        );

        let client = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(Duration::from_secs(30))
            .build()
            .expect("failed to build reqwest client");

        Self {
            cache_dir: cache_dir.into(),
            api_base: api_base.into().trim_end_matches('/').to_string(),
            client,
            limiter: RateLimiter::new(min_spacing),
            api_semaphore: Arc::new(Semaphore::new(DEFAULT_API_CONCURRENCY)),
            cdn_semaphore: Arc::new(Semaphore::new(DEFAULT_CDN_CONCURRENCY)),
            retry_base_delay,
            key_locks: Mutex::new(HashMap::new()),
        }
    }

    /// Returns JPEG bytes for the requested card, loading from disk cache or fetching from
    /// Scryfall with automatic fallback to the earliest available printing (or token/fuzzy match).
    pub async fn get_or_fetch(&self, query: &CardImageQuery) -> Result<Vec<u8>, ImageError> {
        let name = query
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let set = query
            .set
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let collector = query
            .collector
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        if name.is_none() && (set.is_none() || collector.is_none()) {
            return Err(ImageError::InvalidRequest);
        }

        let (cache_key, disk_path) = cache_path_for(&self.cache_dir, name, set, collector);

        // 1. Fast path: already cached on disk.
        if let Ok(bytes) = tokio::fs::read(&disk_path).await {
            if !bytes.is_empty() {
                return Ok(bytes);
            }
        }

        // 2. Deduplicate simultaneous downloads for the same card key.
        let key_lock = {
            let mut map = self.key_locks.lock().await;
            map.entry(cache_key.clone())
                .or_insert_with(|| Arc::new(Mutex::new(())))
                .clone()
        };
        let _in_flight_guard = key_lock.lock().await;

        // Re-check disk cache after acquiring per-key lock.
        if let Ok(bytes) = tokio::fs::read(&disk_path).await {
            if !bytes.is_empty() {
                return Ok(bytes);
            }
        }

        // 3. Resolve best image URL (exact printing -> earliest available printing -> named exact -> fuzzy / token).
        let image_url = self.resolve_image_url(name, set, collector).await?;

        // 4. Download image bytes from CDN (unthrottled by API limiter) and persist atomically.
        let bytes = self.download_bytes(&image_url).await?;
        if let Err(err) = self.write_atomic(&disk_path, &bytes).await {
            warn!(path = %disk_path.display(), error = %err, "Failed to persist card image cache");
        }

        Ok(bytes)
    }

    async fn resolve_image_url(
        &self,
        name: Option<&str>,
        set: Option<&str>,
        collector: Option<&str>,
    ) -> Result<String, ImageError> {
        let mut discovered_name: Option<String> = name.map(str::to_owned);

        // XMage Token shortcut: e.g. "Construct Token", "Treasure Token".
        if let Some(base_token_name) = name.and_then(strip_token_suffix) {
            if let Some(url) = self.resolve_token_image_url(base_token_name, set, collector).await? {
                return Ok(url);
            }
        }

        // Step (a): Try exact requested printing first when `set` is provided.
        if let Some(set_code) = set {
            let set_lower = set_code.to_ascii_lowercase();
            let specific = if let Some(col) = collector {
                let url = format!(
                    "{}/cards/{}/{}",
                    self.api_base,
                    set_lower,
                    col.to_ascii_lowercase()
                );
                self.fetch_scryfall_card(&url, &[]).await
            } else if let Some(card_name) = name {
                let url = format!("{}/cards/named", self.api_base);
                self.fetch_scryfall_card(&url, &[("exact", card_name), ("set", &set_lower)])
                    .await
            } else {
                Ok(None)
            };

            match specific {
                Ok(Some(card)) => {
                    if discovered_name.is_none() {
                        discovered_name = card.name.clone();
                    }
                    if let Some(img_url) = extract_image_url(&card) {
                        debug!(set = %set_lower, "Resolved requested printing image from Scryfall");
                        return Ok(img_url.to_string());
                    }
                    debug!(
                        set = %set_lower,
                        "Requested printing had no usable image; falling back to first available version"
                    );
                }
                Ok(None) => {
                    debug!(
                        set = %set_lower,
                        "Requested printing not found on Scryfall; falling back to first available version"
                    );
                }
                Err(err) => {
                    warn!(error = %err, "Requested printing lookup errored; attempting fallback");
                }
            }
        }

        // Step (b): Fall back to the FIRST AVAILABLE VERSION (earliest release date with an image).
        let Some(card_name) = discovered_name.as_deref() else {
            return Err(ImageError::NotFound);
        };

        let search_url = format!("{}/cards/search", self.api_base);
        let exact_query = format!("!\"{card_name}\"");
        if let Ok(Some(list)) = self
            .fetch_scryfall_search(
                &search_url,
                &[
                    ("q", exact_query.as_str()),
                    ("unique", "prints"),
                    ("order", "released"),
                    ("dir", "asc"),
                ],
            )
            .await
        {
            if let Some(url) = select_first_available_image_url(&list) {
                debug!(card = %card_name, "Resolved first available printing image via Scryfall search");
                return Ok(url.to_string());
            }
        }

        // Step (c): Exact `/cards/named?exact={name}` fallback.
        let named_url = format!("{}/cards/named", self.api_base);
        if let Some(card) = self
            .fetch_scryfall_card(&named_url, &[("exact", card_name)])
            .await?
        {
            if let Some(url) = extract_image_url(&card) {
                debug!(card = %card_name, "Resolved card image via Scryfall /cards/named exact fallback");
                return Ok(url.to_string());
            }
        }

        // Step (d): Fuzzy `/cards/named?fuzzy={name}` fallback (handles accents, split names, punctuation).
        if let Some(card) = self
            .fetch_scryfall_card(&named_url, &[("fuzzy", card_name)])
            .await?
        {
            if let Some(url) = extract_image_url(&card) {
                debug!(card = %card_name, "Resolved card image via Scryfall /cards/named fuzzy fallback");
                return Ok(url.to_string());
            }
        }

        Err(ImageError::NotFound)
    }

    async fn resolve_token_image_url(
        &self,
        base_name: &str,
        set: Option<&str>,
        collector: Option<&str>,
    ) -> Result<Option<String>, ImageError> {
        // If explicit set + collector were passed for the token, try that printing first.
        if let (Some(s), Some(c)) = (set, collector) {
            let url = format!(
                "{}/cards/{}/{}",
                self.api_base,
                s.to_ascii_lowercase(),
                c.to_ascii_lowercase()
            );
            if let Ok(Some(card)) = self.fetch_scryfall_card(&url, &[]).await {
                if let Some(img_url) = extract_image_url(&card) {
                    return Ok(Some(img_url.to_string()));
                }
            }
        }

        let search_url = format!("{}/cards/search", self.api_base);
        let exact_token_q = format!("!\"{base_name}\" t:token");
        if let Ok(Some(list)) = self
            .fetch_scryfall_search(
                &search_url,
                &[
                    ("q", exact_token_q.as_str()),
                    ("unique", "prints"),
                    ("order", "released"),
                    ("dir", "asc"),
                ],
            )
            .await
        {
            if let Some(url) = select_first_available_image_url(&list) {
                debug!(token = %base_name, "Resolved token image via Scryfall exact token search");
                return Ok(Some(url.to_string()));
            }
        }

        // Broader token search fallback (e.g. "Human Soldier Token" or partial token names)
        let loose_token_q = format!("{base_name} t:token");
        if let Ok(Some(list)) = self
            .fetch_scryfall_search(
                &search_url,
                &[
                    ("q", loose_token_q.as_str()),
                    ("unique", "prints"),
                    ("order", "released"),
                    ("dir", "asc"),
                ],
            )
            .await
        {
            if let Some(url) = select_first_available_image_url(&list) {
                debug!(token = %base_name, "Resolved token image via Scryfall loose token search");
                return Ok(Some(url.to_string()));
            }
        }

        Ok(None)
    }

    async fn send_with_retry<F>(&self, is_api_call: bool, make_req: F) -> Result<reqwest::Response, ImageError>
    where
        F: Fn(&reqwest::Client) -> reqwest::RequestBuilder,
    {
        let mut last_err = String::new();

        for attempt in 0..=MAX_RETRIES {
            let resp_result = if is_api_call {
                let _permit = self
                    .api_semaphore
                    .acquire()
                    .await
                    .map_err(|e| ImageError::Upstream(e.to_string()))?;
                self.limiter.wait().await;
                make_req(&self.client).send().await
            } else {
                // Scryfall CDN (`cards.scryfall.io`) is unthrottled; only bound socket concurrency.
                let _permit = self
                    .cdn_semaphore
                    .acquire()
                    .await
                    .map_err(|e| ImageError::Upstream(e.to_string()))?;
                make_req(&self.client).send().await
            };

            match resp_result {
                Ok(resp) => {
                    let status = resp.status();
                    if status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
                        let retry_after = parse_retry_after(&resp);
                        last_err = format!("HTTP {status}");
                        if attempt < MAX_RETRIES {
                            let delay = retry_after.unwrap_or_else(|| self.backoff_for(attempt));
                            debug!(
                                attempt = attempt + 1,
                                %status,
                                delay_ms = delay.as_millis() as u64,
                                "Retrying transient Scryfall response"
                            );
                            tokio::time::sleep(delay).await;
                            continue;
                        }
                        return Err(ImageError::Upstream(format!(
                            "Scryfall returned {status} after {} attempts",
                            MAX_RETRIES + 1
                        )));
                    }
                    return Ok(resp);
                }
                Err(err) => {
                    last_err = err.to_string();
                    if attempt < MAX_RETRIES && is_retryable_reqwest_error(&err) {
                        let delay = self.backoff_for(attempt);
                        debug!(
                            attempt = attempt + 1,
                            error = %err,
                            delay_ms = delay.as_millis() as u64,
                            "Retrying transient network error"
                        );
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    return Err(ImageError::Upstream(last_err));
                }
            }
        }

        Err(ImageError::Upstream(last_err))
    }

    fn backoff_for(&self, attempt: usize) -> Duration {
        let mult = RETRY_MULTIPLIERS
            .get(attempt)
            .copied()
            .unwrap_or(*RETRY_MULTIPLIERS.last().unwrap());
        self.retry_base_delay.saturating_mul(mult)
    }

    async fn fetch_scryfall_card(
        &self,
        url: &str,
        params: &[(&str, &str)],
    ) -> Result<Option<ScryfallCard>, ImageError> {
        let resp = self
            .send_with_retry(true, |client| client.get(url).query(params))
            .await?;

        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(ImageError::Upstream(format!(
                "Scryfall returned status {} for {url}",
                resp.status()
            )));
        }
        let card = resp
            .json::<ScryfallCard>()
            .await
            .map_err(|e| ImageError::Upstream(e.to_string()))?;
        Ok(Some(card))
    }

    async fn fetch_scryfall_search(
        &self,
        url: &str,
        params: &[(&str, &str)],
    ) -> Result<Option<ScryfallSearchList>, ImageError> {
        let resp = self
            .send_with_retry(true, |client| client.get(url).query(params))
            .await?;

        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(ImageError::Upstream(format!(
                "Scryfall search returned status {}",
                resp.status()
            )));
        }
        let list = resp
            .json::<ScryfallSearchList>()
            .await
            .map_err(|e| ImageError::Upstream(e.to_string()))?;
        Ok(Some(list))
    }

    async fn download_bytes(&self, image_url: &str) -> Result<Vec<u8>, ImageError> {
        let resp = self
            .send_with_retry(false, |client| {
                client
                    .get(image_url)
                    .header(ACCEPT, HeaderValue::from_static("image/jpeg,image/*,*/*;q=0.8"))
            })
            .await?;

        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(ImageError::NotFound);
        }
        if !resp.status().is_success() {
            return Err(ImageError::Upstream(format!(
                "Image download returned status {}",
                resp.status()
            )));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| ImageError::Upstream(e.to_string()))?;
        if bytes.is_empty() {
            return Err(ImageError::NotFound);
        }
        Ok(bytes.to_vec())
    }

    async fn write_atomic(&self, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        let tmp_name = format!(
            ".{}.{}.tmp",
            path.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("card"),
            Uuid::new_v4()
        );
        let tmp_path = path.with_file_name(tmp_name);
        tokio::fs::write(&tmp_path, bytes).await?;
        match tokio::fs::rename(&tmp_path, path).await {
            Ok(()) => Ok(()),
            Err(_) => {
                // On Windows, rename fails if target already exists; replace cleanly.
                let _ = tokio::fs::remove_file(path).await;
                let res = tokio::fs::rename(&tmp_path, path).await;
                if res.is_err() {
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                }
                res
            }
        }
    }
}

fn parse_retry_after(resp: &reqwest::Response) -> Option<Duration> {
    let raw = resp.headers().get(RETRY_AFTER)?.to_str().ok()?.trim();
    let secs = raw.parse::<u64>().ok()?;
    Some(Duration::from_secs(secs.min(5)))
}

fn is_retryable_reqwest_error(err: &reqwest::Error) -> bool {
    err.is_timeout() || err.is_connect() || err.is_request() || err.is_body()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_cache_paths_and_prevents_traversal() {
        let base = Path::new("data/images");
        let (key, path) = cache_path_for(
            base,
            Some("Fire // Ice"),
            Some("../M11"),
            Some("149/a"),
        );
        assert_eq!(key, "m11/149_a_fire_ice.jpg");
        assert_eq!(path, base.join("m11").join("149_a_fire_ice.jpg"));

        let (fb_key, fb_path) = cache_path_for(base, Some("Lightning Bolt"), None, None);
        assert_eq!(fb_key, "_fallback/lightning_bolt.jpg");
        assert_eq!(fb_path, base.join("_fallback").join("lightning_bolt.jpg"));
    }

    #[test]
    fn detects_and_strips_token_suffix() {
        assert_eq!(strip_token_suffix("Construct Token"), Some("Construct"));
        assert_eq!(strip_token_suffix("Treasure token"), Some("Treasure"));
        assert_eq!(strip_token_suffix("  Human Soldier Token  "), Some("Human Soldier"));
        assert_eq!(strip_token_suffix("Token"), None);
        assert_eq!(strip_token_suffix("Lightning Bolt"), None);
    }

    #[test]
    fn extracts_normal_and_dfc_image_urls_and_skips_missing() {
        let normal_json = r#"{
            "name": "Lightning Bolt",
            "image_status": "highres_scan",
            "image_uris": { "normal": "https://cards.scryfall.io/normal/bolt.jpg" }
        }"#;
        let card: ScryfallCard = serde_json::from_str(normal_json).unwrap();
        assert_eq!(
            extract_image_url(&card),
            Some("https://cards.scryfall.io/normal/bolt.jpg")
        );

        let dfc_json = r#"{
            "name": "Delver of Secrets // Insectile Aberration",
            "image_status": "highres_scan",
            "card_faces": [
                { "image_uris": { "normal": "https://cards.scryfall.io/normal/delver_front.jpg" } },
                { "image_uris": { "normal": "https://cards.scryfall.io/normal/delver_back.jpg" } }
            ]
        }"#;
        let dfc: ScryfallCard = serde_json::from_str(dfc_json).unwrap();
        assert_eq!(
            extract_image_url(&dfc),
            Some("https://cards.scryfall.io/normal/delver_front.jpg")
        );

        let missing_json = r#"{
            "name": "Future Promo",
            "image_status": "placeholder",
            "image_uris": { "normal": "https://cards.scryfall.io/placeholder.jpg" }
        }"#;
        let missing: ScryfallCard = serde_json::from_str(missing_json).unwrap();
        assert_eq!(extract_image_url(&missing), None);
    }

    #[test]
    fn selects_earliest_available_printing_from_search_list() {
        let search_json = r#"{
            "data": [
                {
                    "name": "Lightning Bolt",
                    "set": "fake1",
                    "released_at": "1993-08-01",
                    "image_status": "missing"
                },
                {
                    "name": "Lightning Bolt",
                    "set": "fake2",
                    "released_at": "1993-08-02",
                    "image_status": "placeholder",
                    "image_uris": { "normal": "https://example.invalid/placeholder.jpg" }
                },
                {
                    "name": "Lightning Bolt",
                    "set": "lea",
                    "released_at": "1993-08-05",
                    "image_status": "highres_scan",
                    "image_uris": { "normal": "https://cards.scryfall.io/normal/lea_bolt.jpg" }
                },
                {
                    "name": "Lightning Bolt",
                    "set": "m11",
                    "released_at": "2010-07-16",
                    "image_status": "highres_scan",
                    "image_uris": { "normal": "https://cards.scryfall.io/normal/m11_bolt.jpg" }
                }
            ]
        }"#;
        let list: ScryfallSearchList = serde_json::from_str(search_json).unwrap();
        assert_eq!(
            select_first_available_image_url(&list),
            Some("https://cards.scryfall.io/normal/lea_bolt.jpg")
        );
    }

    #[tokio::test]
    async fn rate_limiter_enforces_minimum_spacing() {
        let limiter = RateLimiter::new(Duration::from_millis(25));
        let start = Instant::now();
        limiter.wait().await;
        limiter.wait().await;
        limiter.wait().await;
        assert!(
            start.elapsed() >= Duration::from_millis(45),
            "expected >= 45ms elapsed, got {:?}",
            start.elapsed()
        );
    }
}
