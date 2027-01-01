//! Editorial SVG-to-WebP and optional AI cover image generator (`1200x675`).

use std::{collections::HashMap, fmt::Write as _};

use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::store::{ContentStore, StoreError, UploadedImage};

#[derive(Clone)]
pub struct ImageGenClient {
    api_key: Option<String>,
    api_base: String,
    model: String,
    http: reqwest::Client,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateCoverRequest {
    pub title: String,
    pub subtitle: Option<String>,
    pub theme: Option<String>,
    pub provider: Option<String>,
    pub filename: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratedCoverImage {
    pub url: String,
    pub preview_url: String,
    pub width: u32,
    pub height: u32,
    pub provider: String,
    pub alt: String,
}

impl ImageGenClient {
    #[must_use]
    pub fn new(
        api_key: Option<String>,
        api_base: impl Into<String>,
        model: impl Into<String>,
    ) -> Self {
        Self {
            api_key: api_key
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            api_base: api_base.into().trim().trim_end_matches('/').to_string(),
            model: model.into().trim().to_string(),
            http: reqwest::Client::new(),
        }
    }

    #[must_use]
    pub fn from_env_map(vars: &HashMap<String, String>) -> Self {
        let key = vars
            .get("IMAGE_API_KEY")
            .or_else(|| vars.get("OPENAI_API_KEY"))
            .cloned();
        let base = vars
            .get("IMAGE_API_BASE")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "https://api.openai.com".to_string());
        let model = vars
            .get("IMAGE_API_MODEL")
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "gpt-image-1".to_string());
        Self::new(key, base, model)
    }

    #[must_use]
    pub fn from_process_env() -> Self {
        let vars: HashMap<String, String> = std::env::vars().collect();
        Self::from_env_map(&vars)
    }

    #[must_use]
    pub fn ai_configured(&self) -> bool {
        self.api_key.is_some()
    }

    /// Generate a `1200x675` WebP cover image via configured AI API or the built-in GANT Editorial generator.
    pub async fn generate_cover(
        &self,
        store: &ContentStore,
        req: &GenerateCoverRequest,
    ) -> Result<GeneratedCoverImage, StoreError> {
        let title_clean = req.title.trim();
        if title_clean.is_empty() {
            return Err(StoreError::bad_request(
                "Укажите заголовок для генерации обложки.",
            ));
        }

        let subtitle_clean = req
            .subtitle
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let theme = normalize_theme(req.theme.as_deref());
        let mode = resolve_provider(self.api_key.is_some(), req.provider.as_deref())?;
        let hint = req
            .filename
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(title_clean);

        let uploaded: UploadedImage = match mode {
            "ai" => {
                let bytes = self
                    .generate_ai_png(title_clean, subtitle_clean, theme)
                    .await?;
                store.save_image_bytes(&bytes, "png", Some(hint)).await?
            }
            _ => {
                let svg = render_editorial_cover_svg(title_clean, subtitle_clean, theme);
                store.save_svg_cover(&svg, Some(hint)).await?
            }
        };

        Ok(GeneratedCoverImage {
            url: uploaded.url,
            preview_url: uploaded.preview_url,
            width: uploaded.width,
            height: uploaded.height,
            provider: mode.to_string(),
            alt: build_alt_text(title_clean),
        })
    }

