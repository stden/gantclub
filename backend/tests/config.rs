use std::{collections::HashMap, fs};

use gantclub_backend::config::{
    current_env_map, load_admin_config_from, load_member_env_from, parse_env_content,
    AppConfigError,
};
use tempfile::tempdir;

const ADMIN: &str = "ADMIN_USER=editor\nADMIN_PASSWORD_HASH=fixture\nSESSION_SECRET=fixture";

#[test]
fn current_env_map_returns_process_environment() {
    let env = current_env_map();
    assert!(!env.is_empty());
}

#[test]
fn env_parser_ignores_malformed_lines_and_preserves_quoted_values() {
    let vars = parse_env_content(
        "\n # ignored=value\ninvalid\n=empty-key\n A = 'x=y' \nB=old\nB=\" new value \"",
    );
    assert_eq!(
        vars,
        HashMap::from([
            ("A".into(), "x=y".into()),
            ("B".into(), " new value ".into())
        ])
    );
}

#[test]
fn admin_uses_member_database_as_fallback_and_prefers_explicit_overrides() {
    let root = tempdir().unwrap();
    let admin = root.path().join(".env.admin");
    fs::write(&admin, ADMIN).unwrap();
    fs::write(root.path().join(".env.members"), "DATABASE_URL=members").unwrap();
    let config = load_admin_config_from(root.path(), &HashMap::new()).unwrap();
    assert_eq!(config.database_url, "members");
    assert_eq!(config.port, 3842);
    assert!(config.mcp_admin_token.is_none());

    fs::write(&admin, format!("{ADMIN}\nDATABASE_URL=admin")).unwrap();
    let config = load_admin_config_from(root.path(), &HashMap::new()).unwrap();
    assert_eq!(config.database_url, "admin");
    let vars = parse_env_content("ADMIN_USER=other\nDATABASE_URL=override\nADMIN_PORT=8080");
    let config = load_admin_config_from(root.path(), &vars).unwrap();
    assert_eq!(config.username, "other");
    assert_eq!(config.database_url, "override");
    assert_eq!(config.port, 8080);
}

#[test]
fn admin_reports_missing_settings_and_rejects_out_of_range_ports() {
    let root = tempdir().unwrap();
    let mut vars = parse_env_content(ADMIN);
    vars.insert("DATABASE_URL".into(), "test".into());
    for key in [
        "ADMIN_USER",
        "ADMIN_PASSWORD_HASH",
        "SESSION_SECRET",
        "DATABASE_URL",
    ] {
        let mut incomplete = vars.clone();
        incomplete.remove(key);
        assert!(matches!(
            load_admin_config_from(root.path(), &incomplete),
            Err(AppConfigError::Missing(missing)) if missing == key
        ));
    }
    vars.insert("ADMIN_PORT".into(), "65536".into());
    assert!(matches!(
        load_admin_config_from(root.path(), &vars),
        Err(AppConfigError::Invalid {
            key: "ADMIN_PORT",
            ..
        })
    ));
}

#[test]
fn member_overrides_trim_values_and_allow_clearing_file_settings() {
    let root = tempdir().unwrap();
    fs::write(root.path().join(".env.members"), "A=file\nB=file\nC=file").unwrap();
    let vars = parse_env_content("A=' override '\nB=' '");
    let env = load_member_env_from(root.path(), &vars);
    assert_eq!(env.get("A").as_deref(), Some("override"));
    assert_eq!(env.get_or("B", "default"), "default");
    assert_eq!(env.get_or("C", "default"), "file");
    assert_eq!(env.get("D"), None);
    assert_eq!(
        env.as_map().get("A").map(String::as_str),
        Some(" override ")
    );
}
