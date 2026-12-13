//! Reverse proxy for `/v1/events`, `/v1/admin`, and `/v1/admin/*` to
//! `CANVIST_CLOUD_URL`, replacing Caddy's `reverse_proxy` directive so admin
//! session cookies stay first-party on `canvist.dev` with `Cache-Control: no-store`.

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::extract::Request;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::HeaderName;
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::http::header;
use axum::response::IntoResponse;
use axum::response::Response;

/// Maximum request body accepted by proxied `/v1/*` routes (1 MiB).
const MAX_PROXY_BODY: usize = 1024 * 1024;

/// Shared proxy state pointing at `canvist-cloud`.
#[derive(Clone, Debug)]
pub struct CloudProxy {
	client: reqwest::Client,
	upstream_origin: String,
	upstream_host: Option<String>,
}

impl CloudProxy {
	/// Build a reverse proxy targeting `upstream_origin` (e.g. `https://cloud.canvist.dev`).
	pub fn new(upstream_origin: &str) -> Self {
		let trimmed = upstream_origin.trim_end_matches('/').to_owned();
		let upstream_host = reqwest::Url::parse(&trimmed).ok().and_then(|url| {
			url.host_str().map(|host| {
				match url.port() {
					Some(port) => format!("{host}:{port}"),
					None => host.to_owned(),
				}
			})
		});
		let client = reqwest::Client::builder()
			.redirect(reqwest::redirect::Policy::none())
			.timeout(std::time::Duration::from_secs(30))
			.build()
			.unwrap_or_else(|_| reqwest::Client::new());
		Self {
			client,
			upstream_origin: trimmed,
			upstream_host,
		}
	}

	/// Build from `CANVIST_CLOUD_URL` (defaulting to `http://localhost:8080`).
	pub fn from_env() -> Self {
		let origin = std::env::var("CANVIST_CLOUD_URL")
			.ok()
			.filter(|value| !value.trim().is_empty())
			.unwrap_or_else(|| "http://localhost:8080".to_owned());
		Self::new(&origin)
	}

	/// Forward one Axum request to `canvist-cloud`, preserving cookies and headers.
	pub async fn forward(&self, request: Request, peer_ip: Option<String>) -> Response {
		let method = request.method().clone();
		let path_and_query = request
			.uri()
			.path_and_query()
			.map_or("/", axum::http::uri::PathAndQuery::as_str);
		let target_url = format!("{}{path_and_query}", self.upstream_origin);

		let incoming_headers = request.headers().clone();
		let Ok(body_bytes) = axum::body::to_bytes(request.into_body(), MAX_PROXY_BODY).await else {
			return (
				StatusCode::PAYLOAD_TOO_LARGE,
				[(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))],
				"{\"error\":{\"code\":\"payload_too_large\",\"message\":\"Request body is too \
				 large\"}}",
			)
				.into_response();
		};

		let Ok(req_method) = reqwest::Method::from_bytes(method.as_str().as_bytes()) else {
			return StatusCode::BAD_REQUEST.into_response();
		};
		let mut outbound = self.client.request(req_method, &target_url);

		for (name, value) in &incoming_headers {
			if should_skip_request_header(name) {
				continue;
			}
			outbound = outbound.header(name.as_str(), value.as_bytes());
		}
		if let Some(host) = &self.upstream_host {
			outbound = outbound.header("host", host.as_str());
		}
		if let Some(forwarded) = build_forwarded_for(&incoming_headers, peer_ip.as_deref()) {
			outbound = outbound.header("x-forwarded-for", forwarded);
		}
		if !body_bytes.is_empty() {
			outbound = outbound.body(body_bytes);
		}

		let upstream = match outbound.send().await {
			Ok(resp) => resp,
			Err(err) => {
				tracing::warn!(error = %err, url = %target_url, "upstream canvist-cloud proxy error");
				return Response::builder()
					.status(StatusCode::BAD_GATEWAY)
					.header(header::CONTENT_TYPE, "application/json")
					.header(header::CACHE_CONTROL, "no-store")
					.body(Body::from(
						r#"{"error":{"code":"upstream_unavailable","message":"canvist Cloud is unreachable"}}"#,
					))
					.unwrap_or_else(|_| StatusCode::BAD_GATEWAY.into_response());
			}
		};

		let status =
			StatusCode::from_u16(upstream.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
		let upstream_headers = upstream.headers().clone();
		let resp_bytes = upstream.bytes().await.unwrap_or_default();

		let mut response = Response::builder().status(status);
		for (name, value) in &upstream_headers {
			if should_skip_response_header(name.as_str()) {
				continue;
			}
			if let (Ok(h_name), Ok(h_val)) = (
				HeaderName::from_bytes(name.as_str().as_bytes()),
				HeaderValue::from_bytes(value.as_bytes()),
			) {
				response = response.header(h_name, h_val);
			}
		}
		response = response.header(header::CACHE_CONTROL, "no-store");
		response
			.body(Body::from(resp_bytes))
			.unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
	}
}

fn should_skip_request_header(name: &HeaderName) -> bool {
	matches!(
		name.as_str(),
		"host"
			| "connection"
			| "keep-alive"
			| "proxy-authenticate"
			| "proxy-authorization"
			| "te"
			| "trailer"
			| "transfer-encoding"
			| "upgrade"
			| "content-length"
			| "x-forwarded-for"
	)
}

fn should_skip_response_header(name: &str) -> bool {
	matches!(
		name,
		"connection"
			| "keep-alive"
			| "proxy-authenticate"
			| "proxy-authorization"
			| "te"
			| "trailer"
			| "transfer-encoding"
			| "upgrade"
			| "content-length"
			| "cache-control"
	)
}

fn build_forwarded_for(headers: &HeaderMap, peer_ip: Option<&str>) -> Option<String> {
	let existing = headers
		.get("x-forwarded-for")
		.and_then(|value| value.to_str().ok())
		.map(str::trim)
		.filter(|value| !value.is_empty());
	match (existing, peer_ip) {
		(Some(prev), Some(peer)) => Some(format!("{prev}, {peer}")),
		(Some(prev), None) => Some(prev.to_owned()),
		(None, Some(peer)) => Some(peer.to_owned()),
		(None, None) => None,
	}
}

/// Axum handler forwarding `/v1/events`, `/v1/admin`, and `/v1/admin/*` to `canvist-cloud`.
pub async fn proxy_cloud_handler(State(proxy): State<CloudProxy>, request: Request) -> Response {
	let peer_ip = request
		.extensions()
		.get::<ConnectInfo<SocketAddr>>()
		.map(|ConnectInfo(addr)| addr.ip().to_string());
	proxy.forward(request, peer_ip).await
}
