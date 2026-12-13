//! Link rewriting, image sizing, dark-twin `<picture>` wrapping, and Markdown
//! preprocessing for `leptoskit_docs` MDX parsing.

use std::fs;
use std::path::Path;
use std::path::PathBuf;

use super::enhance::CodeFenceInfo;

const REPO_BLOB: &str = "https://github.com/canvist/canvist/blob/main/";

/// Maps a Markdown file inside `docs/src` to its site route:
/// `guides/performance.md` -> `/docs/guides/performance`,
/// `readme.md` -> `/docs`, `quick-start/readme.md` -> `/docs/quick-start`.
pub fn docs_route(path_in_docs: &str) -> String {
	let without_ext = path_in_docs.strip_suffix(".md").unwrap_or(path_in_docs);
	let route = if without_ext == "readme" {
		""
	} else {
		without_ext.strip_suffix("/readme").unwrap_or(without_ext)
	};
	if route.is_empty() {
		"/docs".to_owned()
	} else {
		format!("/docs/{route}")
	}
}

/// Virtual docs path for a crate or package readme, e.g.
/// `crates/canvist_model/readme.md` -> `Some("crates/canvist_model.md")`.
pub fn readme_docs_path(path_in_repo: &str) -> Option<String> {
	let trimmed = path_in_repo.trim_end_matches('/');
	let (kind, rest) = if let Some(after) = trimmed.strip_prefix("crates/") {
		("crates", after)
	} else if let Some(after) = trimmed.strip_prefix("packages/") {
		("packages", after)
	} else {
		return None;
	};

	let parts: Vec<&str> = rest.split('/').collect();
	match parts.as_slice() {
		[name] if !name.is_empty() => Some(format!("{kind}/{name}.md")),
		[name, file] if !name.is_empty() && file.eq_ignore_ascii_case("readme.md") => {
			Some(format!("{kind}/{name}.md"))
		}
		_ => None,
	}
}

/// Normalizes a slash-separated relative path (`a/b/../c` -> `a/c`).
pub fn normalize_posix(path: &str) -> String {
	let mut stack: Vec<&str> = Vec::new();
	for part in path.split('/') {
		match part {
			"" | "." => {}
			".." => {
				if stack.last().is_some_and(|last| *last != "..") {
					stack.pop();
				} else {
					stack.push("..");
				}
			}
			segment => stack.push(segment),
		}
	}
	stack.join("/")
}

fn posix_dirname(path: &str) -> &str {
	match path.rfind('/') {
		Some(idx) => &path[..idx],
		None => "",
	}
}

fn has_scheme(url: &str) -> bool {
	let bytes = url.as_bytes();
	let Some(colon) = bytes.iter().position(|b| *b == b':') else {
		return false;
	};
	colon > 0 && bytes[..colon].iter().all(u8::is_ascii_alphabetic)
}

/// Rewrites a relative link or image target written in `source_in_repo`
/// (e.g. `docs/src/guides/performance.md` or `crates/canvist/readme.md`).
pub fn rewrite_url(url: &str, source_in_repo: &str) -> String {
	if has_scheme(url) || url.starts_with('#') || url.starts_with('/') {
		return url.to_owned();
	}
	let (path, hash) = match url.split_once('#') {
		Some((before, after)) => (before, Some(after)),
		None => (url, None),
	};
	let suffix = match hash {
		Some(anchor) => format!("#{anchor}"),
		None => String::new(),
	};

	let base_dir = posix_dirname(source_in_repo);
	let joined = if base_dir.is_empty() {
		path.to_owned()
	} else {
		format!("{base_dir}/{path}")
	};
	let target = normalize_posix(&joined);

	if let Some(in_docs) = target.strip_prefix("docs/src/") {
		if Path::new(in_docs)
			.extension()
			.is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
		{
			return format!("{}{suffix}", docs_route(in_docs));
		}
		// Images or assets inside `docs/src/` are served under `/docs/...`.
		if is_image_path(in_docs) {
			return format!("/docs/{in_docs}{suffix}");
		}
	}

	if let Some(readme) = readme_docs_path(&target) {
		return format!("{}{suffix}", docs_route(&readme));
	}

	if is_image_path(&target) {
		return format!("{REPO_BLOB}{target}?raw=true");
	}

	format!("{REPO_BLOB}{target}{suffix}")
}

fn is_image_path(path: &str) -> bool {
	Path::new(path).extension().is_some_and(|ext| {
		ext.eq_ignore_ascii_case("png")
			|| ext.eq_ignore_ascii_case("webp")
			|| ext.eq_ignore_ascii_case("svg")
			|| ext.eq_ignore_ascii_case("jpg")
			|| ext.eq_ignore_ascii_case("jpeg")
			|| ext.eq_ignore_ascii_case("gif")
	})
}

