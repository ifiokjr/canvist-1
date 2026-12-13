//! Shared HTML document shell (`Base`), header (`SiteHeader`), footer
//! (`SiteFooter`), and theme toggle (`ThemeToggle`) built with
//! `leptoskit_web::html`.

use leptoskit_web::ShellOptions;
use leptoskit_web::html::*;

use crate::ssr::assets::BrandAssets;
use crate::ssr::assets::GITHUB_MARK_PATH;
use crate::ssr::assets::GITHUB_URL;
use crate::ssr::assets::LOCKUP_USE;
use crate::ssr::assets::base_css;

/// Page-level metadata and asset preloads passed into [`render_base_page`].
pub struct PageMeta<'a> {
	pub title: &'a str,
	pub description: &'a str,
	pub path: &'a str,
	pub origin: &'a str,
	pub preload_mono: bool,
	pub skip_target: &'a str,
	/// `None` = indexable (emits canonical + og:url); `Some("noindex")` or `Some("noindex, nofollow")`.
	pub robots: Option<&'a str>,
	/// Whether first-party analytics + copy-button mount runs on this page.
	pub analytics: bool,
	/// Page-specific CSS inlined in `<head>` (matching Astro's zero-FOUC inline stylesheets).
	pub page_css: &'a str,
	/// Extra `<head>` elements (font preloads, per-page glyph CSS, docs-js bootstrap).
	pub extra_head: Vec<HtmlNode>,
	/// Whether this page includes `<lk-island>` elements requiring Wasm hydration.
	pub needs_wasm: bool,
}

impl<'a> PageMeta<'a> {
	/// Default indexable page metadata for `path`.
	pub fn new(title: &'a str, description: &'a str, path: &'a str, origin: &'a str) -> Self {
		Self {
			title,
			description,
			path,
			origin,
			preload_mono: false,
			skip_target: "#main",
			robots: None,
			analytics: true,
			page_css: "",
			extra_head: Vec::new(),
			needs_wasm: true,
		}
	}
}

/// Normalize a route path (`/` or `/docs/...` without trailing slash).
pub fn normalize_route_path(path: &str) -> String {
	let trimmed = path.trim_end_matches('/');
	if trimmed.is_empty() {
		"/".to_owned()
	} else {
		trimmed.to_owned()
	}
}

fn canonical_url(origin: &str, path: &str) -> String {
	let base = origin.trim_end_matches('/');
	let clean = normalize_route_path(path);
	if clean == "/" {
		format!("{base}/")
	} else {
		format!("{base}{clean}")
	}
}

