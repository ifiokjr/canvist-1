//! End-to-end Axum router and full-repository content integration tests for
//! `canvist_website`.
//!
//! Loads the real repository docs (`docs/src/**/*.md`, `crates/*/readme.md`,
//! `packages/*/readme.md`), brand assets, performance budgets, and changelogs,
//! then exercises every HTTP route, static asset, feed, security header, 404
//! nearest-route recovery, health probe, and `/v1/*` reverse proxy.

#![cfg(feature = "ssr")]

use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::Request;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::IntoResponse;
use axum::routing::any;
use canvist_website::data::search::SearchIndexEntry;
use canvist_website::data::search::search_entries;
use canvist_website::ssr::SiteState;
use canvist_website::ssr::proxy::CloudProxy;
use canvist_website::ssr::server::build_router;
use leptoskit_axum::Readiness;
use tower::ServiceExt as _;

fn repo_root() -> PathBuf {
	let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
	manifest
		.parent()
		.expect("website/ lives directly inside the repository root")
		.to_path_buf()
}

fn site_root() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("dist")
}

fn load_real_site(proxy: CloudProxy) -> Arc<SiteState> {
	let root = repo_root();
	let dist = site_root();
	Arc::new(
		SiteState::load(&root, &dist, "https://canvist.dev".to_owned(), proxy)
			.expect("SiteState::load should parse and render every real repo document"),
	)
}

async fn get(app: &Router, uri: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
	let request = Request::builder()
		.method(Method::GET)
		.uri(uri)
		.body(Body::empty())
		.expect("valid request");
	let response = app.clone().oneshot(request).await.expect("oneshot ok");
	let status = response.status();
	let headers = response.headers().clone();
	let bytes = axum::body::to_bytes(response.into_body(), 16 * 1024 * 1024)
		.await
		.expect("read body")
		.to_vec();
	(status, headers, bytes)
}

fn assert_security_headers(headers: &axum::http::HeaderMap, route: &str) {
	assert_eq!(
		headers.get(header::X_CONTENT_TYPE_OPTIONS),
		Some(&HeaderValue::from_static("nosniff")),
		"{route}: missing X-Content-Type-Options"
	);
	assert_eq!(
		headers.get(header::REFERRER_POLICY),
		Some(&HeaderValue::from_static("strict-origin-when-cross-origin")),
		"{route}: missing Referrer-Policy"
	);
	assert!(
		headers.get("permissions-policy").is_some(),
		"{route}: missing Permissions-Policy"
	);
	assert_eq!(
		headers.get("cross-origin-opener-policy"),
		Some(&HeaderValue::from_static("same-origin")),
		"{route}: missing Cross-Origin-Opener-Policy"
	);
}

