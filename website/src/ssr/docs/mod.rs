//! Startup loader for all `/docs` pages, search index, `/llms.txt`, and
//! `/llms-full.txt`, built on `leptoskit_docs`.

pub mod enhance;
pub mod glyphs;
pub mod links;
pub mod llms;
pub mod nav;

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use enhance::enhance_docs_html;
use enhance::normalize_lk_code_figures;
use enhance::sets_mono_symbols;
use glyphs::glyph_css_for;
use leptoskit_docs::Components;
use leptoskit_docs::Document;
use leptoskit_docs::Renderer;
use links::postprocess_docs_images;
use links::preprocess_markdown;
use links::readme_docs_path;
use links::rewrite_url;
use llms::LlmsPage;
use llms::llms_full;
use llms::llms_index;
use nav::DocsGroup;
use nav::DocsLink;
use nav::DocsSourcePage;
use nav::EDIT_BASE;
use nav::SUMMARY_PATH;
use nav::build_docs_nav;
use nav::first_paragraph;
use nav::flatten;
use nav::parse_summary;

use crate::data::search::SearchIndexEntry;

/// One heading in a docs page's "On this page" rail (`h2` or `h3`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocsHeading {
	pub depth: u8,
	pub slug: String,
	pub text: String,
}

/// Pre-rendered docs page stored in memory at server startup.
#[allow(
	clippy::struct_excessive_bools,
	reason = "independent per-page asset and hydration flags"
)]
#[derive(Clone, Debug)]
pub struct RenderedDocPage {
	pub link: DocsLink,
	pub description: String,
	pub html: String,
	pub headings: Vec<DocsHeading>,
	pub prev: Option<DocsLink>,
	pub next: Option<DocsLink>,
	pub edit_url: String,
	pub preload_box: bool,
	pub preload_symbols: bool,
	pub has_live_samples: bool,
	pub glyph_css: String,
	pub has_dark_pictures: bool,
}

/// Complete documentation site loaded into memory at startup.
#[derive(Clone, Debug)]
pub struct DocsSite {
	pub nav: Vec<DocsGroup>,
	pub pages_by_route: HashMap<String, RenderedDocPage>,
	pub routes: Vec<String>,
	pub search_index_json: String,
	pub llms_txt: String,
	pub llms_full_txt: String,
	/// H3 `(anchor, title)` pairs from `docs/src/extensions/readme.md`, used by 404 recovery.
	pub extension_anchors: Vec<(String, String)>,
	/// Whether `/docs/cloud` exists in the book.
	pub has_cloud_docs: bool,
}

