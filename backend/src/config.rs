//! Configuration loading from `.env.admin`, `.env.members`, and process environment.

use std::{collections::HashMap, fs, path::Path};

use dara_config::optional_var_from;
use thiserror::Error;

/// Configuration loading errors.
#[derive(Debug, Error)]
pub enum AppConfigError {
    #[error("missing required setting: {0}")]
    Missing(&'static str),
    #[error("invalid setting {key}: {reason}")]
    Invalid { key: &'static str, reason: String },
}

/// Admin server and MCP write-token configuration.
#[derive(Debug, Clone)]
pub struct AdminConfig {
    pub username: String,
    pub password_hash: String,
    pub session_secret: String,
    pub port: u16,
    pub mcp_admin_token: Option<String>,
    pub database_url: String,
}

/// Member portal, OAuth, SMTP, and Fienta configuration.
#[derive(Debug, Clone)]
pub struct MemberEnv {
    vars: HashMap<String, String>,
}

impl MemberEnv {
    /// Construct from an explicit map (useful in tests).
    #[must_use]
    pub fn from_map(vars: HashMap<String, String>) -> Self {
        Self { vars }
    }

    /// Read a trimmed optional setting.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<String> {
        self.vars
            .get(key)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }

    /// Read a setting or fallback default.
    #[must_use]
    pub fn get_or(&self, key: &str, default: &str) -> String {
        self.get(key).unwrap_or_else(|| default.to_string())
    }

    /// Expose raw map reference for helpers.
    #[must_use]
    pub fn as_map(&self) -> &HashMap<String, String> {
        &self.vars
    }
}

/// Parse simple `KEY=VALUE` env files with optional surrounding quotes.
#[must_use]
pub fn parse_env_content(content: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim();
        if key.is_empty() {
            continue;
        }
        let mut val = v.trim();
        if val.len() >= 2
            && ((val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\'')))
        {
            val = &val[1..val.len() - 1];
        }
        out.insert(key.to_string(), val.to_string());
    }
    out
}

fn load_env_file(path: &Path) -> HashMap<String, String> {
    fs::read_to_string(path)
        .map(|content| parse_env_content(&content))
        .unwrap_or_default()
}

fn get_with_env_override(
    env_vars: &HashMap<String, String>,
    file_vars: &HashMap<String, String>,
    key: &str,
) -> Option<String> {
    optional_var_from(key, |k| Ok(env_vars.get(k).cloned()))
        .ok()
        .flatten()
        .or_else(|| {
            file_vars
                .get(key)
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        })
}

/// Load [`AdminConfig`] from `root_dir/.env.admin` (and fallback `.env.members` for `DATABASE_URL`)
/// with process environment variables taking precedence.
pub fn load_admin_config_from(
    root_dir: &Path,
    env_vars: &HashMap<String, String>,
) -> Result<AdminConfig, AppConfigError> {
    let admin_vars = load_env_file(&root_dir.join(".env.admin"));
    let member_vars = load_env_file(&root_dir.join(".env.members"));

    let username = get_with_env_override(env_vars, &admin_vars, "ADMIN_USER")
        .ok_or(AppConfigError::Missing("ADMIN_USER"))?;
    let password_hash = get_with_env_override(env_vars, &admin_vars, "ADMIN_PASSWORD_HASH")
        .ok_or(AppConfigError::Missing("ADMIN_PASSWORD_HASH"))?;
    let session_secret = get_with_env_override(env_vars, &admin_vars, "SESSION_SECRET")
        .ok_or(AppConfigError::Missing("SESSION_SECRET"))?;

    let port_raw = get_with_env_override(env_vars, &admin_vars, "ADMIN_PORT")
        .unwrap_or_else(|| "3842".to_string());
    let port: u16 = port_raw.parse().map_err(|_| AppConfigError::Invalid {
        key: "ADMIN_PORT",
        reason: format!("expected integer port, got '{port_raw}'"),
    })?;

    let mcp_admin_token = get_with_env_override(env_vars, &admin_vars, "MCP_ADMIN_TOKEN");
    let database_url = get_with_env_override(env_vars, &admin_vars, "DATABASE_URL")
        .or_else(|| member_vars.get("DATABASE_URL").cloned())
        .filter(|v| !v.trim().is_empty())
        .ok_or(AppConfigError::Missing("DATABASE_URL"))?;

    Ok(AdminConfig {
        username,
        password_hash,
        session_secret,
        port,
        mcp_admin_token,
        database_url,
    })
}

/// Load [`MemberEnv`] from `root_dir/.env.members` with process environment overrides.
#[must_use]
pub fn load_member_env_from(root_dir: &Path, env_vars: &HashMap<String, String>) -> MemberEnv {
    let mut merged = load_env_file(&root_dir.join(".env.members"));
    for (k, v) in env_vars {
        merged.insert(k.clone(), v.clone());
    }
    MemberEnv::from_map(merged)
}

/// Collect current process environment variables into a map.
#[must_use]
pub fn current_env_map() -> HashMap<String, String> {
    std::env::vars().collect()
}