/// Build the full HTML5 document string for a route using `leptoskit_web::html`.
pub fn render_base_page(
	meta: &PageMeta<'_>,
	brand: &BrandAssets,
	body_content: HtmlNode,
) -> String {
	let full_title = if meta.title == "canvist" {
		"canvist: the editor that owns every pixel".to_owned()
	} else {
		format!("{} · canvist", meta.title)
	};
	let canonical = canonical_url(meta.origin, meta.path);
	let og_image = format!("{}/og-image.png", meta.origin.trim_end_matches('/'));

	let mut head_el = head()
		.child(meta_tag("charset", "utf-8"))
		.child(meta_name("viewport", "width=device-width, initial-scale=1"))
		.child(title().text(&full_title))
		.child(meta_name("description", meta.description));

	if let Some(robots) = meta.robots {
		head_el = head_el.child(meta_name("robots", robots));
	} else {
		head_el = head_el.child(link().attr("rel", "canonical").attr("href", &canonical));
	}

	head_el = head_el
		.child(meta_name("color-scheme", "light dark"))
		.child(
			leptoskit_web::html::meta()
				.attr("name", "theme-color")
				.attr("media", "(prefers-color-scheme: light)")
				.attr("content", "#ffffff"),
		)
		.child(
			leptoskit_web::html::meta()
				.attr("name", "theme-color")
				.attr("media", "(prefers-color-scheme: dark)")
				.attr("content", "#0d0b13"),
		)
		.child(
			link()
				.attr("rel", "icon")
				.attr("href", "/favicon.ico")
				.attr("sizes", "32x32"),
		)
		.child(
			link()
				.attr("rel", "icon")
				.attr("href", "/favicon.svg")
				.attr("type", "image/svg+xml"),
		)
		.child(
			link()
				.attr("rel", "apple-touch-icon")
				.attr("href", "/apple-touch-icon.png"),
		)
		.child(
			link()
				.attr("rel", "manifest")
				.attr("href", "/site.webmanifest"),
		)
		.child(meta_prop("og:type", "website"))
		.child(meta_prop("og:site_name", "canvist"))
		.child(meta_prop("og:title", &full_title))
		.child(meta_prop("og:description", meta.description));

	if meta.robots.is_none() {
		head_el = head_el.child(meta_prop("og:url", &canonical));
	}

	head_el = head_el
		.child(meta_prop("og:image", &og_image))
		.child(meta_prop("og:image:width", "1200"))
		.child(meta_prop("og:image:height", "630"))
		.child(meta_name("twitter:card", "summary_large_image"))
		.child(preload_font(
			"/assets/fonts/bricolage-grotesque-subset.woff2",
		));

	if meta.preload_mono {
		head_el = head_el.child(preload_font("/assets/fonts/geist-mono-subset.woff2"));
	}

	let combined_css = if meta.page_css.is_empty() {
		base_css()
	} else {
		format!("{}\n{}", base_css(), meta.page_css)
	};

	head_el = head_el
		.child(style().raw_html(RawHtml::trusted(combined_css)))
		// Synchronous pre-paint theme & motion-ok bootstrap (prevents dark-mode flash and CLS).
		.child(script().raw_html(RawHtml::trusted(
			r#"if(!matchMedia("(prefers-reduced-motion: reduce)").matches)document.documentElement.classList.add("motion-ok");try{const t=localStorage.getItem("canvist-theme");if(t==="light"||t==="dark")document.documentElement.dataset.theme=t;}catch{}"#,
		)));

	for extra in &meta.extra_head {
		head_el = head_el.child(extra.clone());
	}

	let mut body_el = body()
		.child(
			a().class("skip-link")
				.attr("href", meta.skip_target)
				.text("Skip to content"),
		)
		.child(render_site_header(meta.path, brand))
		.child(main().id("main").attr("tabindex", "-1").child(body_content))
		.child(render_site_footer());

	if meta.analytics {
		body_el = body_el.child(
			HtmlElement::new("lk-island")
				.attr("data-lk-island", "SiteChrome")
				.attr("data-lk-props", "{}")
				.attr("hidden", ""),
		);
	}

	if meta.needs_wasm || meta.analytics {
		let shell = ShellOptions::new("canvist_website")
			.site_pkg_dir("pkg")
			.islands(true);
		body_el = body_el.child(shell.hydration_scripts());
	}

	let doc = html().attr("lang", "en").child(head_el).child(body_el);
	format!("<!doctype html>{}", HtmlNode::from(doc).to_html_string())
}

fn meta_tag(key: &str, value: &str) -> HtmlElement {
	meta().attr(key, value)
}

fn meta_name(name: &str, content: &str) -> HtmlElement {
	meta().attr("name", name).attr("content", content)
}

fn meta_prop(property: &str, content: &str) -> HtmlElement {
	meta().attr("property", property).attr("content", content)
}

/// Helper for `<link rel="preload" as="font" type="font/woff2" crossorigin>`.
pub fn preload_font(href: &str) -> HtmlElement {
	link()
		.attr("rel", "preload")
		.attr("href", href)
		.attr("as", "font")
		.attr("type", "font/woff2")
		.attr("crossorigin", "")
}

