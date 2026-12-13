//! Static assets, brand vector masters, root brand files, docs images, fonts,
//! and embedded CSS stylesheets.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub const GITHUB_URL: &str = "https://github.com/canvist/canvist";

/// GitHub mark SVG path (`viewBox="0 0 16 16"`), shared across header, pricing, and services.
pub const GITHUB_MARK_PATH: &str =
	"M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 \
	 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.\
	 01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 \
	 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 \
	 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 \
	 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 \
	 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.01 \
	 8.01 0 0 0 16 8c0-4.42-3.58-8-8-8Z";

/// Embedded CSS stylesheets.
pub const CSS_TOKENS: &str = include_str!("../styles/tokens.css");
pub const CSS_GLOBAL: &str = include_str!("../styles/global.css");
pub const CSS_CHROME: &str = include_str!("../styles/chrome.css");
pub const CSS_LANDING: &str = include_str!("../styles/landing.css");
pub const CSS_PRICING: &str = include_str!("../styles/pricing.css");
pub const CSS_SERVICES: &str = include_str!("../styles/services.css");
pub const CSS_CHANGELOG: &str = include_str!("../styles/changelog.css");
pub const CSS_DOCS: &str = include_str!("../styles/docs.css");
pub const CSS_DOCS_SEARCH: &str = include_str!("../styles/docs-search.css");
pub const CSS_DOCS_LIVE: &str = include_str!("../styles/docs-live.css");
pub const CSS_CODE_HIGHLIGHT: &str = include_str!("../styles/code-highlight.css");
pub const CSS_PLAYGROUND: &str = include_str!("../styles/playground.css");
pub const CSS_SANDBOX: &str = include_str!("../styles/sandbox.css");
pub const CSS_ADMIN: &str = include_str!("../styles/admin.css");
pub const CSS_LOST: &str = include_str!("../styles/lost.css");

/// Embedded subset fonts (`website/src/fonts/*.woff2`).
pub const FONT_BRICOLAGE: &[u8] = include_bytes!("../fonts/bricolage-grotesque-subset.woff2");
pub const FONT_GEIST_MONO: &[u8] = include_bytes!("../fonts/geist-mono-subset.woff2");
pub const FONT_GEIST_BOX: &[u8] = include_bytes!("../fonts/geist-mono-box.woff2");
pub const FONT_GEIST_SYMBOLS: &[u8] = include_bytes!("../fonts/geist-mono-symbols.woff2");

/// Embedded hero product stills (`website/src/assets/film-still*.png`, 1297×730).
pub const FILM_STILL_LIGHT: &[u8] = include_bytes!("../assets/film-still.png");
pub const FILM_STILL_DARK: &[u8] = include_bytes!("../assets/film-still-dark.png");

/// Embedded `robots.txt`.
pub const ROBOTS_TXT: &str = include_str!("../../public/robots.txt");

/// Reusable `<use>` reference to the header's `#canvist-lockup` SVG geometry.
pub const LOCKUP_USE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 240.1 64\" \
                              role=\"img\" aria-label=\"canvist\"><use \
                              href=\"#canvist-lockup\"/></svg>";

/// Static binary file loaded into memory at startup.
#[derive(Clone, Debug)]
pub struct StaticFile {
	pub bytes: Vec<u8>,
	pub content_type: &'static str,
}

/// Brand SVGs and binary assets loaded from the content root at startup.
#[derive(Clone, Debug)]
pub struct BrandAssets {
	/// Header lockup SVG defining `#canvist-lockup`, `#canvist-words`, `#canvist-caret`.
	pub lockup_def: String,
	/// Monochrome/themed Wet Caret mark SVG (`Cta` section).
	pub mark_svg: String,
	/// 8 root brand files served at `/<filename>` (`favicon.ico`, `og-image.png`, etc.).
	pub web_files: HashMap<String, StaticFile>,
	/// Docs images served at `/docs/images/<rel_path>`.
	pub docs_images: HashMap<String, StaticFile>,
}

const BRAND_WEB_FILES: &[(&str, &str)] = &[
	("favicon.ico", "image/x-icon"),
	("favicon.svg", "image/svg+xml"),
	("apple-touch-icon.png", "image/png"),
	("icon-192.png", "image/png"),
	("icon-512.png", "image/png"),
	("icon-maskable-512.png", "image/png"),
	("og-image.png", "image/png"),
	("site.webmanifest", "application/manifest+json"),
];

/// Strip fixed width/height/title from a brand SVG master and map Ink & Paint
/// fills to CSS custom properties so one inline SVG adapts to light & dark.
pub fn make_themable_svg(svg: &str, label: &str) -> String {
	let mut out = strip_attr(svg, "width");
	out = strip_attr(&out, "height");
	out = strip_title_tag(&out);
	out = replace_attr(&out, "aria-label", label);
	out = replace_case_insensitive(
		&out,
		"fill=\"#17141F\"",
		"fill=\"var(--logo-ink, currentColor)\"",
	);
	out = replace_case_insensitive(
		&out,
		"fill=\"#3B2CF5\"",
		"fill=\"var(--logo-paint, currentColor)\" class=\"logo-caret\"",
	);
	out
}

/// Decorate the themed lockup with `#canvist-lockup`, `#canvist-words`, and `#canvist-caret`.
pub fn build_lockup_def(lockup_svg: &str) -> String {
	let themed = make_themable_svg(lockup_svg, "canvist");
	let wrapped = if let Some(open_end) = themed.find('>')
		&& let Some(close_start) = themed.rfind("</svg>")
	{
		format!(
			"{}<g id=\"canvist-lockup\">{}</g>{}",
			&themed[..=open_end],
			&themed[open_end + 1..close_start],
			&themed[close_start..]
		)
	} else {
		themed
	};
	let with_words = add_id_to_path(&wrapped, "fill=\"var(--logo-ink", "canvist-words");
	add_id_to_path(&with_words, "class=\"logo-caret\"", "canvist-caret")
}

