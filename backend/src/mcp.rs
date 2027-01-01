//! Streamable HTTP MCP server built on `dara-mcp-server` with public reads and Bearer-auth edits.

use std::sync::Arc;

use chrono::Utc;
use dara_mcp_server::{
    BoxFuture, McpRequestContext, McpResource, McpServer, McpServerError, McpServerInfo, McpTool,
    ResourceContent, ResourceDefinition, ResourceUri, ToolAnnotations, ToolDefinition, ToolName,
    ToolResult,
};
use dara_service::{extract_bearer_header, BearerToken};
use serde_json::{json, Value};

use crate::image_gen::{GenerateCoverRequest, ImageGenClient};
use crate::ollama::OllamaClient;
use crate::{
    announcement::parse_announcement_text,
    models::{
        build_event_ics, build_google_calendar_url, build_ticket_url, event_display_status,
        format_event_date, format_event_time, slugify_russian, status_label, venue_key,
        venue_label, ArticleRecord, EventRecord, LocalizedText, CONTACT_EMAIL, CONTACT_PHONE,
        SITE_NAME, SITE_ORIGIN, TELEGRAM_URL,
    },
    site_texts::SiteLocale,
    store::ContentStore,
    verified_rules::{mcp_article_visible, mcp_write_authorized},
};

fn is_mcp_admin(ctx: &McpRequestContext, admin_token: &Option<BearerToken>) -> bool {
    let Some(expected) = admin_token else {
        return false;
    };
    let Some(candidate) = extract_bearer_header(&ctx.headers) else {
        return false;
    };
    expected.matches(candidate)
}

fn tool_def(
    name: &str,
    description: &str,
    input_schema: Value,
    annotations: ToolAnnotations,
) -> ToolDefinition {
    ToolDefinition {
        name: ToolName::try_new(name).expect("static tool name"),
        title: None,
        description: description.to_string(),
        input_schema,
        output_schema: None,
        annotations: Some(annotations),
    }
    .with_default_title()
}

fn event_summary_map(ev: &EventRecord) -> serde_json::Map<String, Value> {
    let now = Utc::now();
    let status = event_display_status(ev, now);
    let offer = ev
        .offers
        .as_ref()
        .and_then(|list| list.first())
        .filter(|_| status == "registration-open" || status == "sold-out");
    serde_json::Map::from_iter([
        ("id".to_string(), json!(ev.id)),
        ("slug".to_string(), json!(ev.slug)),
        (
            "url".to_string(),
            json!(format!("{SITE_ORIGIN}/events/{}/", ev.slug)),
        ),
        ("title".to_string(), json!(ev.title.localize("ru"))),
        (
            "description".to_string(),
            json!(ev.description.localize("ru")),
        ),
        ("category".to_string(), json!(ev.category)),
        ("status".to_string(), json!(status)),
        ("statusLabel".to_string(), json!(status_label(status))),
        ("startDate".to_string(), json!(ev.start_date)),
        ("endDate".to_string(), json!(ev.end_date)),
        (
            "dateLabel".to_string(),
            json!(format_event_date(&ev.start_date)),
        ),
        (
            "timeLabel".to_string(),
            json!(format_event_time(&ev.start_date, ev.end_date.as_deref())),
        ),
        ("venue".to_string(), json!(venue_label(ev))),
        ("venueKey".to_string(), json!(venue_key(ev.venue.as_ref()))),
        ("speakers".to_string(), json!(ev.speakers)),
        (
            "languages".to_string(),
            json!(ev
                .languages
                .clone()
                .unwrap_or_else(|| vec!["ru".to_string()])),
        ),
        (
            "ticketOffer".to_string(),
            json!(offer.map(|o| json!({
                "price": o.price,
                "currency": o.currency,
                "url": build_ticket_url(&o.url, &ev.slug),
                "ticketNote": ev.ticket_note,
            }))),
        ),
        (
            "registrationUrl".to_string(),
            json!(if offer.is_none() && status == "upcoming" {
                ev.registration_url.clone()
            } else {
                None
            }),
        ),
    ])
}

fn event_summary_json(ev: &EventRecord) -> Value {
    Value::Object(event_summary_map(ev))
}

fn article_summary_map(art: &ArticleRecord) -> serde_json::Map<String, Value> {
    serde_json::Map::from_iter([
        ("id".to_string(), json!(art.id)),
        ("slug".to_string(), json!(art.slug)),
        (
            "url".to_string(),
            json!(format!("{SITE_ORIGIN}/news/{}/", art.slug)),
        ),
        ("kind".to_string(), json!(art.kind)),
        ("status".to_string(), json!(art.status)),
        ("publishedAt".to_string(), json!(art.published_at)),
        ("updatedAt".to_string(), json!(art.updated_at)),
        ("author".to_string(), json!(art.author)),
        ("tags".to_string(), json!(art.tags)),
        ("title".to_string(), json!(art.title.localize("ru"))),
        ("summary".to_string(), json!(art.summary.localize("ru"))),
    ])
}

fn article_summary_json(art: &ArticleRecord) -> Value {
    Value::Object(article_summary_map(art))
}

fn article_full_map(art: &ArticleRecord) -> serde_json::Map<String, Value> {
    let mut obj = article_summary_map(art);
    obj.insert("body".to_string(), json!(art.body.localize("ru")));
    obj.insert("image".to_string(), json!(art.image));
    obj.insert("sourceUrl".to_string(), json!(art.source_url));
    obj
}

