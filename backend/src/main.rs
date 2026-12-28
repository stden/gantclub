#![forbid(unsafe_code)]

use std::{io::Write, net::SocketAddr, path::PathBuf};

use dara_service::{init_tracing, shutdown_signal};
use gantclub_backend::{
    build_app_with_sync,
    config::{current_env_map, load_admin_config_from, load_member_env_from},
    db::{connect_pool, init_schema},
    store::ContentStore,
};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();
    let root_dir = match std::env::var("GANTCLUB_ROOT") {
        Ok(v) => PathBuf::from(v),
        Err(_) => PathBuf::from("."),
    };
    let env_map = current_env_map();
    let config = load_admin_config_from(&root_dir, &env_map)?;
    let member_env = load_member_env_from(&root_dir, &env_map);

    let pool = connect_pool(&config.database_url).await?;
    init_schema(&pool).await?;

    let upload_dir = root_dir.join("static").join("images").join("events");
    let store = ContentStore::new(pool.clone(), root_dir.clone(), upload_dir);

    let bind_addr = SocketAddr::from(([127, 0, 0, 1], config.port));
    let listener = TcpListener::bind(bind_addr).await?;
    let bound_port = listener
        .local_addr()
        .expect("bound TCP listener has local address")
        .port();

    let (app, fienta_sync) =
        build_app_with_sync(config, &member_env, store, pool, root_dir, bound_port, None);
    fienta_sync.spawn_background();
    println!("GANT Club Admin listening on http://127.0.0.1:{bound_port}/admin/");
    let _ = std::io::stdout().flush();

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("axum serve exited with I/O error");
    Ok(())
}