#[tokio::test]
async fn loads_every_repo_doc_and_renders_all_primary_routes() {
	let site = load_real_site(CloudProxy::new("http://127.0.0.1:1"));
	assert!(
		site.docs.routes.len() >= 70,
		"expected all repo docs and crate/package readmes, got {}",
		site.docs.routes.len()
	);
	assert_eq!(
		site.docs.routes.len(),
		site.docs_pages_html.len(),
		"every docs route must have pre-rendered HTML"
	);

	let readiness = Readiness::new();
	let check = readiness.check("content");
	check.pass();
	let app = build_router(Arc::clone(&site), &site_root(), &readiness);

	// 1. Landing page
	let (status, headers, body) = get(&app, "/").await;
	assert_eq!(status, StatusCode::OK);
	assert_security_headers(&headers, "/");
	let html = String::from_utf8(body).expect("utf-8");
	assert!(html.starts_with("<!doctype html>"));
	assert!(
		html.contains("canvist-lockup"),
		"Wet Caret SVG lockup missing"
	);
	assert!(html.contains("cv-doc"), "SSR EveryPixel document missing");
	assert!(html.contains(r#"data-lk-island="PixelDemo""#));
	assert!(html.contains(r#"data-lk-island="Everywhere""#));
	assert!(html.contains(r#"data-lk-island="Together""#));
	assert!(html.contains(r#"data-lk-island="SiteChrome""#));

	// 2. Pricing page
	let (status, headers, body) = get(&app, "/pricing").await;
	assert_eq!(status, StatusCode::OK);
	assert_security_headers(&headers, "/pricing");
	let html = String::from_utf8(body).expect("utf-8");
	assert!(html.contains(r#"data-lk-island="Pricing""#));
	assert!(
		html.contains("25,000"),
		"default 25,000 MAD SSR state missing"
	);
	assert!(html.contains("Builder"));

	// 3. Services index & detail pages
	for path in [
		"/services",
		"/services/sync",
		"/services/convert",
		"/services/history",
	] {
		let (status, headers, body) = get(&app, path).await;
		assert_eq!(status, StatusCode::OK, "{path}");
		assert_security_headers(&headers, path);
		let html = String::from_utf8(body).expect("utf-8");
		assert!(html.contains("<main"), "{path} missing <main>");
	}

	// 4. Changelog page
	let (status, headers, body) = get(&app, "/changelog").await;
	assert_eq!(status, StatusCode::OK);
	assert_security_headers(&headers, "/changelog");
	let html = String::from_utf8(body).expect("utf-8");
	assert!(html.contains("Changelog"));

	// 5. Playground page
	let (status, headers, body) = get(&app, "/playground").await;
	assert_eq!(status, StatusCode::OK);
	assert_security_headers(&headers, "/playground");
	let html = String::from_utf8(body).expect("utf-8");
	assert!(html.contains(r#"data-lk-island="Playground""#));
	assert!(html.contains("StarterKit"));
	assert!(
		html.contains("mathematics"),
		"extra extensions should be listed"
	);

	// 6. Admin console: private, no-store, noindex, no analytics beacon
	let (status, headers, body) = get(&app, "/admin").await;
	assert_eq!(status, StatusCode::OK);
	assert_security_headers(&headers, "/admin");
	assert_eq!(
		headers.get(header::CACHE_CONTROL),
		Some(&HeaderValue::from_static("no-store"))
	);
	let html = String::from_utf8(body).expect("utf-8");
	assert!(html.contains("noindex, nofollow"));
	assert!(html.contains(r#"data-lk-island="AdminConsole""#));
	assert!(
		!html.contains(r#"data-lk-island="SiteChrome""#),
		"/admin must not mount the public analytics island"
	);

	// 7. Sample real docs pages (overview, guide, extensions, crate readme, package readme)
	for path in [
		"/docs",
		"/docs/quick-start",
		"/docs/guides/performance",
		"/docs/extensions",
		"/docs/crates/canvist",
		"/docs/packages/canvist-web",
	] {
		let (status, headers, body) = get(&app, path).await;
		assert_eq!(
			status,
			StatusCode::OK,
			"{path} should exist in real repo docs"
		);
		assert_security_headers(&headers, path);
		let html = String::from_utf8(body).expect("utf-8");
		assert!(html.contains(r#"data-lk-island="DocsPage""#), "{path}");
		assert!(html.contains("docs-sidebar"), "{path}");
	}

	// 8. Every discovered docs route responds 200 OK
	for route in &site.docs.routes {
		let (status, _, body) = get(&app, route).await;
		assert_eq!(status, StatusCode::OK, "docs route {route} failed");
		assert!(!body.is_empty(), "docs route {route} rendered empty body");
	}
}

#[tokio::test]
async fn serves_search_index_feeds_assets_and_health_probes() {
	let site = load_real_site(CloudProxy::new("http://127.0.0.1:1"));
	let readiness = Readiness::new();
	let check = readiness.check("content");
	check.pass();
	let app = build_router(Arc::clone(&site), &site_root(), &readiness);

	// Search index JSON parses cleanly and returns results
	let (status, _, body) = get(&app, "/docs/search-index.json").await;
	assert_eq!(status, StatusCode::OK);
	let entries: Vec<SearchIndexEntry> =
		serde_json::from_slice(&body).expect("valid search-index.json");
	assert!(entries.len() >= 70);
	let hits = search_entries("performance", &entries);
	assert!(!hits.is_empty(), "search for 'performance' should match");
	assert!(
		hits[0].url.starts_with("/docs/guides/performance"),
		"expected performance guide hit, got {}",
		hits[0].url
	);

	// LLM text feeds
	for feed in ["/llms.txt", "/llms-full.txt"] {
		let (status, headers, body) = get(&app, feed).await;
		assert_eq!(status, StatusCode::OK, "{feed}");
		assert!(
			headers
				.get(header::CONTENT_TYPE)
				.and_then(|v| v.to_str().ok())
				.is_some_and(|ct| ct.contains("text/plain")),
			"{feed} should be text/plain"
		);
		let text = String::from_utf8(body).expect("utf-8");
		assert!(text.contains("https://canvist.dev/docs"), "{feed}");
	}

	// Sitemap excludes /admin and /404
	let (status, _, body) = get(&app, "/sitemap.xml").await;
	assert_eq!(status, StatusCode::OK);
	let xml = String::from_utf8(body).expect("utf-8");
	assert!(xml.contains("https://canvist.dev/pricing"));
	assert!(xml.contains("https://canvist.dev/docs/quick-start"));
	assert!(!xml.contains("/admin"), "sitemap must exclude /admin");
	assert!(!xml.contains("/404"), "sitemap must exclude /404");

	// Static brand assets, fonts, film stills, robots.txt, and docs images
	for asset in [
		"/robots.txt",
		"/favicon.svg",
		"/favicon.ico",
		"/og-image.png",
		"/site.webmanifest",
		"/assets/fonts/bricolage-grotesque-subset.woff2",
		"/assets/fonts/geist-mono-subset.woff2",
		"/assets/film-still.png",
		"/assets/film-still-dark.png",
		"/docs/images/editor-panel.webp",
	] {
		let (status, _, body) = get(&app, asset).await;
		assert_eq!(status, StatusCode::OK, "asset {asset} should return 200");
		assert!(!body.is_empty(), "asset {asset} should be non-empty");
	}

	// Uncompressed PNG source in docs/src/images is intentionally excluded
	let (status, ..) = get(&app, "/docs/images/editor.png").await;
	assert_eq!(status, StatusCode::NOT_FOUND);

	// Health & readiness probes
	let (status, ..) = get(&app, "/healthz").await;
	assert_eq!(status, StatusCode::OK);
	let (status, ..) = get(&app, "/readyz").await;
	assert_eq!(status, StatusCode::OK);

	check.fail();
	let (status, ..) = get(&app, "/readyz").await;
	assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn not_found_offers_nearest_route_and_extension_anchor_recovery() {
	let site = load_real_site(CloudProxy::new("http://127.0.0.1:1"));
	let readiness = Readiness::new();
	let check = readiness.check("content");
	check.pass();
	let app = build_router(Arc::clone(&site), &site_root(), &readiness);

	// Typo recovery -> suggests /pricing
	let (status, _, body) = get(&app, "/pricng").await;
	assert_eq!(status, StatusCode::NOT_FOUND);
	let html = String::from_utf8(body).expect("utf-8");
	assert!(
		html.contains(r#"href="/pricing""#),
		"expected /pricing suggestion"
	);

	// Extension anchor recovery -> suggests /docs/extensions#table
	let (status, _, body) = get(&app, "/docs/extensions/tables").await;
	assert_eq!(status, StatusCode::NOT_FOUND);
	let html = String::from_utf8(body).expect("utf-8");
	assert!(
		html.contains("/docs/extensions#table"),
		"expected /docs/extensions#table suggestion"
	);

	// Unknown path -> still returns 404 page cleanly
	let (status, _, body) = get(&app, "/completely-unknown-route-xyz").await;
	assert_eq!(status, StatusCode::NOT_FOUND);
	let html = String::from_utf8(body).expect("utf-8");
	assert!(html.contains("404"));
}

#[tokio::test]
async fn proxies_v1_events_and_admin_endpoints_with_cookies_and_no_store() {
	let mock_upstream = Router::new().fallback(any(|req: Request| {
		async move {
			let method = req.method().as_str().to_owned();
			let uri = req.uri().to_string();
			let cookie = req
				.headers()
				.get(header::COOKIE)
				.and_then(|v| v.to_str().ok())
				.unwrap_or("")
				.to_owned();
			let xff = req
				.headers()
				.get("x-forwarded-for")
				.and_then(|v| v.to_str().ok())
				.unwrap_or("")
				.to_owned();
			let body_bytes = axum::body::to_bytes(req.into_body(), 1024 * 64)
				.await
				.unwrap_or_default();
			let body_str = String::from_utf8_lossy(&body_bytes).into_owned();

			let payload = serde_json::json!({
				"method": method,
				"uri": uri,
				"cookie": cookie,
				"xff": xff,
				"body": body_str,
			});

			(
				StatusCode::OK,
				[
					(header::CONTENT_TYPE, "application/json"),
					(
						header::SET_COOKIE,
						"canvist_admin=test-session; Path=/; HttpOnly",
					),
				],
				payload.to_string(),
			)
				.into_response()
		}
	}));

	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind mock upstream");
	let addr = listener.local_addr().expect("local addr");
	let upstream_handle = tokio::spawn(async move {
		let _ = axum::serve(listener, mock_upstream).await;
	});

	let site = load_real_site(CloudProxy::new(&format!("http://{addr}")));
	let readiness = Readiness::new();
	let check = readiness.check("content");
	check.pass();
	let app = build_router(Arc::clone(&site), &site_root(), &readiness);

	// POST /v1/events
	let events_req = Request::builder()
		.method(Method::POST)
		.uri("/v1/events")
		.header(header::CONTENT_TYPE, "application/json")
		.header("x-forwarded-for", "203.0.113.42")
		.body(Body::from(r#"{"type":"pageview","path":"/"}"#))
		.expect("request");
	let resp = app.clone().oneshot(events_req).await.expect("proxy ok");
	assert_eq!(resp.status(), StatusCode::OK);
	assert_eq!(
		resp.headers().get(header::CACHE_CONTROL),
		Some(&HeaderValue::from_static("no-store"))
	);
	let json: serde_json::Value = serde_json::from_slice(
		&axum::body::to_bytes(resp.into_body(), 64 * 1024)
			.await
			.expect("body"),
	)
	.expect("json");
	assert_eq!(json["method"], "POST");
	assert_eq!(json["uri"], "/v1/events");
	assert_eq!(json["xff"], "203.0.113.42");
	assert_eq!(json["body"], r#"{"type":"pageview","path":"/"}"#);

	// GET /v1/admin/analytics?days=30 preserves query string, Cookie, and Set-Cookie
	let admin_req = Request::builder()
		.method(Method::GET)
		.uri("/v1/admin/analytics?days=30")
		.header(header::COOKIE, "canvist_admin=existing")
		.body(Body::empty())
		.expect("request");
	let resp = app.clone().oneshot(admin_req).await.expect("proxy ok");
	assert_eq!(resp.status(), StatusCode::OK);
	assert_eq!(
		resp.headers().get(header::CACHE_CONTROL),
		Some(&HeaderValue::from_static("no-store"))
	);
	assert!(
		resp.headers()
			.get(header::SET_COOKIE)
			.and_then(|v| v.to_str().ok())
			.is_some_and(|c| c.contains("canvist_admin=test-session")),
		"Set-Cookie should pass through from canvist-cloud"
	);
	let json: serde_json::Value = serde_json::from_slice(
		&axum::body::to_bytes(resp.into_body(), 64 * 1024)
			.await
			.expect("body"),
	)
	.expect("json");
	assert_eq!(json["method"], "GET");
	assert_eq!(json["uri"], "/v1/admin/analytics?days=30");
	assert_eq!(json["cookie"], "canvist_admin=existing");

	upstream_handle.abort();
}