fn article_full_json(art: &ArticleRecord) -> Value {
    Value::Object(article_full_map(art))
}

fn club_info_json() -> Value {
    json!({
        "name": SITE_NAME,
        "city": "Tallinn, Estonia",
        "origin": SITE_ORIGIN,
        "pages": {
            "home": format!("{SITE_ORIGIN}/"),
            "events": format!("{SITE_ORIGIN}/events/"),
            "archive": format!("{SITE_ORIGIN}/events/archive/"),
            "news": format!("{SITE_ORIGIN}/news/"),
            "about": format!("{SITE_ORIGIN}/about/"),
            "contacts": format!("{SITE_ORIGIN}/contacts/"),
            "en": format!("{SITE_ORIGIN}/en/"),
            "et": format!("{SITE_ORIGIN}/et/"),
            "uk": format!("{SITE_ORIGIN}/uk/"),
            "sitemap": format!("{SITE_ORIGIN}/sitemap/"),
        },
        "feeds": {
            "llmsTxt": format!("{SITE_ORIGIN}/llms.txt"),
            "llmsFullTxt": format!("{SITE_ORIGIN}/llms-full.txt"),
            "rssXml": format!("{SITE_ORIGIN}/rss.xml"),
            "sitemapXml": format!("{SITE_ORIGIN}/sitemap.xml"),
            "mcp": format!("{SITE_ORIGIN}/api/mcp"),
        },
        "contacts": {
            "telegram": TELEGRAM_URL,
            "email": CONTACT_EMAIL,
            "phone": CONTACT_PHONE,
        },
        "languages": ["et", "ru", "en", "uk"],
        "mission": "Дискуссионный клуб Gant в Таллинне — это живой форум идей, где встречаются разные поколения и мировоззрения. Здесь рождается диалог, происходит обмен знаниями и оттачивается искусство самовыражения."
    })
}

type ToolHandlerFn = fn(
    ContentStore,
    Option<BearerToken>,
    McpRequestContext,
    Value,
) -> BoxFuture<'static, Result<ToolResult, McpServerError>>;

struct SimpleTool {
    def: ToolDefinition,
    store: ContentStore,
    admin_token: Option<BearerToken>,
    handler: ToolHandlerFn,
}

impl McpTool for SimpleTool {
    fn definition(&self) -> &ToolDefinition {
        &self.def
    }

    fn call<'a>(
        &'a self,
        ctx: &'a McpRequestContext,
        arguments: Value,
    ) -> BoxFuture<'a, Result<ToolResult, McpServerError>> {
        (self.handler)(
            self.store.clone(),
            self.admin_token.clone(),
            ctx.clone(),
            arguments,
        )
    }
}

fn reg(
    store: &ContentStore,
    admin_token: &Option<BearerToken>,
    def: ToolDefinition,
    handler: ToolHandlerFn,
) -> Arc<dyn McpTool> {
    Arc::new(SimpleTool {
        def,
        store: store.clone(),
        admin_token: admin_token.clone(),
        handler,
    })
}

struct OllamaTool {
    def: ToolDefinition,
    ollama: OllamaClient,
}

impl McpTool for OllamaTool {
    fn definition(&self) -> &ToolDefinition {
        &self.def
    }

    fn call<'a>(
        &'a self,
        _ctx: &'a McpRequestContext,
        _arguments: Value,
    ) -> BoxFuture<'a, Result<ToolResult, McpServerError>> {
        let ollama = self.ollama.clone();
        Box::pin(async move {
            let catalog = ollama.list_local_models().await;
            Ok(ToolResult::json(
                serde_json::to_value(catalog).unwrap_or_default(),
            ))
        })
    }
}

struct CoverTool {
    def: ToolDefinition,
    store: ContentStore,
    image_gen: ImageGenClient,
}

impl McpTool for CoverTool {
    fn definition(&self) -> &ToolDefinition {
        &self.def
    }

    fn call<'a>(
        &'a self,
        _ctx: &'a McpRequestContext,
        arguments: Value,
    ) -> BoxFuture<'a, Result<ToolResult, McpServerError>> {
        let store = self.store.clone();
        let image_gen = self.image_gen.clone();
        Box::pin(async move {
            let req = GenerateCoverRequest {
                title: arguments
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                subtitle: arguments
                    .get("subtitle")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                theme: arguments
                    .get("theme")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                provider: arguments
                    .get("provider")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                filename: arguments
                    .get("filename")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            };
            match image_gen.generate_cover(&store, &req).await {
                Ok(generated) => Ok(ToolResult::json(json!(generated))),
                Err(e) => Ok(ToolResult::error(e.to_string())),
            }
        })
    }
}

fn parse_localized_field(
    val: Option<&Value>,
    fallback_opt: Option<LocalizedText>,
) -> LocalizedText {
    match val {
        Some(Value::String(s)) => LocalizedText {
            ru: Some(s.clone()),
            ..fallback_opt.unwrap_or_default()
        },
        Some(Value::Object(_)) => serde_json::from_value(val.cloned().unwrap_or(Value::Null))
            .unwrap_or_else(|_| fallback_opt.unwrap_or_default()),
        _ => fallback_opt.unwrap_or_default(),
    }
}