impl DocsSite {
	/// Reads `docs/src`, `crates/*/readme.md`, and `packages/*/readme.md` from
	/// `content_root`, renders every page through `leptoskit_docs`, and builds
	/// the search index and `/llms*.txt` feeds.
	pub fn load(content_root: &Path, origin: &str) -> Result<Self, String> {
		let docs_root = content_root.join("docs/src");
		let summary_md = fs::read_to_string(docs_root.join(SUMMARY_PATH))
			.map_err(|err| format!("failed to read docs/src/SUMMARY.md: {err}"))?;
		let summary = parse_summary(&summary_md);

		let mut sources = Vec::new();
		collect_book_pages(&docs_root, &docs_root, &mut sources)?;
		collect_readmes(content_root, "crates", &mut sources);
		collect_readmes(content_root, "packages", &mut sources);

		let by_path: HashMap<String, DocsSourcePage> = sources
			.iter()
			.cloned()
			.map(|page| (page.path.clone(), page))
			.collect();

		let nav = build_docs_nav(&sources, &summary);
		let reading = flatten(&nav);
		let components = Components::new();

		let mut pages_by_route = HashMap::with_capacity(reading.len());
		let mut routes = Vec::with_capacity(reading.len());
		let mut search_entries: Vec<SearchIndexEntry> = Vec::new();
		let mut extension_anchors = Vec::new();

		for (idx, link) in reading.iter().enumerate() {
			let Some(source) = by_path.get(&link.path) else {
				continue;
			};
			let pre = preprocess_markdown(&source.body, source.in_book);
			let document = Document::parse(&pre.markdown).map_err(|diag| {
				format!(
					"failed to parse {} ({}:{}): {}",
					source.source, diag.line, diag.column, diag.message
				)
			})?;
			let rendered = Renderer::new(&components)
				.rewrite_urls(|url| rewrite_url(url, &source.source))
				.render(&document)
				.map_err(|diags| {
					let joined = diags
						.iter()
						.map(|d| format!("{}:{}: {}", d.line, d.column, d.message))
						.collect::<Vec<_>>()
						.join("; ");
					format!("failed to render {}: {joined}", source.source)
				})?;

			let raw_html = rendered.view.to_html_string();
			let sized_html = postprocess_docs_images(&raw_html, &docs_root);
			let html = enhance_docs_html(&sized_html, &pre.fences);

			let headings: Vec<DocsHeading> = rendered
				.headings
				.iter()
				.filter(|h| h.depth == 2 || h.depth == 3)
				.map(|h| {
					DocsHeading {
						depth: h.depth,
						slug: h.id.clone(),
						text: h.text.clone(),
					}
				})
				.collect();

			if link.path == "extensions/readme.md" {
				extension_anchors = rendered
					.headings
					.iter()
					.filter(|h| h.depth == 3)
					.map(|h| (h.id.clone(), h.text.clone()))
					.collect();
			}

			let description = first_paragraph(&source.body, 160)
				.unwrap_or_else(|| format!("{}, from the canvist docs.", link.title));

			// Add page-level + section-level entries to the client search index.
			let intro_text = rendered
				.sections
				.first()
				.filter(|s| s.id.is_none() || s.heading.as_deref() == Some(link.title.as_str()))
				.map_or_else(|| description.clone(), |s| s.text.clone());
			let page_terms: Vec<String> = rendered
				.sections
				.iter()
				.flat_map(|s| s.terms.iter().cloned())
				.collect();

			search_entries.push(SearchIndexEntry {
				url: link.route.clone(),
				title: link.title.clone(),
				section: None,
				text: truncate_chars(&intro_text, 400),
				terms: page_terms,
			});

			for (sec_idx, sec) in rendered.sections.iter().enumerate() {
				let Some(id) = sec.id.as_deref() else {
					continue;
				};
				let Some(heading) = sec.heading.as_deref() else {
					continue;
				};
				if sec_idx == 0 && heading == link.title {
					continue;
				}
				search_entries.push(SearchIndexEntry {
					url: format!("{}#{id}", link.route),
					title: link.title.clone(),
					section: Some(heading.to_owned()),
					text: truncate_chars(&sec.text, 600),
					terms: sec.terms.clone(),
				});
			}

			let preload_box = html.contains("docs-code--diagram");
			let preload_symbols = sets_mono_symbols(&html);
			let has_live_samples = html.contains("data-live=");
			let glyph_css = glyph_css_for(&html);
			let has_dark_pictures = html.contains("data-scheme=\"dark\"");

			let page = RenderedDocPage {
				link: link.clone(),
				description,
				html,
				headings,
				prev: idx.checked_sub(1).and_then(|i| reading.get(i).cloned()),
				next: reading.get(idx + 1).cloned(),
				edit_url: format!("{EDIT_BASE}{}", link.source),
				preload_box,
				preload_symbols,
				has_live_samples,
				glyph_css,
				has_dark_pictures,
			};

			routes.push(link.route.clone());
			pages_by_route.insert(link.route.clone(), page);
		}

		let llms_pages: Vec<LlmsPage> = summary
			.iter()
			.filter_map(|entry| {
				let source = by_path.get(&entry.path)?;
				Some(LlmsPage {
					path: entry.path.clone(),
					title: entry.title.clone(),
					part: entry.part.clone(),
					markdown: source.body.clone(),
				})
			})
			.collect();
		let llms_txt = llms_index(&llms_pages, origin);
		let llms_full_txt = llms_full(&llms_pages, origin);
		let search_index_json = serde_json::to_string(&search_entries)
			.map_err(|err| format!("failed to serialize search index: {err}"))?;
		let has_cloud_docs = pages_by_route.contains_key("/docs/cloud");

		Ok(Self {
			nav,
			pages_by_route,
			routes,
			search_index_json,
			llms_txt,
			llms_full_txt,
			extension_anchors,
			has_cloud_docs,
		})
	}
}