/// Reads pixel `(width, height)` from a PNG or WebP file header.
pub fn image_size(file: &Path) -> Option<(u32, u32)> {
	let bytes = fs::read(file).ok()?;
	if bytes.len() > 24 && &bytes[1..4] == b"PNG" {
		let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
		let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
		return Some((width, height));
	}
	if bytes.len() > 30 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
		let chunk = &bytes[12..16];
		if chunk == b"VP8 " {
			let width = u32::from(u16::from_le_bytes(bytes[26..28].try_into().ok()?) & 0x3fff);
			let height = u32::from(u16::from_le_bytes(bytes[28..30].try_into().ok()?) & 0x3fff);
			return Some((width, height));
		}
		if chunk == b"VP8L" {
			let bits = u32::from_le_bytes(bytes[21..25].try_into().ok()?);
			let width = (bits & 0x3fff) + 1;
			let height = ((bits >> 14) & 0x3fff) + 1;
			return Some((width, height));
		}
		if chunk == b"VP8X" {
			let width =
				(u32::from(bytes[24]) | (u32::from(bytes[25]) << 8) | (u32::from(bytes[26]) << 16))
					+ 1;
			let height =
				(u32::from(bytes[27]) | (u32::from(bytes[28]) << 8) | (u32::from(bytes[29]) << 16))
					+ 1;
			return Some((width, height));
		}
	}
	None
}

/// Returns the matching `*-dark.<ext>` twin beside `file` if it exists.
pub fn dark_twin(file: &Path) -> Option<PathBuf> {
	let stem = file.file_stem()?.to_str()?;
	let ext = file.extension()?.to_str()?;
	if stem.to_ascii_lowercase().ends_with("-dark") {
		return None;
	}
	let twin = file.with_file_name(format!("{stem}-dark.{ext}"));
	twin.exists().then_some(twin)
}

/// Output of preprocessing a Markdown document before passing it to
/// `leptoskit_docs::Document::parse`.
pub struct PreprocessedMarkdown {
	pub markdown: String,
	pub fences: Vec<CodeFenceInfo>,
}

/// Prepares Markdown for `leptoskit_docs::Document::parse`:
/// 1. For crate/package readmes (`!in_book`), strips leading `<p align="center">...</p>`
///    GitHub/registry logo & badge blocks.
/// 2. Self-closes raw HTML void elements (`<img>`, `<source>`, `<br>`, `<hr>`) outside
///    fenced code blocks and inline code spans so MDX JSX parsing accepts them.
/// 3. Records each fenced code block's original language, meta string, and body.
pub fn preprocess_markdown(raw: &str, in_book: bool) -> PreprocessedMarkdown {
	let body = if in_book {
		raw.to_owned()
	} else {
		drop_readme_headers(raw)
	};

	let mut out = String::with_capacity(body.len() + 64);
	let mut fences = Vec::new();
	let mut in_fence: Option<FenceState> = None;

	for line in body.split_inclusive('\n') {
		let line_no_nl = line.strip_suffix('\n').unwrap_or(line);
		let line_clean = line_no_nl.strip_suffix('\r').unwrap_or(line_no_nl);
		let trimmed_start = line_clean.trim_start();

		if let Some(ref mut state) = in_fence {
			if is_closing_fence(trimmed_start, state.marker, state.count) {
				let finished = in_fence.take().expect("just checked Some");
				fences.push(CodeFenceInfo {
					lang: finished.lang,
					meta: finished.meta,
					code: finished.code,
				});
			} else {
				state.code.push_str(line_clean);
				state.code.push('\n');
			}
			out.push_str(line);
			continue;
		}

		if let Some((marker, count, info)) = parse_opening_fence(trimmed_start) {
			let info = info.trim();
			let (lang, meta) = match info.find(char::is_whitespace) {
				Some(idx) => (info[..idx].to_owned(), info[idx..].trim().to_owned()),
				None => (info.to_owned(), String::new()),
			};
			in_fence = Some(FenceState {
				marker,
				count,
				lang,
				meta,
				code: String::new(),
			});
			out.push_str(line);
			continue;
		}

		out.push_str(&self_close_void_tags_outside_code(line));
	}

	if let Some(finished) = in_fence {
		fences.push(CodeFenceInfo {
			lang: finished.lang,
			meta: finished.meta,
			code: finished.code,
		});
	}

	PreprocessedMarkdown {
		markdown: out,
		fences,
	}
}