fn render_site_header(current_path: &str, brand: &BrandAssets) -> HtmlElement {
	const LINKS: &[(&str, &str)] = &[
		("/docs", "Docs"),
		("/playground", "Playground"),
		("/services", "Services"),
		("/pricing", "Pricing"),
	];
	let path = normalize_route_path(current_path);
	let mut list = ul();
	for &(href, label) in LINKS {
		let aria_current = if path == href {
			Some("page")
		} else if path.starts_with(&format!("{href}/")) {
			Some("true")
		} else {
			None
		};
		list = list.child(
			li().child(
				a().class("pill-link")
					.attr("href", href)
					.attr_opt("aria-current", aria_current)
					.text(label),
			),
		);
	}

	let gh_svg = format!(
		"<svg viewBox=\"0 0 16 16\" aria-hidden=\"true\" width=\"18\" height=\"18\" \
		 fill=\"currentColor\"><symbol id=\"icon-github\" viewBox=\"0 0 16 16\"><path \
		 d=\"{GITHUB_MARK_PATH}\"></path></symbol><use href=\"#icon-github\"></use></svg>"
	);
	list = list.child(
		li().child(
			a().attr("href", GITHUB_URL)
				.class("site-header__gh pill-link")
				.raw_html(RawHtml::trusted(gh_svg))
				.child(span().text("GitHub")),
		),
	);

	header()
		.class("site-header")
		.child(
			a().class("site-header__logo pill-link")
				.attr("href", "/")
				.attr("aria-label", "canvist home")
				.raw_html(RawHtml::trusted(brand.lockup_def.clone())),
		)
		.child(
			nav()
				.class("site-header__nav")
				.attr("aria-label", "Main")
				.child(list),
		)
		.child(render_theme_toggle())
}

fn render_theme_toggle() -> HtmlNode {
	let btn = button()
		.class("theme-toggle")
		.attr("type", "button")
		.attr("aria-label", "Use dark theme")
		.attr("data-theme-toggle", "")
		.raw_html(RawHtml::trusted(
			"<svg viewBox=\"0 0 24 24\" width=\"20\" height=\"20\" aria-hidden=\"true\"><circle \
			 cx=\"12\" cy=\"12\" r=\"8\" fill=\"none\" stroke=\"currentColor\" \
			 stroke-width=\"2\"></circle><path d=\"M12 4a8 8 0 0 1 0 16Z\" \
			 fill=\"currentColor\"></path></svg>",
		));
	// Inline toggle works immediately at t=0 before Wasm loads (and dispatches `canvist:theme` for all islands).
	let inline_js = script().raw_html(RawHtml::trusted(
		r#"(()=>{const s=()=>{const p=document.documentElement.dataset.theme;if(p==="light"||p==="dark")return p;return matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light"};const l=b=>b.setAttribute("aria-label",`Use ${s()==="dark"?"light":"dark"} theme`);for(const b of document.querySelectorAll("[data-theme-toggle]")){l(b);b.addEventListener("click",()=>{const n=s()==="dark"?"light":"dark";document.documentElement.dataset.theme=n;try{localStorage.setItem("canvist-theme",n)}catch{}l(b);document.dispatchEvent(new CustomEvent("canvist:theme",{detail:n}))})}})();"#,
	));
	HtmlNode::fragment([HtmlNode::from(btn), HtmlNode::from(inline_js)])
}

fn render_site_footer() -> HtmlElement {
	let product_links = [
		("/docs", "Docs"),
		("/playground", "Playground"),
		("/pricing", "Pricing"),
		("/services/sync", "Sync"),
		("/services/convert", "Convert"),
		("/services/history", "History"),
	];
	let license_url = format!("{GITHUB_URL}/blob/main/license");
	let project_links: [(&str, &str); 6] = [
		(GITHUB_URL, "GitHub"),
		("/changelog", "Changelog"),
		("/docs/quick-start", "Platforms"),
		("/docs/reference/contributing", "Contributing"),
		("mailto:support@canvist.dev", "Contact"),
		(&license_url, "Unlicense"),
	];

	let build_col = |heading: &str, links: &[(&str, &str)]| -> HtmlElement {
		let mut items = ul();
		for &(href, label) in links {
			items = items.child(li().child(a().attr("href", href).text(label)));
		}
		nav()
			.attr("aria-label", heading)
			.child(h2().text(heading))
			.child(items)
	};

	footer().class("site-footer").child(
		div()
			.class("site-footer__inner")
			.child(
				div()
					.class("site-footer__brand")
					.child(
						a().attr("href", "/")
							.class("site-footer__logo pill-link")
							.attr("aria-label", "canvist home")
							.raw_html(RawHtml::trusted(LOCKUP_USE)),
					)
					.child(p().text(
						"The editor, its server and every binding are free forever, released into \
						 the public domain under the Unlicense.",
					)),
			)
			.child(
				div()
					.class("site-footer__links")
					.child(build_col("Product", &product_links))
					.child(build_col("Project", &project_links)),
			),
	)
}
