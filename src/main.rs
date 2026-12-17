mod auth;
mod config;
mod fsutil;
mod handlers;
mod ratelimit;
mod state;

use std::net::SocketAddr;

use axum::{
    routing::{get, post},
    Router,
};
use tower_http::{services::ServeDir, trace::TraceLayer};

use crate::{config::Config, handlers::security_headers, state::AppState};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "explorer=info,tower_http=info".into()),
        )
        .init();

    let cfg = match Config::from_env() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("configuration error: {e}");
            std::process::exit(1);
        }
    };

    // Fail fast if the data directory is not usable.
    if let Err(e) = std::fs::canonicalize(&cfg.data_dir) {
        eprintln!(
            "EXPLORER_DATA ({}) is not accessible: {e}",
            cfg.data_dir.display()
        );
        std::process::exit(1);
    }

    let state = AppState::new(cfg.clone());
    let bind: SocketAddr = cfg.bind;

    let app = Router::new()
        .route("/login", post(handlers::login))
        .route("/logout", post(handlers::logout).get(handlers::logout))
        .route("/_payload", get(handlers::payload_root))
        .route("/_payload/", get(handlers::payload_root))
        .route("/_payload/{*path}", get(handlers::payload))
        // Built assets are static files served directly.
        .nest_service("/assets", ServeDir::new("./dist/assets"))
        // Everything else: auth-gated file/dir serving or SPA pages.
        .fallback(handlers::serve_path)
        .with_state(state)
        .layer(axum::middleware::from_fn(
            |req: axum::http::Request<axum::body::Body>, next: axum::middleware::Next| async move {
                let res = next.run(req).await;
                Ok::<_, std::convert::Infallible>(security_headers(res))
            },
        ))
        .layer(TraceLayer::new_for_http());

    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .unwrap_or_else(|e| {
            eprintln!("failed to bind {bind}: {e}");
            std::process::exit(1);
        });

    tracing::info!("explorer listening on http://{bind}");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}

async fn shutdown_signal() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler")
            .recv()
            .await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}