    async fn generate_ai_png(
        &self,
        title: &str,
        subtitle: Option<&str>,
        theme: &str,
    ) -> Result<Vec<u8>, StoreError> {
        let api_key = self.api_key.as_deref().unwrap_or("");
        let endpoint = format!("{}/v1/images/generations", self.api_base);
        let resp = self
            .http
            .post(endpoint)
            .bearer_auth(api_key)
            .timeout(std::time::Duration::from_secs(60))
            .json(&serde_json::json!({
                "model": self.model,
                "prompt": build_ai_prompt(title, subtitle, theme),
                "size": "1536x1024",
                "response_format": "b64_json",
                "n": 1
            }))
            .send()
            .await
            .map_err(|e| StoreError::bad_request(format!("AI image request failed: {e}")))?;

        let status = resp.status();
        let body_text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(StoreError::bad_request(format!(
                "AI image API returned HTTP {}: {}",
                status.as_u16(),
                body_text.chars().take(180).collect::<String>()
            )));
        }
        let parsed: serde_json::Value = serde_json::from_str(&body_text)
            .map_err(|_| StoreError::bad_request("AI image API returned invalid JSON"))?;
        let b64 = parsed["data"][0]["b64_json"]
            .as_str()
            .ok_or_else(|| StoreError::bad_request("AI image response missing b64_json payload"))?;
        STANDARD
            .decode(b64)
            .map_err(|_| StoreError::bad_request("AI image response contained invalid base64"))
    }
}

fn normalize_theme(raw: Option<&str>) -> &'static str {
    match raw.unwrap_or("").trim().to_ascii_lowercase().as_str() {
        "editorial" => "editorial",
        "security" => "security",
        "ai" => "ai",
        _ => "navy",
    }
}

fn resolve_provider(has_key: bool, requested: Option<&str>) -> Result<&'static str, StoreError> {
    match requested
        .unwrap_or("auto")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "editorial" => Ok("editorial"),
        "ai" if has_key => Ok("ai"),
        "ai" => Err(StoreError::bad_request(
            "AI-генерация не настроена: задайте IMAGE_API_KEY или OPENAI_API_KEY.",
        )),
        "" | "auto" if has_key => Ok("ai"),
        "" | "auto" => Ok("editorial"),
        _ => Err(StoreError::bad_request(
            "Неизвестный режим генерации; используйте auto, editorial или ai.",
        )),
    }
}

fn build_alt_text(title: &str) -> String {
    let prefix = "Иллюстрация GANT Club: ";
    let mut out = String::from(prefix);
    for ch in title.chars().take(130) {
        out.push(ch);
    }
    out
}

fn build_ai_prompt(title: &str, subtitle: Option<&str>, theme: &str) -> String {
    let mood = match theme {
        "editorial" => "warm cream editorial paper (#fcf6ea) and charcoal typography salon atmosphere",
        "security" => "architectural cybersecurity blueprint shields with cobalt rays on deep navy",
        "ai" => "modern engineering neural topology diagrams on midnight navy and warm paper",
        _ => "Tallinn evening intellectual salon, deep midnight navy, warm brass light and editorial paper",
    };
    let extra = subtitle.unwrap_or("");
    format!(
        "Editorial 16:9 cover illustration without any text, letters, logos, or watermarks. Style: {mood}. Topic inspiration: {title}. {extra}"
    )
}