fn build_article_from_args(args: &Value, existing: Option<&ArticleRecord>) -> ArticleRecord {
    let title = parse_localized_field(args.get("title"), existing.map(|e| e.title.clone()));
    let summary = parse_localized_field(args.get("summary"), existing.map(|e| e.summary.clone()));
    let body = parse_localized_field(args.get("body"), existing.map(|e| e.body.clone()));

    let kind = args
        .get("kind")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| existing.map(|e| e.kind.clone()))
        .unwrap_or_else(|| "news".to_string());
    let status = args
        .get("status")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| existing.map(|e| e.status.clone()))
        .unwrap_or_else(|| "published".to_string());
    let slug = args
        .get("slug")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| existing.map(|e| e.slug.clone()))
        .unwrap_or_else(|| slugify_russian(&title.localize("ru")));
    let id = args
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| existing.map(|e| e.id.clone()))
        .unwrap_or_else(|| format!("gant-{kind}-{slug}"));
    let published_at = args
        .get("publishedAt")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| existing.map(|e| e.published_at.clone()))
        .unwrap_or_else(|| Utc::now().to_rfc3339());
    let updated_at = Some(
        args.get("updatedAt")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| Utc::now().to_rfc3339()),
    );
    let author = args
        .get("author")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| existing.and_then(|e| e.author.clone()));
    let tags = args
        .get("tags")
        .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
        .or_else(|| existing.and_then(|e| e.tags.clone()));
    let source_url = if args.get("sourceUrl").is_some_and(Value::is_null) {
        None
    } else {
        args.get("sourceUrl")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .or_else(|| existing.and_then(|e| e.source_url.clone()))
    };
    let image = if args.get("image").is_some_and(Value::is_null) {
        None
    } else {
        args.get("image")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .or_else(|| existing.and_then(|e| e.image.clone()))
    };

    ArticleRecord {
        id,
        slug,
        kind,
        status,
        published_at,
        updated_at,
        author,
        tags,
        title,
        summary,
        body,
        image,
        source_url,
    }
}

#[derive(Clone, Copy)]
enum ClubResourceKind {
    SiteInfo,
    SiteTexts,
    Events,
    Venues,
    Articles,
}

impl ClubResourceKind {
    const fn uri(self) -> &'static str {
        match self {
            Self::SiteInfo => "gantclub://site/info",
            Self::SiteTexts => "gantclub://site/texts",
            Self::Events => "gantclub://events/schedule",
            Self::Venues => "gantclub://venues",
            Self::Articles => "gantclub://articles",
        }
    }
}

struct JsonResource {
    def: ResourceDefinition,
    store: ContentStore,
    kind: ClubResourceKind,
}

impl McpResource for JsonResource {
    fn definition(&self) -> &ResourceDefinition {
        &self.def
    }

    fn read<'a>(
        &'a self,
        _ctx: &'a McpRequestContext,
    ) -> BoxFuture<'a, Result<ResourceContent, McpServerError>> {
        let store = self.store.clone();
        let kind = self.kind;
        Box::pin(async move {
            let value = match kind {
                ClubResourceKind::SiteInfo => club_info_json(),
                ClubResourceKind::Events => {
                    let snap = store
                        .read_events()
                        .await
                        .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                    let events: Vec<Value> = snap.events.iter().map(event_summary_json).collect();
                    json!({ "events": events })
                }
                ClubResourceKind::Venues => {
                    let snap = store
                        .read_events()
                        .await
                        .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                    json!({ "venues": snap.venues })
                }
                ClubResourceKind::Articles => {
                    let snap = store
                        .read_articles()
                        .await
                        .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                    let articles: Vec<Value> = snap
                        .articles
                        .iter()
                        .filter(|a| a.status == "published")
                        .map(article_full_json)
                        .collect();
                    json!({ "articles": articles })
                }
                ClubResourceKind::SiteTexts => {
                    let texts = store
                        .read_site_texts()
                        .await
                        .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                    json!({ "count": texts.len(), "texts": texts })
                }
            };
            Ok(ResourceContent {
                uri: ResourceUri::try_new(kind.uri()).expect("static valid MCP resource URI"),
                mime_type: "application/json".to_string(),
                text: serde_json::to_string_pretty(&value).unwrap_or_default(),
            })
        })
    }
}