struct FenceState {
	marker: u8,
	count: usize,
	lang: String,
	meta: String,
	code: String,
}

fn parse_opening_fence(trimmed: &str) -> Option<(u8, usize, &str)> {
	let first = *trimmed.as_bytes().first()?;
	if first != b'`' && first != b'~' {
		return None;
	}
	let count = trimmed.bytes().take_while(|b| *b == first).count();
	if count < 3 {
		return None;
	}
	let info = &trimmed[count..];
	if first == b'`' && info.contains('`') {
		return None;
	}
	Some((first, count, info))
}

fn is_closing_fence(trimmed: &str, marker: u8, min_count: usize) -> bool {
	let count = trimmed.bytes().take_while(|b| *b == marker).count();
	count >= min_count && trimmed[count..].trim().is_empty()
}

fn drop_readme_headers(raw: &str) -> String {
	let mut rest = raw;
	loop {
		let trimmed = rest.trim_start();
		if trimmed.starts_with("<p align=\"center\">")
			&& let Some(end) = trimmed.find("</p>")
		{
			rest = &trimmed[end + "</p>".len()..];
			continue;
		}
		return trimmed.to_owned();
	}
}

fn self_close_void_tags_outside_code(line: &str) -> String {
	if !line.contains('<') {
		return line.to_owned();
	}
	let mut out = String::with_capacity(line.len() + 8);
	let bytes = line.as_bytes();
	let mut i = 0;
	let mut inline_ticks: Option<usize> = None;

	while i < bytes.len() {
		if bytes[i] == b'`' {
			let run = bytes[i..].iter().take_while(|b| **b == b'`').count();
			out.push_str(&line[i..i + run]);
			match inline_ticks {
				None => inline_ticks = Some(run),
				Some(open) if open == run => inline_ticks = None,
				Some(_) => {}
			}
			i += run;
			continue;
		}

		if inline_ticks.is_none()
			&& bytes[i] == b'<'
			&& let Some((tag_end, is_void)) = match_void_open_tag(&line[i..])
		{
			let tag = &line[i..i + tag_end];
			if is_void && !tag.ends_with("/>") {
				out.push_str(&tag[..tag.len() - 1]);
				out.push_str(" />");
			} else {
				out.push_str(tag);
			}
			i += tag_end;
			continue;
		}

		if let Some(ch) = line[i..].chars().next() {
			out.push(ch);
			i += ch.len_utf8();
		} else {
			break;
		}
	}

	out
}

fn match_void_open_tag(slice: &str) -> Option<(usize, bool)> {
	const VOID_TAGS: &[&str] = &["img", "source", "br", "hr"];
	let rest = slice.strip_prefix('<')?;
	let name_end = rest
		.find(|ch: char| !ch.is_ascii_alphanumeric())
		.unwrap_or(rest.len());
	let name = &rest[..name_end];
	if !VOID_TAGS.iter().any(|tag| tag.eq_ignore_ascii_case(name)) {
		return None;
	}
	let after_name = rest.as_bytes().get(name_end).copied()?;
	if after_name != b'>' && after_name != b'/' && !after_name.is_ascii_whitespace() {
		return None;
	}
	let mut quote: Option<u8> = None;
	for (idx, byte) in slice.bytes().enumerate().skip(1) {
		match quote {
			Some(q) if byte == q => quote = None,
			None if byte == b'"' || byte == b'\'' => quote = Some(byte),
			None if byte == b'>' => return Some((idx + 1, true)),
			Some(_) | None => {}
		}
	}
	None
}