fn add_id_to_path(svg: &str, marker: &str, id: &str) -> String {
	let mut search_from = 0;
	while let Some(rel) = svg[search_from..].find("<path") {
		let start = search_from + rel;
		let Some(tag_end_rel) = svg[start..].find('>') else {
			break;
		};
		let tag_end = start + tag_end_rel;
		let tag = &svg[start..=tag_end];
		if tag.contains(marker) {
			let mut out = String::with_capacity(svg.len() + id.len() + 8);
			out.push_str(&svg[..start + 5]);
			out.push_str(" id=\"");
			out.push_str(id);
			out.push('"');
			out.push_str(&svg[start + 5..]);
			return out;
		}
		search_from = tag_end + 1;
	}
	svg.to_owned()
}

fn strip_attr(input: &str, attr: &str) -> String {
	let needle = format!(" {attr}=\"");
	let mut out = String::with_capacity(input.len());
	let mut rest = input;
	while let Some(pos) = rest.find(&needle) {
		out.push_str(&rest[..pos]);
		let after_key = &rest[pos + needle.len()..];
		if let Some(end_quote) = after_key.find('"') {
			rest = &after_key[end_quote + 1..];
		} else {
			out.push_str(&rest[pos..]);
			return out;
		}
	}
	out.push_str(rest);
	out
}

fn strip_title_tag(input: &str) -> String {
	if let Some(start) = input.find("<title>")
		&& let Some(end_rel) = input[start..].find("</title>")
	{
		let after = input[start + end_rel + "</title>".len()..].trim_start();
		return format!("{}{}", &input[..start], after);
	}
	input.to_owned()
}

fn replace_attr(input: &str, attr: &str, value: &str) -> String {
	let needle = format!("{attr}=\"");
	if let Some(pos) = input.find(&needle) {
		let after_key = &input[pos + needle.len()..];
		if let Some(end_quote) = after_key.find('"') {
			return format!(
				"{}{attr}=\"{value}\"{}",
				&input[..pos],
				&after_key[end_quote + 1..]
			);
		}
	}
	input.to_owned()
}

fn replace_case_insensitive(input: &str, pattern: &str, replacement: &str) -> String {
	let lower_in = input.to_ascii_lowercase();
	let lower_pat = pattern.to_ascii_lowercase();
	let mut out = String::with_capacity(input.len());
	let mut pos = 0;
	while let Some(rel) = lower_in[pos..].find(&lower_pat) {
		let found = pos + rel;
		out.push_str(&input[pos..found]);
		out.push_str(replacement);
		pos = found + pattern.len();
	}
	out.push_str(&input[pos..]);
	out
}

fn image_mime(ext: &str) -> Option<&'static str> {
	match ext.to_ascii_lowercase().as_str() {
		"svg" => Some("image/svg+xml"),
		"png" => Some("image/png"),
		"jpg" | "jpeg" => Some("image/jpeg"),
		"gif" => Some("image/gif"),
		"webp" => Some("image/webp"),
		_ => None,
	}
}

fn collect_docs_images(root: &Path, dir: &Path, out: &mut HashMap<String, StaticFile>) {
	let Ok(entries) = fs::read_dir(dir) else {
		return;
	};
	for entry in entries.flatten() {
		let path = entry.path();
		if path.is_dir() {
			collect_docs_images(root, &path, out);
			continue;
		}
		let Ok(rel) = path.strip_prefix(root) else {
			continue;
		};
		let rel_str = rel.to_string_lossy().replace('\\', "/");
		// Match `pages/docs/images/[...file].ts`: exclude mdBook-only `editor.png` and `brand/*`.
		if rel_str == "editor.png" || rel_str.starts_with("brand/") {
			continue;
		}
		let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
			continue;
		};
		let Some(content_type) = image_mime(ext) else {
			continue;
		};
		if let Ok(bytes) = fs::read(&path) {
			out.insert(
				rel_str,
				StaticFile {
					bytes,
					content_type,
				},
			);
		}
	}
}

impl BrandAssets {
	/// Load brand vector SVGs, web icons/manifest, and published docs images from `content_root`.
	pub fn load(content_root: &Path) -> Result<Self, String> {
		let vector_dir = content_root.join("assets/brand/vector");
		let lockup_raw = fs::read_to_string(vector_dir.join("lockup.svg"))
			.map_err(|err| format!("failed to read assets/brand/vector/lockup.svg: {err}"))?;
		let mark_raw = fs::read_to_string(vector_dir.join("mark.svg"))
			.map_err(|err| format!("failed to read assets/brand/vector/mark.svg: {err}"))?;

		let mut web_files = HashMap::new();
		let web_dir = content_root.join("assets/brand/web");
		for &(name, content_type) in BRAND_WEB_FILES {
			let file_path = web_dir.join(name);
			if let Ok(bytes) = fs::read(&file_path) {
				web_files.insert(
					name.to_owned(),
					StaticFile {
						bytes,
						content_type,
					},
				);
			}
		}

		let mut docs_images = HashMap::new();
		let images_root = content_root.join("docs/src/images");
		collect_docs_images(&images_root, &images_root, &mut docs_images);

		Ok(Self {
			lockup_def: build_lockup_def(&lockup_raw),
			mark_svg: make_themable_svg(&mark_raw, "canvist"),
			web_files,
			docs_images,
		})
	}
}

/// Shared base CSS included in every page (`tokens` + `global` + `chrome`).
pub fn base_css() -> String {
	format!("{CSS_TOKENS}\n{CSS_GLOBAL}\n{CSS_CHROME}")
}