/// Syntax-highlights a standalone code snippet via `leptoskit_docs` and returns
/// `<pre class="astro-code" data-language="..."><code>...</code></pre>`.
pub fn highlight_code_block(lang: &str, code: &str) -> String {
	let fence = format!("```{lang}\n{code}\n```\n");
	let components = Components::new();
	let Ok(doc) = Document::parse(&fence) else {
		return format!(
			"<pre class=\"astro-code\" data-language=\"{lang}\"><code>{}</code></pre>",
			escape_basic(code)
		);
	};
	let Ok(rendered) = Renderer::new(&components).render(&doc) else {
		return format!(
			"<pre class=\"astro-code\" data-language=\"{lang}\"><code>{}</code></pre>",
			escape_basic(code)
		);
	};
	let info = enhance::CodeFenceInfo {
		lang: lang.to_owned(),
		meta: String::new(),
		code: code.to_owned(),
	};
	normalize_lk_code_figures(&rendered.view.to_html_string(), &[info])
}

/// Renders a short Markdown snippet (such as a changelog detail paragraph) via `leptoskit_docs`.
pub fn render_markdown_fragment(md: &str) -> String {
	let pre = preprocess_markdown(md, true);
	let components = Components::new();
	let Ok(doc) = Document::parse(&pre.markdown) else {
		return format!("<p>{}</p>", escape_basic(md));
	};
	let Ok(rendered) = Renderer::new(&components).render(&doc) else {
		return format!("<p>{}</p>", escape_basic(md));
	};
	normalize_lk_code_figures(&rendered.view.to_html_string(), &pre.fences)
}

fn escape_basic(text: &str) -> String {
	text.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
	if text.chars().count() <= max_chars {
		return text.to_owned();
	}
	let cut: String = text.chars().take(max_chars).collect();
	cut
}

fn collect_book_pages(
	root: &Path,
	dir: &Path,
	out: &mut Vec<DocsSourcePage>,
) -> Result<(), String> {
	let entries = fs::read_dir(dir)
		.map_err(|err| format!("failed to read directory {}: {err}", dir.display()))?;
	for entry in entries.flatten() {
		let path = entry.path();
		if path.is_dir() {
			collect_book_pages(root, &path, out)?;
			continue;
		}
		if path.extension().and_then(|e| e.to_str()) != Some("md") {
			continue;
		}
		let Ok(rel) = path.strip_prefix(root) else {
			continue;
		};
		let rel_str = rel.to_string_lossy().replace('\\', "/");
		if rel_str == SUMMARY_PATH {
			continue;
		}
		let body = fs::read_to_string(&path)
			.map_err(|err| format!("failed to read {}: {err}", path.display()))?;
		out.push(DocsSourcePage {
			source: format!("docs/src/{rel_str}"),
			path: rel_str,
			body,
			in_book: true,
		});
	}
	Ok(())
}

fn collect_readmes(content_root: &Path, folder: &str, out: &mut Vec<DocsSourcePage>) {
	let base = content_root.join(folder);
	let Ok(entries) = fs::read_dir(&base) else {
		return;
	};
	for entry in entries.flatten() {
		let dir = entry.path();
		if !dir.is_dir() {
			continue;
		}
		let readme = dir.join("readme.md");
		if !readme.is_file() {
			continue;
		}
		let Some(name) = dir.file_name().and_then(|n| n.to_str()) else {
			continue;
		};
		let source = format!("{folder}/{name}/readme.md");
		let Some(docs_path) = readme_docs_path(&source) else {
			continue;
		};
		if let Ok(body) = fs::read_to_string(&readme) {
			out.push(DocsSourcePage {
				path: docs_path,
				source,
				body,
				in_book: false,
			});
		}
	}
}
