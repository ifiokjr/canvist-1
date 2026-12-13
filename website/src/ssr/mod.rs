//! Server-side rendering, content loading, reverse proxy, and Axum router.

pub mod assets;
pub mod budgets;
pub mod changelog;
pub mod docs;
pub mod layout;
pub mod pages;
pub mod pixel_render;
pub mod proxy;
pub mod server;

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

use assets::BrandAssets;
use budgets::load_keystroke_budget_text;
use changelog::ChangelogData;
use docs::DocsSite;
use pages::admin::render_admin_page;
use pages::changelog::render_changelog_page;
use pages::docs::render_docs_page;
use pages::landing::LandingData;
use pages::landing::render_landing_page;
use pages::playground::render_playground_page;
use pages::pricing::render_pricing_page;
use pages::services::render_service_detail;
use pages::services::render_services_index;
use pages::sitemap::render_sitemap_xml;
use pixel_render::render_pixel_document;
use proxy::CloudProxy;

use crate::data::playground::build_extension_catalog;
use crate::data::services::SERVICES;

/// Complete in-memory website state loaded once before readiness passes.
pub struct SiteState {
	pub origin: String,
	pub brand: BrandAssets,
	pub docs: DocsSite,
	pub proxy: CloudProxy,
	/// Every known `(route, title)` pair used by 404 nearest-route recovery.
	pub all_routes: Vec<(String, String)>,
	/// H3 `(anchor, title)` pairs from `docs/src/extensions/readme.md`.
	pub extension_anchors: Vec<(String, String)>,
	/// Pre-rendered HTML strings for every static/content page.
	pub landing_html: String,
	pub pricing_html: String,
	pub services_index_html: String,
	pub service_pages_html: HashMap<String, String>,
	pub changelog_html: String,
	pub playground_html: String,
	pub admin_html: String,
	pub docs_pages_html: HashMap<String, String>,
	pub sitemap_xml: String,
}

impl SiteState {
	/// Loads all repository content from `content_root` and pre-renders every
	/// HTML, XML, JSON, and text response into memory.
	pub fn load(
		content_root: &Path,
		site_root: &Path,
		origin: String,
		proxy: CloudProxy,
	) -> Result<Self, String> {
		let brand = BrandAssets::load(content_root)?;
		let docs = DocsSite::load(content_root, &origin)?;
		let changelog = ChangelogData::load(content_root)?;
		let keystroke_today = load_keystroke_budget_text(content_root)?;
		let pixel = render_pixel_document()?;
		let wasm_note = measure_wasm_note(site_root);
		let (starter_kit, extras) = build_extension_catalog();

		let landing_html = render_landing_page(
			&LandingData {
				keystroke_today: &keystroke_today,
				pixel: &pixel,
				wasm_note: &wasm_note,
			},
			&origin,
			&brand,
		);
		let pricing_html = render_pricing_page(&origin, &brand);
		let services_index_html = render_services_index(&origin, &brand);

		let mut service_pages_html = HashMap::with_capacity(SERVICES.len());
		for (index, service) in SERVICES.iter().enumerate() {
			service_pages_html.insert(
				service.id.to_owned(),
				render_service_detail(index, service, &docs, &origin, &brand),
			);
		}

		let changelog_html = render_changelog_page(&changelog, &origin, &brand);
		let playground_html = render_playground_page(&starter_kit, &extras, &origin, &brand);
		let admin_html = render_admin_page(&origin, &brand);

		let mut docs_pages_html = HashMap::with_capacity(docs.pages_by_route.len());
		for (route, page) in &docs.pages_by_route {
			docs_pages_html.insert(
				route.clone(),
				render_docs_page(page, &docs.nav, &origin, &brand),
			);
		}

		let sitemap_xml = render_sitemap_xml(&origin, &docs.routes);

		let mut all_routes: Vec<(String, String)> = vec![
			("/".to_owned(), "canvist".to_owned()),
			("/pricing".to_owned(), "Pricing".to_owned()),
			("/services".to_owned(), "Services".to_owned()),
			("/changelog".to_owned(), "Changelog".to_owned()),
			("/playground".to_owned(), "Playground".to_owned()),
		];
		for service in SERVICES {
			all_routes.push((
				format!("/services/{}", service.id),
				format!("canvist {}", service.name),
			));
		}
		for route in &docs.routes {
			if let Some(page) = docs.pages_by_route.get(route) {
				all_routes.push((route.clone(), page.link.title.clone()));
			}
		}

		let extension_anchors = docs.extension_anchors.clone();

		Ok(Self {
			origin,
			brand,
			docs,
			proxy,
			all_routes,
			extension_anchors,
			landing_html,
			pricing_html,
			services_index_html,
			service_pages_html,
			changelog_html,
			playground_html,
			admin_html,
			docs_pages_html,
			sitemap_xml,
		})
	}
}

/// Resolves the directory containing `docs/src/SUMMARY.md` and `assets/brand/`.
pub fn resolve_content_root() -> PathBuf {
	if let Ok(env_root) = std::env::var("CANVIST_CONTENT_ROOT")
		&& !env_root.trim().is_empty()
	{
		return PathBuf::from(env_root);
	}
	let candidates = [
		PathBuf::from("/app/content"),
		PathBuf::from("."),
		PathBuf::from(".."),
	];
	for candidate in candidates {
		if candidate.join("docs/src/SUMMARY.md").is_file() {
			return candidate;
		}
	}
	PathBuf::from(".")
}

/// Resolves the directory containing the built `pkg/` Wasm assets.
pub fn resolve_site_root() -> PathBuf {
	if let Ok(env_root) = std::env::var("LEPTOSKIT_SITE_ROOT")
		&& !env_root.trim().is_empty()
	{
		return PathBuf::from(env_root);
	}
	let candidates = [
		PathBuf::from("/app/dist"),
		PathBuf::from("dist"),
		PathBuf::from("website/dist"),
	];
	for candidate in candidates {
		if candidate.join("pkg").is_dir() {
			return candidate;
		}
	}
	PathBuf::from("dist")
}

/// Resolves the canonical public origin (defaults to `https://canvist.dev`).
pub fn resolve_origin() -> String {
	for var in ["CANVIST_SITE_ORIGIN", "SITE_URL", "LEPTOSKIT_PUBLIC_ORIGIN"] {
		if let Ok(value) = std::env::var(var) {
			let trimmed = value.trim().trim_end_matches('/');
			if !trimmed.is_empty() {
				return trimmed.to_owned();
			}
		}
	}
	"https://canvist.dev".to_owned()
}

fn measure_wasm_note(site_root: &Path) -> String {
	let pkg = site_root.join("pkg");
	let gz = pkg.join("canvist_website_bg.wasm.gz");
	if let Ok(meta) = fs::metadata(&gz) {
		let kb = ((meta.len() + 5_120) / 10_240) * 10;
		return format!("About {kb} KB of WebAssembly");
	}
	let br = pkg.join("canvist_website_bg.wasm.br");
	if let Ok(meta) = fs::metadata(&br) {
		let kb = ((meta.len() + 5_120) / 10_240) * 10;
		return format!("About {kb} KB of WebAssembly");
	}
	"Runs natively in WebAssembly".to_owned()
}