/// Sizes raster `<img>` elements served from `/docs/...` and wraps any image
/// that has a same-dimension `*-dark.<ext>` twin inside `<picture>`.
pub fn postprocess_docs_images(html: &str, docs_root: &Path) -> String {
	if !html.contains("<img") {
		return html.to_owned();
	}

	let mut out = String::with_capacity(html.len() + 256);
	let mut cursor = 0;
	let mut first_image = true;
	let mut block_count = 0usize;

	while let Some(rel) = html[cursor..].find("<img") {
		let start = cursor + rel;
		let before = &html[cursor..start];
		// Count top-level paragraphs/headings/blocks so only an image near the top gets fetchpriority="high".
		block_count += before.matches("</p>").count()
			+ before.matches("</h1>").count()
			+ before.matches("</h2>").count()
			+ before.matches("</ul>").count()
			+ before.matches("</figure>").count();
		if block_count >= 8 {
			first_image = false;
		}
		out.push_str(before);

		let Some(end_rel) = find_tag_end(&html[start..]) else {
			out.push_str(&html[start..]);
			return out;
		};
		let tag = &html[start..start + end_rel];
		let is_high_priority = first_image;
		if let Some(src) = extract_attr(tag, "src")
			&& let Some(in_docs) = src.strip_prefix("/docs/")
		{
			let file = docs_root.join(in_docs);
			if let Some((width, height)) = image_size(&file) {
				first_image = false;
				let mut enhanced = strip_img_attr(tag, "loading");
				enhanced = strip_img_attr(&enhanced, "decoding");
				enhanced = strip_img_attr(&enhanced, "fetchpriority");
				enhanced = strip_img_attr(&enhanced, "width");
				enhanced = strip_img_attr(&enhanced, "height");

				let priority_attr = if is_high_priority {
					" fetchpriority=\"high\""
				} else {
					" loading=\"lazy\""
				};
				let insert = format!(
					" width=\"{width}\" height=\"{height}\" decoding=\"async\"{priority_attr}"
				);
				let insert_at = if enhanced.ends_with("/>") {
					enhanced.len() - 2
				} else {
					enhanced.len() - 1
				};
				enhanced.insert_str(insert_at, &insert);

				if let Some(twin) = dark_twin(&file)
					&& image_size(&twin) == Some((width, height))
					&& let Ok(twin_rel) = twin.strip_prefix(docs_root)
				{
					let twin_url =
						format!("/docs/{}", twin_rel.to_string_lossy().replace('\\', "/"));
					out.push_str(
						"<picture><source media=\"(prefers-color-scheme: dark)\" srcset=\"",
					);
					out.push_str(&twin_url);
					out.push_str("\" data-scheme=\"dark\">");
					out.push_str(&enhanced);
					out.push_str("</picture>");
				} else {
					out.push_str(&enhanced);
				}

				cursor = start + end_rel;
				continue;
			}
		}

		out.push_str(tag);
		cursor = start + end_rel;
	}

	out.push_str(&html[cursor..]);
	out
}

fn find_tag_end(slice: &str) -> Option<usize> {
	let mut quote: Option<u8> = None;
	for (idx, byte) in slice.bytes().enumerate() {
		match quote {
			Some(q) if byte == q => quote = None,
			None if byte == b'"' || byte == b'\'' => quote = Some(byte),
			None if byte == b'>' => return Some(idx + 1),
			Some(_) | None => {}
		}
	}
	None
}

fn extract_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
	let needle = format!("{name}=\"");
	let start = tag.find(&needle)? + needle.len();
	let end = tag[start..].find('"')?;
	Some(&tag[start..start + end])
}

fn strip_img_attr(tag: &str, name: &str) -> String {
	let needle = format!(" {name}=\"");
	if let Some(pos) = tag.find(&needle) {
		let after = &tag[pos + needle.len()..];
		if let Some(end_quote) = after.find('"') {
			return format!("{}{}", &tag[..pos], &after[end_quote + 1..]);
		}
	}
	tag.to_owned()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn rewrites_docs_and_readme_routes() {
		assert_eq!(docs_route("readme.md"), "/docs");
		assert_eq!(docs_route("quick-start/readme.md"), "/docs/quick-start");
		assert_eq!(
			docs_route("guides/performance.md"),
			"/docs/guides/performance"
		);
		assert_eq!(
			readme_docs_path("crates/canvist_model/readme.md").as_deref(),
			Some("crates/canvist_model.md")
		);
		assert_eq!(
			rewrite_url("./collaboration.md#sync", "docs/src/guides/fonts.md"),
			"/docs/guides/collaboration#sync"
		);
		assert_eq!(
			rewrite_url("images/editor-panel.webp", "docs/src/readme.md"),
			"/docs/images/editor-panel.webp"
		);
	}

	#[test]
	fn preprocess_drops_readme_header_and_closes_void_tags() {
		let md = "<p align=\"center\">\n  <img src=\"logo.svg\">\n</p>\n\n# \
		          Crate\n\nLine<br>\n\n```ts live\nconsole.log('<img src=\"a\">');\n```\n";
		let pre = preprocess_markdown(md, false);
		assert!(!pre.markdown.contains("align=\"center\""));
		assert!(pre.markdown.contains("Line<br />"));
		assert!(pre.markdown.contains("'<img src=\"a\">'"));
		assert_eq!(pre.fences.len(), 1);
		assert_eq!(pre.fences[0].lang, "ts");
		assert_eq!(pre.fences[0].meta, "live");
	}
}