fn escape_svg_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn wrap_lines(input: &str, max_chars: usize, max_lines: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in input.split_whitespace() {
        let cur_len = current.chars().count();
        let word_len = word.chars().count();
        if !current.is_empty() && cur_len + 1 + word_len > max_chars {
            lines.push(current);
            if lines.len() == max_lines {
                return lines;
            }
            current = word.chars().take(max_chars).collect();
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            for ch in word.chars().take(max_chars - current.chars().count()) {
                current.push(ch);
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

struct ThemePalette {
    bg: &'static str,
    panel: &'static str,
    accent: &'static str,
    highlight: &'static str,
    ink: &'static str,
    muted: &'static str,
    badge: &'static str,
}

fn theme_palette(theme: &str) -> ThemePalette {
    match theme {
        "editorial" => ThemePalette {
            bg: "#f8f7f2",
            panel: "#efeee8",
            accent: "#2247e7",
            highlight: "#1735c5",
            ink: "#181c24",
            muted: "#555968",
            badge: "GANT CLUB · EDITORIAL EDITION",
        },
        "security" => ThemePalette {
            bg: "#071122",
            panel: "#112240",
            accent: "#2247e7",
            highlight: "#f7ec9e",
            ink: "#fcf6ea",
            muted: "#c8d2e3",
            badge: "GANT CLUB · SECURITY & CVE",
        },
        "ai" => ThemePalette {
            bg: "#0b132b",
            panel: "#1c2541",
            accent: "#3a86ff",
            highlight: "#f7ec9e",
            ink: "#fcf6ea",
            muted: "#cad4e6",
            badge: "GANT CLUB · AI & SYSTEMS",
        },
        _ => ThemePalette {
            bg: "#071122",
            panel: "#101e36",
            accent: "#2247e7",
            highlight: "#f7ec9e",
            ink: "#fcf6ea",
            muted: "#cbd5e1",
            badge: "GANT DISCUSSION CLUB · TALLINN",
        },
    }
}

/// Render a deterministic `1200x675` GANT Club Editorial SVG cover.
#[must_use]
pub fn render_editorial_cover_svg(title: &str, subtitle: Option<&str>, theme: &str) -> String {
    let p = theme_palette(theme);
    let digest = Sha256::digest(title.as_bytes());
    let cx = 860 + u32::from(digest[0] % 160);
    let cy = 120 + u32::from(digest[1] % 140);
    let rx = 740 + u32::from(digest[2] % 120);

    let title_lines = wrap_lines(title, 26, 3);
    let sub_lines = subtitle.map(|s| wrap_lines(s, 48, 2)).unwrap_or_default();

    let mut title_svg = String::new();
    for (idx, line) in title_lines.iter().enumerate() {
        let y = 250 + idx * 72;
        let escaped = escape_svg_text(line);
        let _ = writeln!(
            title_svg,
            "  <text x=\"92\" y=\"{y}\" fill=\"{}\" font-family=\"DejaVu Serif, Georgia, serif\" font-size=\"54\" font-weight=\"700\">{escaped}</text>",
            p.ink
        );
    }

    let sub_start = 270 + title_lines.len() * 72;
    let mut sub_svg = String::new();
    for (idx, line) in sub_lines.iter().enumerate() {
        let y = sub_start + idx * 38;
        let escaped = escape_svg_text(line);
        let _ = writeln!(
            sub_svg,
            "  <text x=\"92\" y=\"{y}\" fill=\"{}\" font-family=\"DejaVu Sans, sans-serif\" font-size=\"26\" font-weight=\"400\">{escaped}</text>",
            p.muted
        );
    }

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1200\" height=\"675\" viewBox=\"0 0 1200 675\">\n\
  <rect width=\"1200\" height=\"675\" fill=\"{bg}\"/>\n\
  <rect x=\"42\" y=\"42\" width=\"1116\" height=\"591\" rx=\"28\" fill=\"{panel}\" stroke=\"{accent}\" stroke-opacity=\"0.35\" stroke-width=\"2\"/>\n\
  <circle cx=\"{cx}\" cy=\"{cy}\" r=\"175\" fill=\"{accent}\" fill-opacity=\"0.22\"/>\n\
  <circle cx=\"{cx}\" cy=\"{cy}\" r=\"105\" fill=\"{highlight}\" fill-opacity=\"0.14\"/>\n\
  <rect x=\"{rx}\" y=\"380\" width=\"330\" height=\"180\" rx=\"18\" fill=\"none\" stroke=\"{highlight}\" stroke-opacity=\"0.35\" stroke-width=\"2\"/>\n\
  <line x1=\"92\" y1=\"146\" x2=\"1108\" y2=\"146\" stroke=\"{highlight}\" stroke-opacity=\"0.28\" stroke-width=\"2\"/>\n\
  <text x=\"92\" y=\"120\" fill=\"{highlight}\" font-family=\"DejaVu Sans, sans-serif\" font-size=\"22\" font-weight=\"700\" letter-spacing=\"2\">{badge}</text>\n\
{title_svg}{sub_svg}\n\
  <text x=\"92\" y=\"594\" fill=\"{highlight}\" font-family=\"DejaVu Sans, sans-serif\" font-size=\"20\" font-weight=\"700\">gantclub.ee · Таллинн</text>\n\
</svg>\n",
        bg = p.bg,
        panel = p.panel,
        accent = p.accent,
        highlight = p.highlight,
        badge = escape_svg_text(p.badge),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_schema;
    use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
    use wiremock::{
        matchers::{method, path},
        Mock, MockServer, ResponseTemplate,
    };

    const TINY_PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

    async fn test_store() -> (ContentStore, tempfile::TempDir) {
        let db_url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL must be set");
        let options = db_url
            .parse::<PgConnectOptions>()
            .unwrap()
            .statement_cache_capacity(0)
            .options([("search_path", "pg_temp")]);
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        init_schema(&pool).await.unwrap();
        let dir = tempfile::tempdir().unwrap();
        let store = ContentStore::new(
            pool,
            dir.path().to_path_buf(),
            dir.path().join("static/images/events"),
        );
        (store, dir)
    }

    #[test]
    fn env_loader_helpers_and_svg_escaping_cover_all_themes_and_lines() {
        let empty = ImageGenClient::from_env_map(&HashMap::new());
        assert!(!empty.ai_configured());
        assert_eq!(empty.api_base, "https://api.openai.com");
        assert_eq!(empty.model, "gpt-image-1");

        let mut custom = HashMap::new();
        custom.insert("OPENAI_API_KEY".into(), "  sk-test  ".into());
        custom.insert("IMAGE_API_BASE".into(), "https://img.example.org/".into());
        custom.insert("IMAGE_API_MODEL".into(), "custom-img".into());
        let client = ImageGenClient::from_env_map(&custom);
        assert!(client.ai_configured());
        assert_eq!(client.api_base, "https://img.example.org");
        assert_eq!(client.model, "custom-img");

        let proc_client = ImageGenClient::from_process_env();
        let _ = proc_client.ai_configured();

        assert_eq!(
            resolve_provider(false, Some("editorial")).unwrap(),
            "editorial"
        );
        assert_eq!(resolve_provider(true, Some("auto")).unwrap(), "ai");
        assert_eq!(resolve_provider(false, None).unwrap(), "editorial");
        assert!(resolve_provider(false, Some("ai")).is_err());
        assert!(resolve_provider(true, Some("bogus")).is_err());
        assert!(wrap_lines("   ", 26, 3).is_empty());
        assert_eq!(normalize_theme(None), "navy");

        for theme in ["editorial", "security", "ai", "navy"] {
            assert_eq!(normalize_theme(Some(theme)), theme);
            let svg = render_editorial_cover_svg(
                "Очень длинный заголовок о безопасности & <защите> \"данных\" и 'архитектуре' систем в Таллинне сейчас",
                Some("Подробный подзаголовок с описанием секций и формальной проверки"),
                theme,
            );
            assert!(svg.contains("width=\"1200\""));
            assert!(svg.contains("&amp; &lt;защите&gt;"));
            assert!(svg.contains("&quot;данных&quot;"));
            assert!(svg.contains("&#39;архитектуре&#39;"));
            assert!(!build_ai_prompt("Title", Some("Sub"), theme).is_empty());
        }
    }

    #[tokio::test]
    async fn generate_cover_covers_editorial_ai_and_error_paths() {
        let (store, _dir) = test_store().await;
        let editorial_client = ImageGenClient::new(None, "http://127.0.0.1:9", "gpt-image-1");

        // Empty title & unconfigured AI error
        assert_eq!(
            editorial_client
                .generate_cover(
                    &store,
                    &GenerateCoverRequest {
                        title: "   ".into(),
                        subtitle: None,
                        theme: None,
                        provider: None,
                        filename: None,
                    }
                )
                .await
                .unwrap_err()
                .status_code(),
            400
        );
        assert_eq!(
            editorial_client
                .generate_cover(
                    &store,
                    &GenerateCoverRequest {
                        title: "Test".into(),
                        subtitle: None,
                        theme: None,
                        provider: Some("ai".into()),
                        filename: None,
                    }
                )
                .await
                .unwrap_err()
                .status_code(),
            400
        );

        // Editorial SVG -> real 1200x675 WebP conversion
        let res = editorial_client
            .generate_cover(
                &store,
                &GenerateCoverRequest {
                    title: "ИИ и будущее инженерии".into(),
                    subtitle: Some("Дискуссия в Таллинне".into()),
                    theme: Some("security".into()),
                    provider: Some("editorial".into()),
                    filename: Some("ai-future".into()),
                },
            )
            .await
            .unwrap();
        assert_eq!(res.width, 1200);
        assert_eq!(res.height, 675);
        assert_eq!(res.provider, "editorial");
        assert!(res.url.ends_with(".webp"));

        // AI mock server paths: HTTP error, bad JSON, missing b64, bad b64, connection refused, and success
        let server = MockServer::start().await;
        let ai_client = ImageGenClient::new(Some("sk-live".into()), server.uri(), "gpt-image-1");

        Mock::given(method("POST"))
            .and(path("/v1/images/generations"))
            .respond_with(ResponseTemplate::new(502).set_body_string("upstream error"))
            .mount(&server)
            .await;
        assert!(ai_client
            .generate_cover(
                &store,
                &GenerateCoverRequest {
                    title: "AI Fail".into(),
                    subtitle: None,
                    theme: None,
                    provider: None,
                    filename: None,
                }
            )
            .await
            .is_err());

        server.reset().await;
        Mock::given(method("POST"))
            .and(path("/v1/images/generations"))
            .respond_with(ResponseTemplate::new(200).set_body_string("not-json"))
            .mount(&server)
            .await;
        assert!(ai_client.generate_ai_png("T", None, "ai").await.is_err());

        server.reset().await;
        Mock::given(method("POST"))
            .and(path("/v1/images/generations"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"data": []})))
            .mount(&server)
            .await;
        assert!(ai_client.generate_ai_png("T", None, "ai").await.is_err());

        server.reset().await;
        Mock::given(method("POST"))
            .and(path("/v1/images/generations"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"data": [{"b64_json": "!!!bad!!!"}]})),
            )
            .mount(&server)
            .await;
        assert!(ai_client.generate_ai_png("T", None, "ai").await.is_err());

        server.reset().await;
        Mock::given(method("POST"))
            .and(path("/v1/images/generations"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({"data": [{"b64_json": TINY_PNG_B64}]})),
            )
            .mount(&server)
            .await;
        let ai_ok = ai_client
            .generate_cover(
                &store,
                &GenerateCoverRequest {
                    title: "AI Success".into(),
                    subtitle: Some("Tallinn".into()),
                    theme: Some("ai".into()),
                    provider: Some("ai".into()),
                    filename: None,
                },
            )
            .await
            .unwrap();
        assert_eq!(ai_ok.provider, "ai");
        assert_eq!(ai_ok.width, 1);

        let dead_ai =
            ImageGenClient::new(Some("sk-live".into()), "http://127.0.0.1:9", "gpt-image-1");
        assert!(dead_ai.generate_ai_png("T", None, "navy").await.is_err());

        // Exercise store write error propagation on both editorial and AI branches
        let events_dir = _dir.path().join("static/images/events");
        std::fs::remove_dir_all(&events_dir).unwrap();
        std::fs::write(&events_dir, b"not-a-dir").unwrap();
        assert!(editorial_client
            .generate_cover(
                &store,
                &GenerateCoverRequest {
                    title: "Editorial Save Fail".into(),
                    subtitle: None,
                    theme: None,
                    provider: Some("editorial".into()),
                    filename: None,
                }
            )
            .await
            .is_err());
        assert!(ai_client
            .generate_cover(
                &store,
                &GenerateCoverRequest {
                    title: "AI Save Fail".into(),
                    subtitle: None,
                    theme: None,
                    provider: Some("ai".into()),
                    filename: None,
                }
            )
            .await
            .is_err());
    }
}
