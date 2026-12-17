use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use reqwest::{Client, header::HeaderValue};
use serde::{Deserialize, Serialize};

/// The Supabase Storage bucket that holds student images.
const BUCKET: &str = "student-images";

/// The prefix of a public Supabase Storage URL for the student images bucket.
const PUBLIC_URL_PREFIX: &str = "/storage/v1/object/public/student-images/";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SignRequest {
    expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct SignedUrl {
    #[serde(rename = "signedURL")]
    signed_url: String,
}

struct CachedUrl {
    url: String,
    expires_at: Instant,
}

/// Signs (and caches) presigned URLs for objects in the student images bucket.
pub struct StorageSigner {
    client: Client,
    supabase_uri: String,
    supabase_secret_key: String,
    ttl: Duration,
    cache: Mutex<HashMap<String, CachedUrl>>,
}

impl StorageSigner {
    #[must_use]
    pub fn new(supabase_uri: String, supabase_secret_key: String, ttl: Duration) -> Self {
        Self {
            client: Client::new(),
            supabase_uri,
            supabase_secret_key,
            ttl,
            cache: Mutex::new(HashMap::new()),
        }
    }

    /// Converts a stored `people.profile` value into a presigned URL.
    ///
    /// Handles three value formats:
    /// - a bare object path, e.g. `2026/57746/57746.jpg`;
    /// - a public Supabase Storage URL, e.g.
    ///   `https://<ref>.supabase.co/storage/v1/object/public/student-images/2026/57746/57746.jpg`
    ///   (the format currently stored in `people.profile`), from which the
    ///   object path is extracted; and 
    /// - an external URL (e.g. a Google avatar), which is returned unchanged.
    ///
    /// On signing failure, `None` is returned so callers can fall back to a placeholder. 
    pub async fn sign_profile(&self, raw: Option<&str>) -> Option<String> {
        let raw = raw?.trim();
        if raw.is_empty() {
            return None;
        }

        let path = if let Some(idx) = raw.find(PUBLIC_URL_PREFIX) {
            &raw[idx + PUBLIC_URL_PREFIX.len()..]
        } else if raw.starts_with("http://") || raw.starts_with("https://") {
            // External URL (e.g. Google avatar), leave as-is.
            return Some(raw.to_string());
        } else {
            raw
        };

        let path = path.split('?').next().unwrap_or(path);
        self.sign_path(path).await
    }

    async fn sign_path(&self, path: &str) -> Option<String> {
        if let Some(url) = self.cached(path) {
            return Some(url);
        }

        let key_value = HeaderValue::from_str(&self.supabase_secret_key).ok()?;

        let response = match self
            .client
            .post(format!(
                "{}/storage/v1/object/sign/{BUCKET}/{path}",
                self.supabase_uri
            ))
            .json(&SignRequest {
                expires_in: self.ttl.as_secs(),
            })
            .header("apikey", key_value)
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                tracing::error!("StorageSigner: request error for {path}: {error}");
                return None;
            }
        };

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            tracing::error!("StorageSigner: failed to sign {path}: {status} {body}");
            return None;
        }

        let signed = match response.json::<SignedUrl>().await {
            Ok(signed) => signed,
            Err(error) => {
                tracing::error!("StorageSigner: invalid response for {path}: {error}");
                return None;
            }
        };

        let url = format!("{}/storage/v1{}", self.supabase_uri, signed.signed_url);

        // Cache for slightly less than the URL's lifetime to avoid serving a
        // URL that is about to expire.
        let cache_ttl = self.ttl.saturating_sub(Duration::from_secs(60));
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(
                path.to_string(),
                CachedUrl {
                    url: url.clone(),
                    expires_at: Instant::now() + cache_ttl,
                },
            );
        }

        Some(url)
    }

    fn cached(&self, path: &str) -> Option<String> {
        let cache = self.cache.lock().ok()?;
        let entry = cache.get(path)?;

        (entry.expires_at > Instant::now()).then(|| entry.url.clone())
    }
}
