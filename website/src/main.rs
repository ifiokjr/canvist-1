//! Production HTTP server binary for `canvist-website` on `LeptosKit` Cloud.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use canvist_website::ssr::SiteState;
use canvist_website::ssr::proxy::CloudProxy;
use canvist_website::ssr::resolve_content_root;
use canvist_website::ssr::resolve_origin;
use canvist_website::ssr::resolve_site_root;
use canvist_website::ssr::server::build_router;
use leptoskit_axum::GracefulShutdown;
use leptoskit_axum::Readiness;
use leptoskit_axum::serve_listener_with;
use leptoskit_axum::tokio;

fn init_tracing() {
	let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
		.unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
	let json = std::env::var("CANVIST_LOG_FORMAT")
		.ok()
		.is_some_and(|v| v.eq_ignore_ascii_case("json"));
	if json {
		tracing_subscriber::fmt()
			.with_env_filter(env_filter)
			.json()
			.init();
	} else {
		tracing_subscriber::fmt().with_env_filter(env_filter).init();
	}
}

fn bind_address() -> Result<SocketAddr, String> {
	if let Ok(addr) = std::env::var("LEPTOSKIT_SITE_ADDR")
		&& !addr.trim().is_empty()
	{
		return addr
			.parse()
			.map_err(|err| format!("invalid LEPTOSKIT_SITE_ADDR `{addr}`: {err}"));
	}
	let port: u16 = std::env::var("PORT")
		.ok()
		.and_then(|v| v.parse().ok())
		.unwrap_or(8080);
	Ok(SocketAddr::from(([0, 0, 0, 0], port)))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
	init_tracing();

	let content_root = resolve_content_root();
	let site_root = resolve_site_root();
	let origin = resolve_origin();
	let proxy = CloudProxy::from_env();
	let addr = bind_address()?;

	let readiness = Readiness::new();
	let content_check = readiness.check("content");

	let state = Arc::new(
		SiteState::load(&content_root, &site_root, origin.clone(), proxy)
			.map_err(|err| format!("failed to load website content: {err}"))?,
	);
	let docs_count = state.docs.pages_by_route.len();
	let images_count = state.brand.docs_images.len();

	let app = build_router(state, &site_root, &readiness);
	let listener = tokio::net::TcpListener::bind(addr).await?;
	let local_addr = listener.local_addr()?;

	content_check.pass();
	tracing::info!(
		%local_addr,
		%origin,
		content_root = %content_root.display(),
		site_root = %site_root.display(),
		docs_count,
		images_count,
		"canvist-website ready"
	);

	let shutdown = GracefulShutdown::new()
		.readiness(&readiness)
		.drain_delay(Duration::from_secs(5));

	serve_listener_with(listener, app, shutdown).await?;
	Ok(())
}
