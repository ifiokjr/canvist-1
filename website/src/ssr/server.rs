//! Axum router, security headers, cache policies, compression, static assets,
//! reverse proxy for `/v1/*`, and SSR 404 fallback.

use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::Path as AxumPath;
use axum::extract::Request;
use axum::extract::State;
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::http::header;
use axum::middleware::Next;
use axum::middleware::from_fn;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::any;
use axum::routing::get;
use leptoskit_axum::Readiness;
use tower_http::compression::CompressionLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

use crate::ssr::SiteState;
use crate::ssr::assets::FILM_STILL_DARK;
use crate::ssr::assets::FILM_STILL_LIGHT;
use crate::ssr::assets::FONT_BRICOLAGE;
use crate::ssr::assets::FONT_GEIST_BOX;
use crate::ssr::assets::FONT_GEIST_MONO;
use crate::ssr::assets::FONT_GEIST_SYMBOLS;
use crate::ssr::assets::ROBOTS_TXT;
use crate::ssr::pages::not_found::render_not_found;
use crate::ssr::proxy::proxy_cloud_handler;

const CACHE_HTML: &str = "public, max-age=300, must-revalidate";
const CACHE_ADMIN: &str = "no-store";
const CACHE_IMMUTABLE: &str = "public, max-age=31536000, immutable";
const CACHE_SHORT: &str = "public, max-age=3600";

/// Builds the full Axum router for `canvist-website`.
pub fn build_router(state: Arc<SiteState>, site_root: &Path, readiness: &Readiness) -> Router {
	let proxy_router = Router::new()
		.route("/v1/events", any(proxy_cloud_handler))
		.route("/v1/admin", any(proxy_cloud_handler))
		.route("/v1/admin/{*rest}", any(proxy_cloud_handler))
		.with_state(state.proxy.clone());

	let pkg_service = ServeDir::new(site_root.join("pkg"))
		.precompressed_br()
		.precompressed_gzip();

	Router::new()
		.route("/", get(landing_handler))
		.route("/pricing", get(pricing_handler))
		.route("/pricing/", get(pricing_handler))
		.route("/services", get(services_index_handler))
		.route("/services/", get(services_index_handler))
		.route("/services/{service}", get(service_detail_handler))
		.route("/services/{service}/", get(service_detail_handler))
		.route("/changelog", get(changelog_handler))
		.route("/changelog/", get(changelog_handler))
		.route("/playground", get(playground_handler))
		.route("/playground/", get(playground_handler))
		.route("/admin", get(admin_handler))
		.route("/admin/", get(admin_handler))
		.route("/docs", get(docs_root_handler))
		.route("/docs/", get(docs_root_handler))
		.route("/docs/search-index.json", get(docs_search_index_handler))
		.route("/docs/images/{*file}", get(docs_image_handler))
		.route("/docs/{*slug}", get(docs_slug_handler))
		.route("/llms.txt", get(llms_txt_handler))
		.route("/llms-full.txt", get(llms_full_txt_handler))
		.route("/sitemap.xml", get(sitemap_xml_handler))
		.route("/robots.txt", get(robots_txt_handler))
		.route("/404", get(explicit_not_found_handler))
		.route("/assets/fonts/{file}", get(font_handler))
		.route("/assets/film-still.png", get(film_still_light_handler))
		.route("/assets/film-still-dark.png", get(film_still_dark_handler))
		.route("/favicon.ico", get(brand_web_file_handler))
		.route("/favicon.svg", get(brand_web_file_handler))
		.route("/apple-touch-icon.png", get(brand_web_file_handler))
		.route("/icon-192.png", get(brand_web_file_handler))
		.route("/icon-512.png", get(brand_web_file_handler))
		.route("/icon-maskable-512.png", get(brand_web_file_handler))
		.route("/og-image.png", get(brand_web_file_handler))
		.route("/site.webmanifest", get(brand_web_file_handler))
		.nest_service(
			"/pkg",
			tower::ServiceBuilder::new()
				.layer(SetResponseHeaderLayer::overriding(
					header::CACHE_CONTROL,
					HeaderValue::from_static(CACHE_HTML),
				))
				.service(pkg_service),
		)
		.fallback(fallback_not_found_handler)
		.with_state(state)
		.merge(proxy_router)
		.merge(readiness.routes())
		.layer(from_fn(security_headers_middleware))
		.layer(CompressionLayer::new().br(true).gzip(true))
}