/// Build the configured `dara-mcp-server` instance with 22 tools (read + Bearer-authenticated write) and 5 resources.
pub fn build_mcp_server(
    store: ContentStore,
    mcp_admin_token: Option<&str>,
    ollama: OllamaClient,
    image_gen: ImageGenClient,
) -> Arc<McpServer> {
    let admin_token = mcp_admin_token.and_then(|secret| BearerToken::new("mcp-admin", secret));
    let policy_token = admin_token.clone();

    let policy = move |ctx: &McpRequestContext, def: &ToolDefinition| -> Result<(), String> {
        let is_read_only = def.annotations.is_some_and(|a| a.read_only_hint);
        if is_read_only {
            return Ok(());
        }
        let Some(expected) = &policy_token else {
            return Err(
                "MCP write operations are disabled: MCP_ADMIN_TOKEN is not configured".to_string(),
            );
        };
        let Some(candidate) = extract_bearer_header(&ctx.headers) else {
            return Err("Unauthorized: Bearer token required for write operations".to_string());
        };
        if !mcp_write_authorized(expected.matches(candidate)) {
            return Err("Unauthorized: invalid Bearer token".to_string());
        }
        Ok(())
    };

    let info = McpServerInfo::try_new("gantclub", "GANT Club Tallinn", "1.0.0")
        .expect("static server info")
        .with_instructions(
            "Access GANT Discussion Club Tallinn events, venues, articles, news, calendar exports, and announcement parsing. Write tools (create/update/delete for articles, news, and events) require Authorization: Bearer <MCP_ADMIN_TOKEN>.",
        )
        .with_public_endpoint(format!("{SITE_ORIGIN}/api/mcp"));

    let mut builder = McpServer::builder(info).with_tool_policy(policy);

    // 1. get_club_info
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "get_club_info",
            "Get overview of GANT Discussion Club Tallinn, mission, contacts, feeds, and ET/RU/EN pages.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            ToolAnnotations::read_only(),
        ),
        |_, _, _, _| Box::pin(async move { Ok(ToolResult::json(club_info_json())) }),
    ));

    // 2. list_events
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "list_events",
            "List GANT Club events with optional scope, category, venue, or query filter.",
            json!({
                "type": "object",
                "properties": {
                    "scope": { "type": "string", "enum": ["upcoming", "past", "all"] },
                    "category": { "type": "string" },
                    "venue": { "type": "string" },
                    "query": { "type": "string" }
                },
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let snap = store
                    .read_events()
                    .await
                    .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                let scope = args
                    .get("scope")
                    .and_then(Value::as_str)
                    .unwrap_or("upcoming");
                let category = args
                    .get("category")
                    .and_then(Value::as_str)
                    .map(str::to_lowercase);
                let venue_q = args
                    .get("venue")
                    .and_then(Value::as_str)
                    .map(str::to_lowercase);
                let q = args
                    .get("query")
                    .and_then(Value::as_str)
                    .map(str::to_lowercase);
                let now = Utc::now();
                let items: Vec<Value> = snap
                    .events
                    .iter()
                    .filter(|ev| {
                        let st = event_display_status(ev, now);
                        let scope_ok = match scope {
                            "past" => st == "completed",
                            "all" => true,
                            _ => st != "completed",
                        };
                        let cat_ok = category
                            .as_deref()
                            .is_none_or(|c| ev.category.to_lowercase() == c);
                        let venue_ok = venue_q
                            .as_deref()
                            .is_none_or(|v| venue_label(ev).to_lowercase().contains(v));
                        let q_ok = q.as_deref().is_none_or(|s| {
                            ev.title.localize("ru").to_lowercase().contains(s)
                                || ev.description.localize("ru").to_lowercase().contains(s)
                        });
                        scope_ok && cat_ok && venue_ok && q_ok
                    })
                    .map(event_summary_json)
                    .collect();
                Ok(ToolResult::json(
                    json!({ "scope": scope, "count": items.len(), "events": items }),
                ))
            })
        },
    ));

    // 3. get_event
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "get_event",
            "Get full details of a GANT Club event by slug or id.",
            json!({
                "type": "object",
                "properties": {
                    "slug": { "type": "string" },
                    "id": { "type": "string" }
                },
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let snap = store
                    .read_events()
                    .await
                    .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                let slug = args.get("slug").and_then(Value::as_str);
                let id = args.get("id").and_then(Value::as_str);
                let found = snap.events.iter().find(|ev| {
                    slug.is_some_and(|s| ev.slug == s) || id.is_some_and(|i| ev.id == i)
                });
                match found {
                    Some(ev) => {
                        let mut obj = event_summary_map(ev);
                        obj.insert(
                            "raw".to_string(),
                            serde_json::to_value(ev).unwrap_or(Value::Null),
                        );
                        obj.insert(
                            "googleCalendarUrl".to_string(),
                            json!(build_google_calendar_url(ev)),
                        );
                        Ok(ToolResult::json(Value::Object(obj)))
                    }
                    None => Ok(ToolResult::error("Event not found")),
                }
            })
        },
    ));

    // 4. list_venues
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "list_venues",
            "List Tallinn venues where GANT Club hosts events.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            ToolAnnotations::read_only(),
        ),
        |store, _, _, _| {
            Box::pin(async move {
                let snap = store
                    .read_events()
                    .await
                    .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                Ok(ToolResult::json(
                    json!({ "count": snap.venues.len(), "venues": snap.venues }),
                ))
            })
        },
    ));

    // 5. search_site
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "search_site",
            "Search across GANT Club events, venues, and published articles/news.",
            json!({
                "type": "object",
                "properties": { "query": { "type": "string" } },
                "required": ["query"],
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let q = args
                    .get("query")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_lowercase();
                if q.is_empty() {
                    return Ok(ToolResult::error("Query must not be empty"));
                }
                let ev_snap = store
                    .read_events()
                    .await
                    .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                let art_snap = store
                    .read_articles()
                    .await
                    .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                let events: Vec<Value> = ev_snap
                    .events
                    .iter()
                    .filter(|ev| {
                        ev.title.localize("ru").to_lowercase().contains(&q)
                            || ev.description.localize("ru").to_lowercase().contains(&q)
                            || ev.category.to_lowercase().contains(&q)
                    })
                    .map(event_summary_json)
                    .collect();
                let articles: Vec<Value> = art_snap
                    .articles
                    .iter()
                    .filter(|a| a.status == "published")
                    .filter(|a| {
                        a.title.localize("ru").to_lowercase().contains(&q)
                            || a.summary.localize("ru").to_lowercase().contains(&q)
                            || a.body.localize("ru").to_lowercase().contains(&q)
                    })
                    .map(article_summary_json)
                    .collect();
                Ok(ToolResult::json(
                    json!({ "query": q, "events": events, "articles": articles }),
                ))
            })
        },
    ));

    // 6. get_event_calendar
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "get_event_calendar",
            "Generate RFC 5545 .ics calendar content and Google Calendar URL for an event.",
            json!({
                "type": "object",
                "properties": { "slug": { "type": "string" } },
                "required": ["slug"],
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let slug = args.get("slug").and_then(Value::as_str).unwrap_or("");
                let snap = store
                    .read_events()
                    .await
                    .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                let Some(ev) = snap.events.iter().find(|e| e.slug == slug) else {
                    return Ok(ToolResult::error("Event not found"));
                };
                Ok(ToolResult::json(json!({
                    "slug": ev.slug,
                    "ics": build_event_ics(ev),
                    "googleCalendarUrl": build_google_calendar_url(ev),
                })))
            })
        },
    ));

    // 7. parse_announcement
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "parse_announcement",
            "Parse raw Russian event announcement text into a structured GANT Club draft.",
            json!({
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"],
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let text = args.get("text").and_then(Value::as_str).unwrap_or("");
                if text.trim().is_empty() {
                    return Ok(ToolResult::error("Text must not be empty"));
                }
                let snap = store
                    .read_events()
                    .await
                    .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                let draft = parse_announcement_text(text, &snap.venues);
                Ok(ToolResult::json(json!({ "draft": draft })))
            })
        },
    ));

    // 8. list_articles
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "list_articles",
            "List GANT Club articles and news. Drafts are returned only when authenticated with Bearer token.",
            json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["all", "article", "news"] },
                    "status": { "type": "string", "enum": ["published", "draft", "all"] },
                    "query": { "type": "string" }
                },
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, token, ctx, args| {
            Box::pin(async move {
                let authed = is_mcp_admin(&ctx, &token);
                let kind = args.get("kind").and_then(Value::as_str).unwrap_or("all");
                let requested_status = args.get("status").and_then(Value::as_str).unwrap_or("published");
                let q = args.get("query").and_then(Value::as_str).map(str::to_lowercase);
                let snap = store.read_articles().await.map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                let items: Vec<Value> = snap
                    .articles
                    .iter()
                    .filter(|a| kind == "all" || a.kind == kind)
                    .filter(|a| {
                        if !mcp_article_visible(a.status != "published", authed) {
                            return false;
                        }
                        !authed || requested_status == "all" || a.status == requested_status
                    })
                    .filter(|a| {
                        q.as_deref().is_none_or(|s| {
                            a.title.localize("ru").to_lowercase().contains(s)
                                || a.summary.localize("ru").to_lowercase().contains(s)
                        })
                    })
                    .map(article_summary_json)
                    .collect();
                Ok(ToolResult::json(json!({
                    "count": items.len(),
                    "version": snap.version,
                    "articles": items,
                })))
            })
        },
    ));

    // 9. get_article
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "get_article",
            "Get full GANT Club article or news item by slug or id. Drafts require Bearer auth.",
            json!({
                "type": "object",
                "properties": {
                    "slug": { "type": "string" },
                    "id": { "type": "string" }
                },
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, token, ctx, args| {
            Box::pin(async move {
                let authed = is_mcp_admin(&ctx, &token);
                let slug = args.get("slug").and_then(Value::as_str);
                let id = args.get("id").and_then(Value::as_str);
                let snap = store
                    .read_articles()
                    .await
                    .map_err(|e| McpServerError::ToolExecution(e.to_string()))?;
                let found = snap
                    .articles
                    .iter()
                    .find(|a| slug.is_some_and(|s| a.slug == s) || id.is_some_and(|i| a.id == i));
                match found {
                    Some(art) if mcp_article_visible(art.status != "published", authed) => {
                        let mut obj = article_full_map(art);
                        obj.insert("version".to_string(), json!(snap.version));
                        Ok(ToolResult::json(Value::Object(obj)))
                    }
                    _ => Ok(ToolResult::error("Article not found")),
                }
            })
        },
    ));

    // 10. create_article (write, Bearer auth required)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "create_article",
            "Create a new GANT Club article or news item (requires Bearer MCP_ADMIN_TOKEN).",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "slug": { "type": "string" },
                    "kind": { "type": "string", "enum": ["article", "news"] },
                    "status": { "type": "string", "enum": ["published", "draft"] },
                    "publishedAt": { "type": "string" },
                    "author": { "type": "string" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "title": { "oneOf": [{ "type": "string" }, { "type": "object" }] },
                    "summary": { "oneOf": [{ "type": "string" }, { "type": "object" }] },
                    "body": { "oneOf": [{ "type": "string" }, { "type": "object" }] },
                    "sourceUrl": { "type": "string" },
                    "expectedVersion": { "type": "string" }
                },
                "required": ["title", "summary", "body"],
                "additionalProperties": false
            }),
            ToolAnnotations::mutating(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let expected = args.get("expectedVersion").and_then(Value::as_str);
                let new_art = build_article_from_args(&args, None);
                let target_id = new_art.id.clone();
                let res = store
                    .mutate_articles(expected, |cur| {
                        let mut next = cur.articles.clone();
                        next.push(new_art);
                        Ok(next)
                    })
                    .await;
                match res {
                    Ok((snap, rebuilt)) => {
                        let created = snap.articles.iter().find(|a| a.id == target_id);
                        Ok(ToolResult::json(json!({
                            "article": created.map(article_full_json),
                            "version": snap.version,
                            "rebuildTriggered": rebuilt,
                        })))
                    }
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 11. update_article (write, Bearer auth required)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "update_article",
            "Update an existing article or news item by id or slug (requires Bearer MCP_ADMIN_TOKEN).",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "slug": { "type": "string" },
                    "kind": { "type": "string", "enum": ["article", "news"] },
                    "status": { "type": "string", "enum": ["published", "draft"] },
                    "publishedAt": { "type": "string" },
                    "author": { "type": "string" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "title": { "oneOf": [{ "type": "string" }, { "type": "object" }] },
                    "summary": { "oneOf": [{ "type": "string" }, { "type": "object" }] },
                    "body": { "oneOf": [{ "type": "string" }, { "type": "object" }] },
                    "sourceUrl": { "type": ["string", "null"] },
                    "expectedVersion": { "type": "string" }
                },
                "additionalProperties": false
            }),
            ToolAnnotations::mutating(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let expected = args.get("expectedVersion").and_then(Value::as_str);
                let match_id = args.get("id").and_then(Value::as_str).map(ToOwned::to_owned);
                let match_slug = args.get("slug").and_then(Value::as_str).map(ToOwned::to_owned);
                if match_id.is_none() && match_slug.is_none() {
                    return Ok(ToolResult::error("Provide id or slug of article to update"));
                }
                let mut updated_id = String::new();
                let res = store
                    .mutate_articles(expected, |cur| {
                        let idx = cur
                            .articles
                            .iter()
                            .position(|a| {
                                match_id.as_deref().is_some_and(|i| a.id == i)
                                    || match_slug.as_deref().is_some_and(|s| a.slug == s)
                            })
                            .ok_or_else(|| crate::store::StoreError::not_found("Article not found"))?;
                        let updated = build_article_from_args(&args, Some(&cur.articles[idx]));
                        updated_id = updated.id.clone();
                        let mut next = cur.articles.clone();
                        next[idx] = updated;
                        Ok(next)
                    })
                    .await;
                match res {
                    Ok((snap, rebuilt)) => {
                        let item = snap.articles.iter().find(|a| a.id == updated_id);
                        Ok(ToolResult::json(json!({
                            "article": item.map(article_full_json),
                            "version": snap.version,
                            "rebuildTriggered": rebuilt,
                        })))
                    }
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 12. delete_article (destructive, Bearer auth required)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "delete_article",
            "Delete an article or news item by id or slug (requires Bearer MCP_ADMIN_TOKEN).",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "slug": { "type": "string" },
                    "expectedVersion": { "type": "string" }
                },
                "additionalProperties": false
            }),
            ToolAnnotations::destructive(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let expected = args.get("expectedVersion").and_then(Value::as_str);
                let match_id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                let match_slug = args
                    .get("slug")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                if match_id.is_none() && match_slug.is_none() {
                    return Ok(ToolResult::error("Provide id or slug of article to delete"));
                }
                let mut deleted_id = String::new();
                let res = store
                    .mutate_articles(expected, |cur| {
                        let idx = cur
                            .articles
                            .iter()
                            .position(|a| {
                                match_id.as_deref().is_some_and(|i| a.id == i)
                                    || match_slug.as_deref().is_some_and(|s| a.slug == s)
                            })
                            .ok_or_else(|| {
                                crate::store::StoreError::not_found("Article not found")
                            })?;
                        deleted_id = cur.articles[idx].id.clone();
                        let mut next = cur.articles.clone();
                        next.remove(idx);
                        Ok(next)
                    })
                    .await;
                match res {
                    Ok((snap, rebuilt)) => Ok(ToolResult::json(json!({
                        "deletedId": deleted_id,
                        "version": snap.version,
                        "rebuildTriggered": rebuilt,
                    }))),
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 13. create_event (write, Bearer auth required)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "create_event",
            "Create a new GANT Club event (requires Bearer MCP_ADMIN_TOKEN).",
            json!({
                "type": "object",
                "properties": {
                    "event": { "type": "object" },
                    "expectedVersion": { "type": "string" }
                },
                "required": ["event"],
                "additionalProperties": false
            }),
            ToolAnnotations::mutating(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let expected = args.get("expectedVersion").and_then(Value::as_str);
                let ev: EventRecord = match args
                    .get("event")
                    .cloned()
                    .ok_or_else(|| "Missing event object".to_string())
                    .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()))
                {
                    Ok(ev) => ev,
                    Err(e) => return Ok(ToolResult::error(e)),
                };
                let target_id = ev.id.clone();
                let res = store
                    .mutate_events(expected, |cur| {
                        let mut next = cur.events.clone();
                        next.push(ev);
                        Ok((next, None))
                    })
                    .await;
                match res {
                    Ok(snap) => {
                        let created = snap.events.iter().find(|e| e.id == target_id);
                        Ok(ToolResult::json(json!({
                            "event": created,
                            "version": snap.version,
                        })))
                    }
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 14. update_event (write, Bearer auth required)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "update_event",
            "Update an existing GANT Club event by id or slug (requires Bearer MCP_ADMIN_TOKEN).",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "slug": { "type": "string" },
                    "event": { "type": "object" },
                    "expectedVersion": { "type": "string" }
                },
                "required": ["event"],
                "additionalProperties": false
            }),
            ToolAnnotations::mutating(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let expected = args.get("expectedVersion").and_then(Value::as_str);
                let match_id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                let match_slug = args
                    .get("slug")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                let Some(patch) = args.get("event").and_then(Value::as_object) else {
                    return Ok(ToolResult::error("Missing event object"));
                };
                let mut target_id = String::new();
                let res = store
                    .mutate_events(expected, |cur| {
                        let idx = cur
                            .events
                            .iter()
                            .position(|e| {
                                match_id.as_deref().is_some_and(|i| e.id == i)
                                    || match_slug.as_deref().is_some_and(|s| e.slug == s)
                            })
                            .ok_or_else(|| {
                                crate::store::StoreError::not_found("Event not found")
                            })?;
                        let mut obj = serde_json::to_value(&cur.events[idx])
                            .expect("EventRecord serializes to JSON")
                            .as_object()
                            .expect("EventRecord serializes as JSON object")
                            .clone();
                        for (k, v) in patch {
                            obj.insert(k.clone(), v.clone());
                        }
                        let updated: EventRecord = serde_json::from_value(Value::Object(obj))?;
                        target_id = updated.id.clone();
                        let mut next = cur.events.clone();
                        next[idx] = updated;
                        Ok((next, None))
                    })
                    .await;
                match res {
                    Ok(snap) => Ok(ToolResult::json(json!({
                        "event": snap.events.iter().find(|e| e.id == target_id),
                        "version": snap.version,
                    }))),
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 15. delete_event (destructive, Bearer auth required)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "delete_event",
            "Delete a GANT Club event by id or slug (requires Bearer MCP_ADMIN_TOKEN).",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "slug": { "type": "string" },
                    "expectedVersion": { "type": "string" }
                },
                "additionalProperties": false
            }),
            ToolAnnotations::destructive(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let expected = args.get("expectedVersion").and_then(Value::as_str);
                let match_id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                let match_slug = args
                    .get("slug")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
                if match_id.is_none() && match_slug.is_none() {
                    return Ok(ToolResult::error("Provide id or slug of event to delete"));
                }
                let mut deleted_id = String::new();
                let res = store
                    .mutate_events(expected, |cur| {
                        let idx = cur
                            .events
                            .iter()
                            .position(|e| {
                                match_id.as_deref().is_some_and(|i| e.id == i)
                                    || match_slug.as_deref().is_some_and(|s| e.slug == s)
                            })
                            .ok_or_else(|| {
                                crate::store::StoreError::not_found("Event not found")
                            })?;
                        deleted_id = cur.events[idx].id.clone();
                        let mut next = cur.events.clone();
                        next.remove(idx);
                        Ok((next, None))
                    })
                    .await;
                match res {
                    Ok(snap) => Ok(ToolResult::json(json!({
                        "deletedId": deleted_id,
                        "version": snap.version,
                    }))),
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 16. list_site_texts (read-only)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "list_site_texts",
            "List all editable GANT Club UI and page texts in RU, EN, ET, and UK, with optional prefix and locale filters.",
            json!({
                "type": "object",
                "properties": {
                    "prefix": { "type": "string", "description": "Optional key prefix filter (e.g. 'hero.', 'home.', 'footer.')." },
                    "locale": { "type": "string", "enum": ["ru", "en", "et", "uk"], "description": "Optional locale filter to return only a single value per key." }
                },
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let prefix = args.get("prefix").and_then(Value::as_str).unwrap_or("");
                let locale = match args.get("locale").and_then(Value::as_str) {
                    Some(raw) => match SiteLocale::parse(raw) {
                        Some(l) => Some(l),
                        None => return Ok(ToolResult::error("Invalid locale: expected ru, en, et, or uk")),
                    },
                    None => None,
                };
                match store.read_site_texts().await {
                    Ok(all) => {
                        let filtered: Vec<Value> = all
                            .into_iter()
                            .filter(|t| prefix.is_empty() || t.key.starts_with(prefix))
                            .map(|t| match locale {
                                Some(SiteLocale::Ru) => json!({ "key": t.key, "value": t.ru, "overridden": t.overridden, "updatedAt": t.updated_at }),
                                Some(SiteLocale::En) => json!({ "key": t.key, "value": t.en, "overridden": t.overridden, "updatedAt": t.updated_at }),
                                Some(SiteLocale::Et) => json!({ "key": t.key, "value": t.et, "overridden": t.overridden, "updatedAt": t.updated_at }),
                                Some(SiteLocale::Uk) => json!({ "key": t.key, "value": t.uk, "overridden": t.overridden, "updatedAt": t.updated_at }),
                                None => json!(t),
                            })
                            .collect();
                        Ok(ToolResult::json(json!({
                            "count": filtered.len(),
                            "texts": filtered,
                        })))
                    }
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 17. get_site_text (read-only)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "get_site_text",
            "Fetch a single editable site text entry in RU, EN, ET, and UK by key.",
            json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string" }
                },
                "required": ["key"],
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let key = args.get("key").and_then(Value::as_str).unwrap_or("");
                match store.get_site_text(key).await {
                    Ok(Some(text)) => Ok(ToolResult::json(json!({ "text": text }))),
                    Ok(None) => Ok(ToolResult::error("Site text key not found")),
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 18. update_site_text (write, Bearer auth required)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "update_site_text",
            "Create or update an editable site text entry in RU, EN, ET, and/or UK and trigger a static rebuild (requires Bearer MCP_ADMIN_TOKEN).",
            json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string" },
                    "ru": { "type": "string" },
                    "en": { "type": "string" },
                    "et": { "type": "string" },
                    "uk": { "type": "string" }
                },
                "required": ["key"],
                "additionalProperties": false
            }),
            ToolAnnotations::mutating(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let key = args.get("key").and_then(Value::as_str).unwrap_or("");
                let ru = args.get("ru").and_then(Value::as_str);
                let en = args.get("en").and_then(Value::as_str);
                let et = args.get("et").and_then(Value::as_str);
                let uk = args.get("uk").and_then(Value::as_str);
                match store.upsert_site_text(key, ru, en, et, uk).await {
                    Ok(text) => Ok(ToolResult::json(json!({ "text": text }))),
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 19. reset_site_text (destructive, Bearer auth required)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "reset_site_text",
            "Delete a database override for a site text key, restoring its built-in default copy, and trigger a static rebuild (requires Bearer MCP_ADMIN_TOKEN).",
            json!({
                "type": "object",
                "properties": {
                    "key": { "type": "string" }
                },
                "required": ["key"],
                "additionalProperties": false
            }),
            ToolAnnotations::destructive(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let key = args.get("key").and_then(Value::as_str).unwrap_or("");
                match store.reset_site_text(key).await {
                    Ok(reset) => Ok(ToolResult::json(json!({ "key": key, "reset": reset }))),
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 20. list_ollama_models (read-only)
    builder = builder.tool(Arc::new(OllamaTool {
        def: tool_def(
            "list_ollama_models",
            "List all locally installed Ollama LLM models (excluding remote :cloud models) with size, parameters, quantization, context window, capabilities, and active memory status.",
            json!({ "type": "object", "properties": {}, "additionalProperties": false }),
            ToolAnnotations::read_only(),
        ),
        ollama,
    }));

    // 21. get_site_metrics (read-only)
    builder = builder.tool(reg(
        &store,
        &admin_token,
        tool_def(
            "get_site_metrics",
            "Read privacy-first daily pageviews and outbound click counts (Fienta tickets, Telegram, calendar, maps) aggregated across all pages of gantclub.ee.",
            json!({
                "type": "object",
                "properties": {
                    "days": { "type": "integer", "minimum": 1, "maximum": 365 }
                },
                "additionalProperties": false
            }),
            ToolAnnotations::read_only(),
        ),
        |store, _, _, args| {
            Box::pin(async move {
                let days = crate::metrics::clamp_days(args.get("days").and_then(Value::as_i64));
                match crate::metrics::read_site_metrics(store.pool(), days).await {
                    Ok(report) => Ok(ToolResult::json(json!(report))),
                    Err(e) => Ok(ToolResult::error(e.to_string())),
                }
            })
        },
    ));

    // 22. generate_cover_image (write, Bearer auth required)
    builder = builder.tool(Arc::new(CoverTool {
        def: tool_def(
            "generate_cover_image",
            "Generate a 1200x675 WebP cover image (editorial GANT design or configured AI image API) for an event or article (requires Bearer MCP_ADMIN_TOKEN).",
            json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string" },
                    "subtitle": { "type": "string" },
                    "theme": { "type": "string", "enum": ["navy", "editorial", "security", "ai"] },
                    "provider": { "type": "string", "enum": ["auto", "editorial", "ai"] },
                    "filename": { "type": "string" }
                },
                "required": ["title"],
                "additionalProperties": false
            }),
            ToolAnnotations::mutating(),
        ),
        store: store.clone(),
        image_gen,
    }));

    // Resources (5)
    for (kind, name, desc) in [
        (
            ClubResourceKind::SiteInfo,
            "GANT Club Overview",
            "Club overview, mission, contacts, and ET/RU/EN/UK pages.",
        ),
        (
            ClubResourceKind::SiteTexts,
            "GANT Club Site Texts",
            "All editable UI and page texts in RU, EN, ET, and UK.",
        ),
        (
            ClubResourceKind::Events,
            "GANT Club Event Schedule",
            "All club events with live status.",
        ),
        (
            ClubResourceKind::Venues,
            "Tallinn Club Venues",
            "Verified Tallinn venues with coordinates.",
        ),
        (
            ClubResourceKind::Articles,
            "GANT Club Articles & News",
            "Published articles and news items.",
        ),
    ] {
        builder = builder.resource(Arc::new(JsonResource {
            def: ResourceDefinition {
                uri: ResourceUri::try_new(kind.uri()).expect("static uri"),
                name: name.to_string(),
                description: Some(desc.to_string()),
                mime_type: "application/json".to_string(),
            },
            store: store.clone(),
            kind,
        }));
    }

    Arc::new(builder.build().expect("valid MCP server configuration"))
}