async fn security_headers_middleware(request: Request, next: Next) -> Response {
	let mut response = next.run(request).await;
	let headers = response.headers_mut();
	headers.insert(
		header::X_CONTENT_TYPE_OPTIONS,
		HeaderValue::from_static("nosniff"),
	);
	headers.insert(
		header::REFERRER_POLICY,
		HeaderValue::from_static("strict-origin-when-cross-origin"),
	);
	headers.insert(
		axum::http::HeaderName::from_static("permissions-policy"),
		HeaderValue::from_static("camera=(), geolocation=(), microphone=()"),
	);
	headers.insert(
		axum::http::HeaderName::from_static("cross-origin-opener-policy"),
		HeaderValue::from_static("same-origin"),
	);
	response
}

fn html_response(status: StatusCode, cache: &'static str, body: String) -> Response {
	Response::builder()
		.status(status)
		.header(header::CONTENT_TYPE, "text/html; charset=utf-8")
		.header(header::CACHE_CONTROL, cache)
		.body(Body::from(body))
		.unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn bytes_response(content_type: &'static str, cache: &'static str, bytes: Vec<u8>) -> Response {
	Response::builder()
		.status(StatusCode::OK)
		.header(header::CONTENT_TYPE, content_type)
		.header(header::CACHE_CONTROL, cache)
		.body(Body::from(bytes))
		.unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn landing_handler(State(site): State<Arc<SiteState>>) -> Response {
	html_response(StatusCode::OK, CACHE_HTML, site.landing_html.clone())
}

async fn pricing_handler(State(site): State<Arc<SiteState>>) -> Response {
	html_response(StatusCode::OK, CACHE_HTML, site.pricing_html.clone())
}

async fn services_index_handler(State(site): State<Arc<SiteState>>) -> Response {
	html_response(StatusCode::OK, CACHE_HTML, site.services_index_html.clone())
}

async fn service_detail_handler(
	State(site): State<Arc<SiteState>>,
	AxumPath(service): AxumPath<String>,
) -> Response {
	if let Some(html) = site.service_pages_html.get(&service) {
		return html_response(StatusCode::OK, CACHE_HTML, html.clone());
	}
	let missed = format!("/services/{service}");
	html_response(
		StatusCode::NOT_FOUND,
		CACHE_HTML,
		render_not_found(&site, &missed),
	)
}

async fn changelog_handler(State(site): State<Arc<SiteState>>) -> Response {
	html_response(StatusCode::OK, CACHE_HTML, site.changelog_html.clone())
}

async fn playground_handler(State(site): State<Arc<SiteState>>) -> Response {
	html_response(StatusCode::OK, CACHE_HTML, site.playground_html.clone())
}

async fn admin_handler(State(site): State<Arc<SiteState>>) -> Response {
	html_response(StatusCode::OK, CACHE_ADMIN, site.admin_html.clone())
}

async fn docs_root_handler(State(site): State<Arc<SiteState>>) -> Response {
	if let Some(html) = site.docs_pages_html.get("/docs") {
		return html_response(StatusCode::OK, CACHE_HTML, html.clone());
	}
	html_response(
		StatusCode::NOT_FOUND,
		CACHE_HTML,
		render_not_found(&site, "/docs"),
	)
}

async fn docs_slug_handler(
	State(site): State<Arc<SiteState>>,
	AxumPath(slug): AxumPath<String>,
) -> Response {
	let clean = slug.trim_matches('/');
	let route = if clean.is_empty() {
		"/docs".to_owned()
	} else {
		format!("/docs/{clean}")
	};
	if let Some(html) = site.docs_pages_html.get(&route) {
		return html_response(StatusCode::OK, CACHE_HTML, html.clone());
	}
	html_response(
		StatusCode::NOT_FOUND,
		CACHE_HTML,
		render_not_found(&site, &route),
	)
}

async fn docs_search_index_handler(State(site): State<Arc<SiteState>>) -> Response {
	bytes_response(
		"application/json; charset=utf-8",
		CACHE_SHORT,
		site.docs.search_index_json.as_bytes().to_vec(),
	)
}

async fn docs_image_handler(
	State(site): State<Arc<SiteState>>,
	AxumPath(file): AxumPath<String>,
) -> Response {
	let key = file.trim_start_matches('/');
	if let Some(asset) = site.brand.docs_images.get(key) {
		return bytes_response(asset.content_type, CACHE_SHORT, asset.bytes.clone());
	}
	StatusCode::NOT_FOUND.into_response()
}

async fn llms_txt_handler(State(site): State<Arc<SiteState>>) -> Response {
	bytes_response(
		"text/plain; charset=utf-8",
		CACHE_SHORT,
		site.docs.llms_txt.as_bytes().to_vec(),
	)
}

async fn llms_full_txt_handler(State(site): State<Arc<SiteState>>) -> Response {
	bytes_response(
		"text/plain; charset=utf-8",
		CACHE_SHORT,
		site.docs.llms_full_txt.as_bytes().to_vec(),
	)
}

async fn sitemap_xml_handler(State(site): State<Arc<SiteState>>) -> Response {
	bytes_response(
		"application/xml; charset=utf-8",
		CACHE_SHORT,
		site.sitemap_xml.as_bytes().to_vec(),
	)
}

async fn robots_txt_handler() -> Response {
	bytes_response(
		"text/plain; charset=utf-8",
		CACHE_SHORT,
		ROBOTS_TXT.as_bytes().to_vec(),
	)
}

async fn font_handler(AxumPath(file): AxumPath<String>) -> Response {
	let bytes: Option<&'static [u8]> = match file.as_str() {
		"bricolage-grotesque-subset.woff2" => Some(FONT_BRICOLAGE),
		"geist-mono-subset.woff2" => Some(FONT_GEIST_MONO),
		"geist-mono-box.woff2" => Some(FONT_GEIST_BOX),
		"geist-mono-symbols.woff2" => Some(FONT_GEIST_SYMBOLS),
		_ => None,
	};
	match bytes {
		Some(data) => bytes_response("font/woff2", CACHE_IMMUTABLE, data.to_vec()),
		None => StatusCode::NOT_FOUND.into_response(),
	}
}

async fn film_still_light_handler() -> Response {
	bytes_response("image/png", CACHE_IMMUTABLE, FILM_STILL_LIGHT.to_vec())
}

async fn film_still_dark_handler() -> Response {
	bytes_response("image/png", CACHE_IMMUTABLE, FILM_STILL_DARK.to_vec())
}

async fn brand_web_file_handler(State(site): State<Arc<SiteState>>, request: Request) -> Response {
	let name = request.uri().path().trim_start_matches('/');
	if let Some(asset) = site.brand.web_files.get(name) {
		return bytes_response(asset.content_type, CACHE_SHORT, asset.bytes.clone());
	}
	StatusCode::NOT_FOUND.into_response()
}

async fn explicit_not_found_handler(State(site): State<Arc<SiteState>>) -> Response {
	html_response(
		StatusCode::NOT_FOUND,
		CACHE_HTML,
		render_not_found(&site, "/404"),
	)
}

async fn fallback_not_found_handler(
	State(site): State<Arc<SiteState>>,
	request: Request,
) -> Response {
	let path = request.uri().path();
	html_response(
		StatusCode::NOT_FOUND,
		CACHE_HTML,
		render_not_found(&site, path),
	)
}
