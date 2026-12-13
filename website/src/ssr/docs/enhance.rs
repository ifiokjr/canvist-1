//! Build-time / startup enhancements to Markdown HTML emitted by
//! `leptoskit_docs`, matching the exact semantics and typography of canvist's
//! docs reader: heading anchors, scrollable numeric-aligned tables, framed code
//! blocks with Copy & Run buttons, SVG-masked missing glyphs, superscript
//! footnotes, hyphen/compound protection, and lede splitting.

use std::collections::HashMap;
use std::collections::HashSet;

/// Metadata captured from a fenced code block before `leptoskit_docs` renders it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeFenceInfo {
	pub lang: String,
	pub meta: String,
	pub code: String,
}

const SERVER_MODULES: &[&str] = &[
	"@canvist/headless",
	"@canvist/headless/full",
	"@canvist/collab",
	"@canvist/collab/full",
	"@canvist/ssr",
	"ws",
	"node:http",
	"node:events",
];

const BROWSER_MODULES: &[&str] = &[
	"@canvist/web",
	"@canvist/web/collab",
	"@canvist/web/full",
	"@canvist/web/menus",
	"@canvist/headless",
	"@canvist/headless/full",
];

fn normalize_server_module(specifier: &str) -> Option<&'static str> {
	let mapped = match specifier {
		"http" => "node:http",
		"events" => "node:events",
		other => other,
	};
	SERVER_MODULES.iter().copied().find(|m| *m == mapped)
}

fn normalize_browser_module(specifier: &str) -> Option<&'static str> {
	BROWSER_MODULES.iter().copied().find(|m| *m == specifier)
}

/// Extracts module specifiers imported by a TypeScript code snippet.
pub fn imports_of(source: &str) -> Vec<String> {
	let mut seen = HashSet::new();
	let mut result = Vec::new();
	let bytes = source.as_bytes();
	let mut i = 0;

	while i < bytes.len() {
		let word_start = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
		let kw_len = if word_start && bytes[i..].starts_with(b"from") {
			Some(4)
		} else if word_start && bytes[i..].starts_with(b"import") {
			Some(6)
		} else {
			None
		};

		if let Some(len) = kw_len {
			let after_kw = i + len;
			let boundary = bytes
				.get(after_kw)
				.is_none_or(|b| !(b.is_ascii_alphanumeric() || *b == b'_'));
			if boundary {
				let mut j = after_kw;
				while j < bytes.len() && bytes[j].is_ascii_whitespace() {
					j += 1;
				}
				if bytes.get(j) == Some(&b'(') {
					j += 1;
					while j < bytes.len() && bytes[j].is_ascii_whitespace() {
						j += 1;
					}
				}
				if let Some(&quote) = bytes.get(j)
					&& (quote == b'"' || quote == b'\'')
				{
					let spec_start = j + 1;
					if let Some(end_rel) = source[spec_start..].find(quote as char) {
						let spec = &source[spec_start..spec_start + end_rel];
						if !spec.is_empty() && seen.insert(spec.to_owned()) {
							result.push(spec.to_owned());
						}
						i = spec_start + end_rel + 1;
						continue;
					}
				}
			}
		}
		i += 1;
	}
	result
}

/// Determines whether a fenced snippet can run live in the docs sandbox (`"server"` or `"browser"`).
pub fn live_realm(lang: &str, meta: &str, code: &str) -> Option<&'static str> {
	if lang != "ts" {
		return None;
	}
	let flags: Vec<&str> = meta.split_whitespace().collect();
	if flags.contains(&"no_run") && !flags.contains(&"live") {
		return None;
	}
	let imports = imports_of(code);
	if imports.iter().any(|s| s.starts_with("@canvist/web")) {
		if imports
			.iter()
			.all(|s| normalize_browser_module(s).is_some())
		{
			return Some("browser");
		}
		return None;
	}
	if imports.iter().all(|s| normalize_server_module(s).is_some()) {
		Some("server")
	} else {
		None
	}
}

/// Accessible copy target description for a code block's language label.
pub fn copy_target(label: &str) -> String {
	let name = label.trim();
	if name.is_empty() {
		"code".to_owned()
	} else if name == "Diagram" {
		"diagram".to_owned()
	} else {
		format!("{name} code")
	}
}

fn language_display(base: &str) -> &'static str {
	match base {
		"bash" | "sh" => "Shell",
		"dart" => "Dart",
		"groovy" => "Groovy",
		"html" => "HTML",
		"json" => "JSON",
		"kotlin" => "Kotlin",
		"markdown" => "Markdown",
		"ruby" => "Ruby",
		"rust" => "Rust",
		"swift" => "Swift",
		"ts" | "typescript" => "TypeScript",
		"tsx" => "TSX",
		"vue" => "Vue",
		"xml" => "XML",
		"yaml" => "YAML",
		_ => "",
	}
}

/// Whether `s` contains Unicode box-drawing characters (`U+2500..=U+257F`).
pub fn has_box_drawing(s: &str) -> bool {
	s.chars().any(|ch| ('\u{2500}'..='\u{257F}').contains(&ch))
}

fn strip_tags(html: &str) -> String {
	let mut out = String::with_capacity(html.len());
	let mut in_tag = false;
	for ch in html.chars() {
		match ch {
			'<' => in_tag = true,
			'>' => in_tag = false,
			_ if !in_tag => out.push(ch),
			_ => {}
		}
	}
	out
}

fn decode_basic_entities(text: &str) -> String {
	text.replace("&lt;", "<")
		.replace("&gt;", ">")
		.replace("&quot;", "\"")
		.replace("&#x27;", "'")
		.replace("&#39;", "'")
		.replace("&amp;", "&")
}

fn escape_attr(text: &str) -> String {
	text.replace('&', "&amp;")
		.replace('"', "&quot;")
		.replace('<', "&lt;")
}

fn escape_text(text: &str) -> String {
	text.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
}

fn pre_lines(pre: &str) -> Vec<String> {
	let with_breaks = pre
		.replace("</span><span class=\"line\">", "\n")
		.replace("</span>\n<span class=\"line\">", "\n")
		.replace("</span><span class=\"lk-line\">", "\n");
	decode_basic_entities(&strip_tags(&with_breaks))
		.split('\n')
		.map(str::to_owned)
		.collect()
}

/// Generates an accessible textual summary of a box-drawing diagram.
pub fn diagram_text(pre: &str) -> String {
	let mut bands: Vec<Vec<String>> = vec![Vec::new()];
	for line in pre_lines(pre) {
		let trimmed = line.trim();
		if trimmed.starts_with(['┌', '├', '└', '╞', '╘', '╒']) {
			if bands.last().is_some_and(|band| !band.is_empty()) {
				bands.push(Vec::new());
			}
			continue;
		}
		let cleaned = trimmed
			.trim_start_matches(['│', '║'])
			.trim_end_matches(['│', '║'])
			.trim();
		if !cleaned.is_empty() {
			let normalized = collapse_middle_dot(cleaned);
			if let Some(band) = bands.last_mut() {
				band.push(normalized);
			}
		}
	}

	let items: Vec<String> = bands
		.into_iter()
		.filter(|band| !band.is_empty())
		.map(|band| {
			let mut iter = band.into_iter();
			let first = iter.next().unwrap_or_default();
			let rest: Vec<String> = iter.collect();
			if rest.is_empty() {
				first
			} else {
				format!("{first}: {}", rest.join(", "))
			}
		})
		.collect();

	if items.is_empty() {
		"Diagram".to_owned()
	} else {
		let joined = items
			.iter()
			.map(|item| item.trim_end_matches(['.', ':']))
			.collect::<Vec<_>>()
			.join(". ");
		format!("Diagram, top to bottom. {joined}.")
	}
}

fn collapse_middle_dot(s: &str) -> String {
	let parts: Vec<&str> = s.split('·').map(str::trim).collect();
	if parts.len() <= 1 {
		s.to_owned()
	} else {
		parts.join(", ")
	}
}

/// Converts `<figure ... class="lk-code">...<pre><code>...</code></pre>...</figure>`
/// produced by `leptoskit_docs` into `<pre class="astro-code" data-language="..." ...><code>...</code></pre>`,
/// preserving `data-live` from the original Markdown fence metadata.
pub fn normalize_lk_code_figures(html: &str, fences: &[CodeFenceInfo]) -> String {
	if !html.contains("class=\"lk-code\"") {
		return html.to_owned();
	}
	let mut out = String::with_capacity(html.len());
	let mut cursor = 0;
	let mut fence_idx = 0usize;

	while let Some(rel) = html[cursor..].find("<figure") {
		let fig_start = cursor + rel;
		let Some(open_end_rel) = html[fig_start..].find('>') else {
			break;
		};
		let open_tag = &html[fig_start..=(fig_start + open_end_rel)];
		if !open_tag.contains("class=\"lk-code\"") {
			out.push_str(&html[cursor..=(fig_start + open_end_rel)]);
			cursor = fig_start + open_end_rel + 1;
			continue;
		}
		let Some(fig_close_rel) = html[fig_start..].find("</figure>") else {
			break;
		};
		let fig_end = fig_start + fig_close_rel + "</figure>".len();
		out.push_str(&html[cursor..fig_start]);

		let figure_html = &html[fig_start..fig_end];
		let fallback_lang = extract_attr(open_tag, "data-lang").unwrap_or("");
		let fence = fences.get(fence_idx);
		fence_idx += 1;

		let lang = fence
			.map(|info| info.lang.as_str())
			.filter(|l| !l.is_empty())
			.unwrap_or(fallback_lang);
		let live = fence.and_then(|info| live_realm(&info.lang, &info.meta, &info.code));

		if let Some(pre_rel) = figure_html.find("<pre")
			&& let Some(pre_close_rel) = figure_html[pre_rel..].find("</pre>")
		{
			let pre_inner_start = figure_html[pre_rel..].find('>').map(|i| pre_rel + i + 1);
			if let Some(inner_start) = pre_inner_start {
				let inner = &figure_html[inner_start..pre_rel + pre_close_rel];
				// Strip `aria-hidden="true"` that leptoskit_docs sets on diagram `<code>`.
				let clean_inner = inner.replacen("<code aria-hidden=\"true\">", "<code>", 1);
				out.push_str("<pre class=\"astro-code\" data-language=\"");
				out.push_str(&escape_attr(lang));
				out.push('"');
				if let Some(realm) = live {
					out.push_str(" data-live=\"");
					out.push_str(realm);
					out.push('"');
				}
				out.push('>');
				out.push_str(&clean_inner);
				out.push_str("</pre>");
			}
		} else {
			out.push_str(figure_html);
		}

		cursor = fig_end;
	}

	out.push_str(&html[cursor..]);
	out
}

/// Removes `leptoskit_docs`'s `<a ... class="lk-anchor">#</a>` from headings so
/// [`anchor_headings`] can emit canvist's `.docs-h` / `.docs-anchor` markup.
fn strip_lk_anchors(html: &str) -> String {
	if !html.contains("class=\"lk-anchor\"") {
		return html.to_owned();
	}
	let mut out = String::with_capacity(html.len());
	let mut cursor = 0;
	while let Some(rel) = html[cursor..].find("<a ") {
		let start = cursor + rel;
		let Some(close_rel) = html[start..].find("</a>") else {
			break;
		};
		let end = start + close_rel + "</a>".len();
		let slice = &html[start..end];
		if slice.contains("class=\"lk-anchor\"") {
			out.push_str(&html[cursor..start]);
			cursor = end;
		} else {
			out.push_str(&html[cursor..start + 3]);
			cursor = start + 3;
		}
	}
	out.push_str(&html[cursor..]);
	out
}

/// Unwraps `leptoskit_docs`'s `<div class="lk-table...">...<table ...>...</table></div>`
/// wrappers so [`wrap_tables`] wraps each table cleanly in `.docs-table`.
fn unwrap_lk_tables(html: &str) -> String {
	if !html.contains("lk-table") {
		return html.to_owned();
	}
	let mut out = String::with_capacity(html.len());
	let mut cursor = 0;

	while let Some(rel) = html[cursor..].find("<div ") {
		let start = cursor + rel;
		let Some(open_end_rel) = html[start..].find('>') else {
			break;
		};
		let open_tag = &html[start..=(start + open_end_rel)];
		let depth_to_unwrap = if open_tag.contains("class=\"lk-table-dense\"") {
			3usize
		} else if open_tag.contains("class=\"lk-table\"") {
			2usize
		} else {
			0usize
		};

		if depth_to_unwrap == 0 {
			out.push_str(&html[cursor..=(start + open_end_rel)]);
			cursor = start + open_end_rel + 1;
			continue;
		}

		if let Some(table_rel) = html[start..].find("<table")
			&& let Some(table_end_rel) = html[start + table_rel..].find("</table>")
		{
			let table_start = start + table_rel;
			let table_end = table_start + table_end_rel + "</table>".len();
			let mut after_divs = table_end;
			let mut ok = true;
			for _ in 0..depth_to_unwrap {
				let rest = &html[after_divs..];
				let ws = rest.len() - rest.trim_start().len();
				if rest[ws..].starts_with("</div>") {
					after_divs += ws + "</div>".len();
				} else {
					ok = false;
					break;
				}
			}
			if ok {
				out.push_str(&html[cursor..start]);
				out.push_str(&html[table_start..table_end]);
				cursor = after_divs;
				continue;
			}
		}

		out.push_str(&html[cursor..=(start + open_end_rel)]);
		cursor = start + open_end_rel + 1;
	}

	out.push_str(&html[cursor..]);
	out
}

/// Replaces `<h1 class="brand-title">...</h1>` with an inline `<use href="#canvist-lockup">`.
fn name_brand_title(html: &str) -> String {
	let marker = "<h1 class=\"brand-title\">";
	let Some(start) = html.find(marker) else {
		return html.to_owned();
	};
	let Some(end_rel) = html[start..].find("</h1>") else {
		return html.to_owned();
	};
	let end = start + end_rel + "</h1>".len();
	let replacement = "<h1 class=\"brand-title\"><svg class=\"brand-title__mark\" viewBox=\"0 0 \
	                   240.1 64\" aria-hidden=\"true\" focusable=\"false\"><use \
	                   href=\"#canvist-lockup\"></use></svg><span \
	                   class=\"visually-hidden\">canvist documentation</span></h1>";
	format!("{}{replacement}{}", &html[..start], &html[end..])
}

/// Applies `transform` only to segments outside `<pre ...>...</pre>`.
fn outside_pre(html: &str, mut transform: impl FnMut(&str) -> String) -> String {
	let mut out = String::with_capacity(html.len());
	let mut cursor = 0;

	while let Some(rel) = html[cursor..].find("<pre") {
		let start = cursor + rel;
		let after_pre = html.as_bytes().get(start + 4).copied();
		if !matches!(after_pre, Some(b'>' | b' ' | b'\t' | b'\n')) {
			out.push_str(&transform(&html[cursor..start + 4]));
			cursor = start + 4;
			continue;
		}
		if start > cursor {
			out.push_str(&transform(&html[cursor..start]));
		}
		if let Some(close_rel) = html[start..].find("</pre>") {
			let end = start + close_rel + "</pre>".len();
			out.push_str(&html[start..end]);
			cursor = end;
		} else {
			out.push_str(&html[start..]);
			return out;
		}
	}

	if cursor < html.len() {
		out.push_str(&transform(&html[cursor..]));
	}
	out
}

/// Splits HTML into alternating text and `<tag>` pieces.
fn split_tags(html: &str) -> Vec<&str> {
	let mut pieces = Vec::new();
	let mut cursor = 0;
	while let Some(rel) = html[cursor..].find('<') {
		let start = cursor + rel;
		if start > cursor {
			pieces.push(&html[cursor..start]);
		}
		if let Some(end_rel) = html[start..].find('>') {
			pieces.push(&html[start..=start + end_rel]);
			cursor = start + end_rel + 1;
		} else {
			pieces.push(&html[start..]);
			return pieces;
		}
	}
	if cursor < html.len() {
		pieces.push(&html[cursor..]);
	}
	pieces
}

fn wrap_compounds_in_plain(text: &str, max_len: Option<usize>) -> String {
	let mut out = String::with_capacity(text.len());
	let chars: Vec<(usize, char)> = text.char_indices().collect();
	let mut i = 0;
	while i < chars.len() {
		let (byte_start, ch) = chars[i];
		if ch.is_alphanumeric() {
			let mut j = i;
			let mut has_hyphen_part = false;
			while j < chars.len() {
				if chars[j].1.is_alphanumeric() {
					j += 1;
				} else if chars[j].1 == '-'
					&& j + 1 < chars.len()
					&& chars[j + 1].1.is_alphanumeric()
				{
					has_hyphen_part = true;
					j += 1;
				} else {
					break;
				}
			}
			let byte_end = if j < chars.len() {
				chars[j].0
			} else {
				text.len()
			};
			let word = &text[byte_start..byte_end];
			let within_limit = max_len.is_none_or(|limit| word.chars().count() <= limit);
			if has_hyphen_part && within_limit {
				out.push_str("<span class=\"docs-nw\">");
				out.push_str(word);
				out.push_str("</span>");
			} else {
				out.push_str(word);
			}
			i = j;
		} else {
			out.push(ch);
			i += 1;
		}
	}
	out
}

fn keep_compounds_in(inner: &str) -> String {
	let mut code_depth = 0usize;
	let mut out = String::with_capacity(inner.len());
	for part in split_tags(inner) {
		if part.starts_with('<') {
			if part.starts_with("<code") && matches!(part.as_bytes().get(5), Some(b'>' | b' ')) {
				code_depth += 1;
			} else if part == "</code>" {
				code_depth = code_depth.saturating_sub(1);
			}
			out.push_str(part);
		} else if code_depth > 0 {
			out.push_str(part);
		} else {
			out.push_str(&wrap_compounds_in_plain(part, None));
		}
	}
	out
}

/// Plain text (a heading for "On this page") as HTML with hyphenated words kept whole.
pub fn keep_compounds_in_text(text: &str) -> String {
	keep_compounds_in(&escape_text(text))
}

fn keep_compounds_whole(html: &str) -> String {
	outside_pre(html, |part| {
		let headings_done = transform_tag_pair(part, &["h1", "h2", "h3"], |tag, attrs, inner| {
			format!("<{tag}{attrs}>{}</{tag}>", keep_compounds_in(inner))
		});
		transform_tag_pair(&headings_done, &["a"], |_tag, attrs, inner| {
			let body = if inner.contains("docs-nw") {
				inner.to_owned()
			} else {
				keep_compounds_in(inner)
			};
			format!("<a{attrs}>{body}</a>")
		})
	})
}

fn transform_tag_pair(
	html: &str,
	tags: &[&str],
	mut f: impl FnMut(&str, &str, &str) -> String,
) -> String {
	let mut out = String::with_capacity(html.len());
	let mut cursor = 0;

	while cursor < html.len() {
		let Some(lt_rel) = html[cursor..].find('<') else {
			out.push_str(&html[cursor..]);
			break;
		};
		let start = cursor + lt_rel;
		out.push_str(&html[cursor..start]);

		let matched = tags.iter().copied().find(|tag| {
			html[start + 1..].starts_with(tag)
				&& matches!(
					html.as_bytes().get(start + 1 + tag.len()),
					Some(b'>' | b' ' | b'\t' | b'\n')
				)
		});

		if let Some(tag) = matched
			&& let Some(open_end_rel) = html[start..].find('>')
		{
			let attrs = &html[start + 1 + tag.len()..start + open_end_rel];
			let inner_start = start + open_end_rel + 1;
			let close_tag = format!("</{tag}>");
			if let Some(close_rel) = html[inner_start..].find(&close_tag) {
				let inner = &html[inner_start..inner_start + close_rel];
				out.push_str(&f(tag, attrs, inner));
				cursor = inner_start + close_rel + close_tag.len();
				continue;
			}
		}

		out.push('<');
		cursor = start + 1;
	}

	out
}

const MAX_PROSE_COMPOUND: usize = 18;
const MAX_SHORT_LINK_WORDS: usize = 3;
const MAX_SHORT_LINK_LENGTH: usize = 24;

fn keep_prose_whole(html: &str) -> String {
	outside_pre(html, |part| {
		let linked = transform_tag_pair(part, &["a"], |_tag, attrs, inner| {
			if attrs.contains("class=") {
				return format!("<a{attrs}>{inner}</a>");
			}
			let text = strip_tags(inner);
			let text = replace_entities_with_x(&text);
			let trimmed = text.trim();
			let words = trimmed.split_whitespace().count();
			if words == 0
				|| words > MAX_SHORT_LINK_WORDS
				|| trimmed.chars().count() > MAX_SHORT_LINK_LENGTH
			{
				format!("<a{attrs}>{inner}</a>")
			} else {
				format!("<a class=\"docs-link-nw\"{attrs}>{inner}</a>")
			}
		});

		let mut skip = 0usize;
		let mut opens: Vec<bool> = Vec::new();
		let mut out = String::with_capacity(linked.len());

		for piece in split_tags(&linked) {
			if piece.starts_with("</") {
				if (piece == "</code>" || piece == "</a>" || piece == "</span>")
					&& opens.pop() == Some(true)
				{
					skip = skip.saturating_sub(1);
				}
				out.push_str(piece);
			} else if piece.starts_with('<') {
				let is_code = piece.starts_with("<code")
					&& matches!(piece.as_bytes().get(5), Some(b'>' | b' '));
				let is_a =
					piece.starts_with("<a") && matches!(piece.as_bytes().get(2), Some(b'>' | b' '));
				let is_span = piece.starts_with("<span")
					&& matches!(piece.as_bytes().get(5), Some(b'>' | b' '));
				if (is_code || is_a || is_span) && !piece.ends_with("/>") {
					let skips = !is_span || piece.contains("docs-nw");
					opens.push(skips);
					if skips {
						skip += 1;
					}
				}
				out.push_str(piece);
			} else if skip > 0 {
				out.push_str(piece);
			} else {
				out.push_str(&wrap_compounds_in_plain(piece, Some(MAX_PROSE_COMPOUND)));
			}
		}
		out
	})
}

fn replace_entities_with_x(input: &str) -> String {
	let mut out = String::with_capacity(input.len());
	let mut cursor = 0;
	while let Some(rel) = input[cursor..].find('&') {
		let start = cursor + rel;
		out.push_str(&input[cursor..start]);
		if let Some(semi) = input[start + 1..].find(';') {
			let body = &input[start + 1..start + 1 + semi];
			if !body.is_empty() && !body.contains(char::is_whitespace) && body.len() <= 12 {
				out.push('x');
				cursor = start + 1 + semi + 1;
				continue;
			}
		}
		out.push('&');
		cursor = start + 1;
	}
	out.push_str(&input[cursor..]);
	out
}

fn glyph_class(ch: char) -> Option<&'static str> {
	match ch {
		'→' => Some("rarr"),
		'←' => Some("larr"),
		'↔' => Some("harr"),
		'↑' => Some("uarr"),
		'↓' => Some("darr"),
		'≤' => Some("le"),
		'≥' => Some("ge"),
		'≠' => Some("ne"),
		'℠' => Some("sm"),
		'−' => Some("minus"),
		'▸' => Some("tri"),
		'›' => Some("rsaquo"),
		_ => None,
	}
}

fn cell_glyph_class(ch: char) -> Option<&'static str> {
	match ch {
		'→' => Some("rarr"),
		'⌘' => Some("cmd"),
		'⇧' => Some("shift"),
		'⌥' => Some("opt"),
		'⌃' => Some("ctrl"),
		_ => None,
	}
}

fn draw_glyphs(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	for ch in text.chars() {
		if let Some(name) = glyph_class(ch) {
			out.push_str("<span class=\"docs-glyph docs-glyph--");
			out.push_str(name);
			out.push_str("\">");
			out.push(ch);
			out.push_str("</span>");
		} else {
			out.push(ch);
		}
	}
	out
}

fn draw_cell_glyphs(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	for ch in text.chars() {
		if let Some(name) = cell_glyph_class(ch) {
			out.push_str("<span class=\"docs-glyph docs-glyph--cell docs-glyph--");
			out.push_str(name);
			out.push_str("\">");
			out.push(ch);
			out.push_str("</span>");
		} else {
			out.push(ch);
		}
	}
	out
}

fn superscript_digit(ch: char) -> Option<char> {
	match ch {
		'⁰' => Some('0'),
		'¹' => Some('1'),
		'²' => Some('2'),
		'³' => Some('3'),
		'⁴' => Some('4'),
		'⁵' => Some('5'),
		'⁶' => Some('6'),
		'⁷' => Some('7'),
		'⁸' => Some('8'),
		'⁹' => Some('9'),
		_ => None,
	}
}

fn is_superscript(ch: char) -> bool {
	superscript_digit(ch).is_some()
}

fn superscript_number(digits: &str) -> String {
	digits
		.trim()
		.chars()
		.filter_map(superscript_digit)
		.collect()
}

fn note_numbers(html: &str) -> HashSet<String> {
	let mut notes = HashSet::new();
	let mut cursor = 0;
	while let Some(rel) = html[cursor..].find("<p>") {
		let start = cursor + rel + 3;
		let Some(end_rel) = html[start..].find("</p>") else {
			break;
		};
		let body = &html[start..start + end_rel];
		let trimmed = body.trim_start();
		if trimmed.chars().next().is_some_and(is_superscript) {
			// Scan opening and sentence-starting superscripts followed by a space.
			let chars: Vec<(usize, char)> = body.char_indices().collect();
			let mut i = 0;
			while i < chars.len() {
				let at_start = body[..chars[i].0].trim().is_empty();
				let after_period = body[..chars[i].0].ends_with(". ");
				if (at_start || after_period) && is_superscript(chars[i].1) {
					let mut j = i;
					while j < chars.len() && is_superscript(chars[j].1) {
						j += 1;
					}
					if j < chars.len() && chars[j].1 == ' ' {
						let end_byte = chars[j].0;
						notes.insert(superscript_number(&body[chars[i].0..end_byte]));
					}
					i = j;
					continue;
				}
				i += 1;
			}
		}
		cursor = start + end_rel + 4;
	}
	notes
}

fn footnote_html(
	number: &str,
	is_note: bool,
	notes: &HashSet<String>,
	placed: &mut HashSet<String>,
	referenced: &mut HashSet<String>,
) -> String {
	if is_note && !placed.contains(number) {
		placed.insert(number.to_owned());
		if referenced.contains(number) {
			return format!(
				"<sup class=\"docs-note-num\" id=\"note-{number}\"><a class=\"docs-note-back\" \
				 href=\"#ref-{number}\"><span class=\"visually-hidden\">Note </span>{number}<span \
				 aria-hidden=\"true\">↑</span><span class=\"visually-hidden\">, back to \
				 reference</span></a></sup>"
			);
		}
		return format!(
			"<sup class=\"docs-note-num\" id=\"note-{number}\"><span \
			 class=\"visually-hidden\">Note </span>{number}</sup>"
		);
	}
	if !is_note && notes.contains(number) {
		let id_attr = if referenced.contains(number) {
			String::new()
		} else {
			format!(" id=\"ref-{number}\"")
		};
		referenced.insert(number.to_owned());
		return format!(
			"<sup{id_attr}><a class=\"docs-note-ref\" href=\"#note-{number}\"><span \
			 class=\"visually-hidden\"> note </span>{number}</a></sup>"
		);
	}
	format!("<sup>{number}</sup>")
}

fn nbsp_after_comparisons(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	let mut cursor = 0;
	let tokens = ["&lt; ", "&gt; ", "&LT; ", "&GT; ", "< ", "> ", "≤ ", "≥ "];
	while cursor < text.len() {
		let rest = &text[cursor..];
		if let Some(tok) = tokens.iter().find(|t| rest.starts_with(*t)) {
			out.push_str(&tok[..tok.len() - 1]);
			out.push('\u{00a0}');
			cursor += tok.len();
			continue;
		}
		if let Some(ch) = rest.chars().next() {
			out.push(ch);
			cursor += ch.len_utf8();
		} else {
			break;
		}
	}
	out
}

fn keep_markers_on_words(html: &str) -> String {
	if !html.contains("class=\"docs-note-ref\"") {
		return html.to_owned();
	}
	let mut out = String::with_capacity(html.len());
	let mut cursor = 0;
	while let Some(rel) = html[cursor..].find("<sup") {
		let sup_start = cursor + rel;
		let Some(sup_close_rel) = html[sup_start..].find("</sup>") else {
			break;
		};
		let sup_end = sup_start + sup_close_rel + "</sup>".len();
		let sup_slice = &html[sup_start..sup_end];
		if sup_slice.contains("class=\"docs-note-ref\"") {
			let prefix = &html[cursor..sup_start];
			let word_start = prefix
				.rfind(|ch: char| ch.is_whitespace() || ch == '<' || ch == '>')
				.map_or(0, |idx| {
					idx + prefix[idx..].chars().next().map_or(1, char::len_utf8)
				});
			if word_start < prefix.len() {
				out.push_str(&prefix[..word_start]);
				out.push_str("<span class=\"docs-nobr\">");
				out.push_str(&prefix[word_start..]);
				out.push_str(sup_slice);
				out.push_str("</span>");
				cursor = sup_end;
				continue;
			}
		}
		out.push_str(&html[cursor..sup_end]);
		cursor = sup_end;
	}
	out.push_str(&html[cursor..]);
	out
}

fn typeset_text(
	text: &str,
	in_note: bool,
	notes: &HashSet<String>,
	placed: &mut HashSet<String>,
	referenced: &mut HashSet<String>,
) -> String {
	let comp = nbsp_after_comparisons(text);
	let mut with_sups = String::with_capacity(comp.len());
	let chars: Vec<(usize, char)> = comp.char_indices().collect();
	let mut i = 0;
	while i < chars.len() {
		let (start_byte, ch) = chars[i];
		let is_space_before_sup =
			ch == ' ' && i + 1 < chars.len() && is_superscript(chars[i + 1].1);
		if is_space_before_sup || is_superscript(ch) {
			let sup_idx = if is_space_before_sup { i + 1 } else { i };
			let mut j = sup_idx;
			while j < chars.len() && is_superscript(chars[j].1) {
				j += 1;
			}
			let end_byte = if j < chars.len() {
				chars[j].0
			} else {
				comp.len()
			};
			let before = &comp[..start_byte];
			let opens_note =
				in_note && (before.trim().is_empty() || before.trim_end().ends_with('.'));
			let sup_start_byte = chars[sup_idx].0;
			let num = superscript_number(&comp[sup_start_byte..end_byte]);
			with_sups.push_str(&footnote_html(&num, opens_note, notes, placed, referenced));
			i = j;
			continue;
		}
		with_sups.push(ch);
		i += 1;
	}

	let drawn = draw_glyphs(&with_sups);
	keep_markers_on_words(&drawn)
}

fn typeset(html: &str) -> String {
	let notes = note_numbers(html);
	let mut placed = HashSet::new();
	let mut referenced = HashSet::new();
	let mut block = 0usize;
	let mut pre = 0usize;
	let mut code = 0usize;
	let mut paragraph = false;
	let mut in_note = false;
	let mut out = String::with_capacity(html.len());

	for part in split_tags(html) {
		if part.starts_with('<') {
			let opens_block = (part.starts_with("<pre")
				&& matches!(part.as_bytes().get(4), Some(b'>' | b' ')))
				|| (part.starts_with("<script")
					&& matches!(part.as_bytes().get(7), Some(b'>' | b' ')))
				|| (part.starts_with("<style")
					&& matches!(part.as_bytes().get(6), Some(b'>' | b' ')));
			if opens_block {
				block += 1;
				if part.starts_with("<pre") {
					pre += 1;
				}
			} else if part == "</pre>" || part == "</script>" || part == "</style>" {
				block = block.saturating_sub(1);
				if part == "</pre>" {
					pre = pre.saturating_sub(1);
				}
			} else if part.starts_with("<code")
				&& matches!(part.as_bytes().get(5), Some(b'>' | b' '))
			{
				code += 1;
			} else if part == "</code>" {
				code = code.saturating_sub(1);
			} else if part == "<p>" {
				paragraph = true;
				in_note = false;
			} else if part == "</p>" {
				paragraph = false;
				in_note = false;
			}
			out.push_str(part);
			continue;
		}
		if part.is_empty() {
			continue;
		}
		if block > 0 {
			if pre > 0 && block == pre {
				out.push_str(&draw_cell_glyphs(part));
			} else {
				out.push_str(part);
			}
		} else if code > 0 {
			out.push_str(&draw_glyphs(part));
		} else {
			if paragraph {
				in_note = part.trim_start().chars().next().is_some_and(is_superscript);
				paragraph = false;
			}
			out.push_str(&typeset_text(
				part,
				in_note,
				&notes,
				&mut placed,
				&mut referenced,
			));
		}
	}
	out
}

fn tighten_parens(html: &str) -> String {
	outside_pre(html, |part| {
		// Opening `(` right before `<code` or `<a ...><code`.
		let mut step1 = String::with_capacity(part.len());
		let bytes = part.as_bytes();
		let mut i = 0;
		while i < bytes.len() {
			if bytes[i] == b'(' {
				let rest = &part[i + 1..];
				let followed_by_code = rest.starts_with("<code")
					&& matches!(rest.as_bytes().get(5), Some(b'>' | b' '));
				let followed_by_a_code = rest.starts_with("<a")
					&& matches!(rest.as_bytes().get(2), Some(b'>' | b' '))
					&& rest.find('>').is_some_and(|gt| {
						let after_a = &rest[gt + 1..];
						after_a.starts_with("<code")
							&& matches!(after_a.as_bytes().get(5), Some(b'>' | b' '))
					});
				if followed_by_code || followed_by_a_code {
					step1.push_str("<span class=\"docs-paren-open\">(</span>");
					i += 1;
					continue;
				}
			}
			if let Some(ch) = part[i..].chars().next() {
				step1.push(ch);
				i += ch.len_utf8();
			} else {
				break;
			}
		}

		// Closing `)` right after `</code>` or `</code></a>`.
		step1
			.replace(
				"</code></a>)",
				"</code></a><span class=\"docs-paren-close\">)</span>",
			)
			.replace(
				"</code>)",
				"</code><span class=\"docs-paren-close\">)</span>",
			)
	})
}

fn keep_last_words_together(html: &str) -> String {
	outside_pre(html, |part| {
		transform_tag_pair(part, &["p"], |_tag, attrs, body| {
			if !attrs.is_empty() {
				return format!("<p{attrs}>{body}</p>");
			}
			let plain = strip_tags(body);
			if plain.split_whitespace().count() <= 8 {
				return format!("<p>{body}</p>");
			}
			let mut pieces: Vec<String> = split_tags(body).into_iter().map(str::to_owned).collect();
			let mut depth = 0usize;
			let mut last_idx: Option<usize> = None;
			let mut last_depth = 0usize;
			for (idx, piece) in pieces.iter().enumerate() {
				let opens_skip = (piece.starts_with("<code")
					&& matches!(piece.as_bytes().get(5), Some(b'>' | b' ')))
					|| (piece.starts_with("<a")
						&& matches!(piece.as_bytes().get(2), Some(b'>' | b' ')));
				if opens_skip {
					depth += 1;
				} else if piece == "</code>" || piece == "</a>" {
					depth = depth.saturating_sub(1);
				} else if !piece.starts_with('<') && !piece.trim().is_empty() {
					last_idx = Some(idx);
					last_depth = depth;
				}
			}
			if let Some(idx) = last_idx
				&& last_depth == 0
			{
				pieces[idx] = join_last_two_words(&pieces[idx]);
			}
			format!("<p>{}</p>", pieces.join(""))
		})
	})
}

fn join_last_two_words(text: &str) -> String {
	let trimmed_end = text.trim_end();
	let trailing = &text[trimmed_end.len()..];
	let Some(space_pos) = trimmed_end.rfind(' ') else {
		return text.to_owned();
	};
	let last_word = &trimmed_end[space_pos + 1..];
	let core =
		last_word.trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '”', '’', '"', '…']);
	let core_len = core.chars().count();
	if (1..=8).contains(&core_len)
		&& core
			.chars()
			.all(|c| c.is_alphanumeric() || matches!(c, '’' | '\'' | '-'))
		&& !trimmed_end[..space_pos].ends_with(char::is_whitespace)
		&& !trimmed_end[..space_pos].is_empty()
	{
		format!("{}\u{00a0}{last_word}{trailing}", &trimmed_end[..space_pos])
	} else {
		text.to_owned()
	}
}

fn anchor_headings(html: &str) -> String {
	transform_tag_pair(html, &["h2", "h3", "h4"], |tag, attrs, inner| {
		let Some(id) = extract_attr(attrs, "id") else {
			return format!("<{tag}{attrs}>{inner}</{tag}>");
		};
		let level = &tag[1..];
		let name = strip_tags(inner).replace('"', "&quot;");
		let name = name.trim();
		format!(
			"<div class=\"docs-h docs-h--{level}\"><{tag} id=\"{id}\">{inner}</{tag}><a \
			 class=\"docs-anchor\" href=\"#{id}\" aria-label=\"Link to section: \
			 {name}\"></a></div>"
		)
	})
}

const SHORT_CODE: usize = 24;

fn visible_length(inner: &str) -> usize {
	replace_entities_with_x(&strip_tags(inner)).chars().count()
}

fn break_at_separators(inner: &str) -> String {
	let mut out = String::with_capacity(inner.len());
	for part in split_tags(inner) {
		if part.starts_with('<') {
			out.push_str(part);
			continue;
		}
		let chars: Vec<char> = part.chars().collect();
		for (idx, &ch) in chars.iter().enumerate() {
			out.push(ch);
			if (ch == '/' || ch == '_')
				&& let Some(&next) = chars.get(idx + 1)
				&& !next.is_whitespace()
				&& next != '/'
				&& next != '_'
			{
				out.push_str("<wbr>");
			}
		}
	}
	out
}

fn keep_short_code_whole(html: &str) -> String {
	outside_pre(html, |part| {
		transform_tag_pair(part, &["code"], |_tag, _attrs, inner| {
			// Strip any `<wbr>` leptoskit_docs added so we apply canvist's own threshold cleanly.
			let clean = inner.replace("<wbr>", "");
			if visible_length(&clean) <= SHORT_CODE {
				format!("<code class=\"docs-nw\">{clean}</code>")
			} else {
				format!("<code>{}</code>", break_at_separators(&clean))
			}
		})
	})
}

fn cell_text(cell: &str) -> String {
	strip_tags(cell)
		.replace("&lt;", "<")
		.replace("&gt;", ">")
		.replace("&nbsp;", " ")
		.replace("&#160;", " ")
		.replace("&#xa0;", " ")
		.trim()
		.to_owned()
}

fn is_measurement(text: &str) -> bool {
	let trimmed = text.trim_start();
	let rest = trimmed
		.strip_prefix(['<', '>', '≤', '≥', '~', '≈', '±', '+', '−', '-'])
		.unwrap_or(trimmed)
		.trim_start();
	rest.chars().next().is_some_and(|ch| ch.is_ascii_digit())
}

fn is_neutral(text: &str) -> bool {
	let lower = text.trim().to_ascii_lowercase();
	matches!(
		lower.as_str(),
		"" | "—"
			| "–"
			| "-"
			| "n/a"
			| "none"
			| "custom"
			| "negotiated"
			| "unlimited"
			| "contact us"
	)
}

fn extract_tag_inners<'a>(html: &'a str, tag: &str) -> Vec<&'a str> {
	let mut result = Vec::new();
	let mut cursor = 0;
	let open_prefix = format!("<{tag}");
	let close_tag = format!("</{tag}>");
	while let Some(rel) = html[cursor..].find(&open_prefix) {
		let start = cursor + rel;
		let after_name = html.as_bytes().get(start + open_prefix.len()).copied();
		if !matches!(after_name, Some(b'>' | b' ' | b'\t' | b'\n')) {
			cursor = start + open_prefix.len();
			continue;
		}
		let Some(open_end) = html[start..].find('>') else {
			break;
		};
		let inner_start = start + open_end + 1;
		let Some(close_rel) = html[inner_start..].find(&close_tag) else {
			break;
		};
		result.push(&html[inner_start..inner_start + close_rel]);
		cursor = inner_start + close_rel + close_tag.len();
	}
	result
}

fn align_numbers(table: &str) -> String {
	let rows = extract_tag_inners(table, "tr");
	let body: Vec<Vec<String>> = rows
		.iter()
		.skip(1)
		.map(|row| {
			extract_tag_inners(row, "td")
				.into_iter()
				.map(cell_text)
				.collect()
		})
		.collect();
	let col_count = body.iter().map(Vec::len).max().unwrap_or(0);
	let mut numeric = HashSet::new();
	for col in 1..col_count {
		let cells: Vec<&str> = body
			.iter()
			.map(|r| r.get(col).map_or("", String::as_str))
			.filter(|text| !is_neutral(text))
			.collect();
		let numbers = cells.iter().filter(|text| is_measurement(text)).count();
		if numbers >= 2 && numbers * 5 >= cells.len() * 4 {
			numeric.insert(col);
		}
	}
	if numeric.is_empty() {
		return table.to_owned();
	}

	transform_tag_pair(table, &["tr"], |_tag, tr_attrs, inner| {
		let mut col = 0usize;
		let cells = transform_tag_pair(inner, &["th", "td"], |cell_tag, attrs, content| {
			let cur = col;
			col += 1;
			if !numeric.contains(&cur) || attrs.contains("align=") || attrs.contains("style=") {
				return format!("<{cell_tag}{attrs}>{content}</{cell_tag}>");
			}
			let figure = cell_tag == "td" && is_measurement(&cell_text(content));
			let cls = if figure {
				"docs-num docs-fig"
			} else {
				"docs-num"
			};
			format!("<{cell_tag} class=\"{cls}\"{attrs}>{content}</{cell_tag}>")
		});
		format!("<tr{tr_attrs}>{cells}</tr>")
	})
}

const LONG_KEY: usize = 22;

fn longest_key(table: &str) -> usize {
	let mut longest = 0usize;
	for row in extract_tag_inners(table, "tr") {
		let first = extract_tag_inners(row, "th")
			.into_iter()
			.next()
			.or_else(|| extract_tag_inners(row, "td").into_iter().next())
			.unwrap_or("");
		longest = longest.max(cell_text(first).chars().count());
	}
	longest
}

fn last_heading_text(before: &str) -> Option<String> {
	let mut last: Option<String> = None;
	let mut cursor = 0;
	while let Some(rel) = before[cursor..].find("<h") {
		let start = cursor + rel;
		let level = before.as_bytes().get(start + 2).copied();
		let after_level = before.as_bytes().get(start + 3).copied();
		if matches!(level, Some(b'1'..=b'4'))
			&& matches!(after_level, Some(b'>' | b' '))
			&& let Some(open_end) = before[start..].find('>')
		{
			let close = format!("</h{}>", level.unwrap() as char);
			if let Some(close_rel) = before[start + open_end + 1..].find(&close) {
				let inner = &before[start + open_end + 1..start + open_end + 1 + close_rel];
				let text = strip_tags(inner).trim().to_owned();
				if !text.is_empty() {
					last = Some(text);
				}
				cursor = start + open_end + 1 + close_rel + close.len();
				continue;
			}
		}
		cursor = start + 2;
	}
	last
}

fn wrap_tables(html: &str) -> String {
	if !html.contains("<table") {
		return html.to_owned();
	}
	let mut seen: HashMap<String, usize> = HashMap::new();
	let mut out = String::with_capacity(html.len() + 128);
	let mut cursor = 0;

	while let Some(rel) = html[cursor..].find("<table") {
		let start = cursor + rel;
		let after = html.as_bytes().get(start + 6).copied();
		if !matches!(after, Some(b'>' | b' ')) {
			out.push_str(&html[cursor..start + 6]);
			cursor = start + 6;
			continue;
		}
		let Some(close_rel) = html[start..].find("</table>") else {
			break;
		};
		let end = start + close_rel + "</table>".len();
		out.push_str(&html[cursor..start]);

		let table = &html[start..end];
		let base = match last_heading_text(&html[..start]) {
			Some(section) => format!("Table: {}", section.replace('"', "&quot;")),
			None => "Table".to_owned(),
		};
		let count = seen.entry(base.clone()).or_insert(0);
		*count += 1;
		let label = if *count == 1 {
			base
		} else {
			format!("{base} ({count})")
		};
		let classes = if longest_key(table) >= LONG_KEY {
			"docs-table docs-table--long-key"
		} else {
			"docs-table"
		};
		out.push_str("<div class=\"");
		out.push_str(classes);
		out.push_str("\" role=\"region\" aria-label=\"");
		out.push_str(&label);
		out.push_str("\" tabindex=\"0\">");
		out.push_str(&align_numbers(table));
		out.push_str("</div>");

		cursor = end;
	}

	out.push_str(&html[cursor..]);
	out
}

fn frame_code(html: &str) -> String {
	if !html.contains("<pre class=\"astro-code") {
		return html.to_owned();
	}
	let mut out = String::with_capacity(html.len() + 256);
	let mut cursor = 0;

	while let Some(rel) = html[cursor..].find("<pre class=\"astro-code") {
		let start = cursor + rel;
		let Some(close_rel) = html[start..].find("</pre>") else {
			break;
		};
		let end = start + close_rel + "</pre>".len();
		out.push_str(&html[cursor..start]);

		let source = &html[start..end];
		let diagram = has_box_drawing(source);
		let pre = if diagram {
			let label = escape_attr(&diagram_text(source));
			source.replacen(
				"<pre",
				&format!("<pre role=\"img\" aria-label=\"{label}\""),
				1,
			)
		} else {
			source.to_owned()
		};
		let lang = extract_attr(&pre, "data-language").unwrap_or("");
		let base_lang = lang.split(',').next().unwrap_or(lang);
		let name = if diagram {
			"Diagram"
		} else {
			language_display(base_lang)
		};
		let live = pre.contains("data-live=\"server\"") || pre.contains("data-live=\"browser\"");
		let copy_btn = format!(
			"<button type=\"button\" class=\"docs-copy\" data-copy-button \
			 data-copy-status=\"[data-docs-announce]\"><span class=\"docs-copy__word\"><span \
			 data-copy-word>Copy</span><span aria-hidden=\"true\">Selected</span></span><span \
			 class=\"visually-hidden\"> {}</span></button>",
			copy_target(name)
		);
		let run_btn = if live {
			"<button type=\"button\" class=\"docs-run\"><span>Run</span><span \
			 class=\"visually-hidden\"> this sample, and edit it live</span></button>"
		} else {
			""
		};
		let head = format!(
			"<div class=\"docs-code__head\"><span class=\"docs-code__lang\" \
			 aria-hidden=\"true\">{name}</span><div \
			 class=\"docs-code__actions\">{copy_btn}{run_btn}</div></div>"
		);
		let cls = if diagram {
			"docs-code docs-code--diagram"
		} else {
			"docs-code"
		};
		out.push_str("<div class=\"");
		out.push_str(cls);
		out.push_str("\">");
		out.push_str(&head);
		out.push_str(&pre);
		out.push_str("</div>");

		cursor = end;
	}

	out.push_str(&html[cursor..]);
	out
}

/// Whether the rendered docs HTML uses symbols from `geist-mono-symbols.woff2`.
pub fn sets_mono_symbols(html: &str) -> bool {
	const INLINE_SYMBOLS: &[char] = &['©', '®', '™', '±', '«', '»', '½', '¼', '¾', '²', '³', '‹'];
	const PRE_SYMBOLS: &[char] = &['›', '↑', '↓'];

	let mut cursor = 0;
	while let Some(rel) = html[cursor..].find("<code") {
		let start = cursor + rel;
		if let Some(open_end) = html[start..].find('>')
			&& let Some(close_rel) = html[start + open_end + 1..].find("</code>")
		{
			let inner = &html[start + open_end + 1..start + open_end + 1 + close_rel];
			if inner.chars().any(|ch| INLINE_SYMBOLS.contains(&ch)) {
				return true;
			}
			cursor = start + open_end + 1 + close_rel + "</code>".len();
			continue;
		}
		cursor = start + 5;
	}

	cursor = 0;
	while let Some(rel) = html[cursor..].find("<pre") {
		let start = cursor + rel;
		if let Some(close_rel) = html[start..].find("</pre>") {
			let plain = strip_tags(&html[start..start + close_rel]);
			if plain.chars().any(|ch| PRE_SYMBOLS.contains(&ch)) {
				return true;
			}
			cursor = start + close_rel + "</pre>".len();
			continue;
		}
		break;
	}

	false
}

/// Splits a docs article after its `<h1>` and opening lede `<p>` so the narrow
/// inline "On this page" disclosure sits between the lede and the body.
pub fn split_after_lede(html: &str) -> (&str, &str) {
	let Some(title) = html.find("</h1>") else {
		return ("", html);
	};
	let mut end = title + "</h1>".len();
	let rest = &html[end..];
	let ws = rest.len() - rest.trim_start().len();
	let after_ws = &rest[ws..];
	if after_ws.starts_with("<p")
		&& matches!(after_ws.as_bytes().get(2), Some(b'>' | b' '))
		&& let Some(p_close) = after_ws.find("</p>")
	{
		end += ws + p_close + "</p>".len();
	}
	(&html[..end], &html[end..])
}

fn extract_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
	let needle = format!("{name}=\"");
	let start = tag.find(&needle)? + needle.len();
	let end = tag[start..].find('"')?;
	Some(&tag[start..start + end])
}

/// Runs the full docs HTML enhancement pipeline on HTML rendered by `leptoskit_docs`.
pub fn enhance_docs_html(html: &str, fences: &[CodeFenceInfo]) -> String {
	let normalized = normalize_lk_code_figures(html, fences);
	let no_lk_anchors = strip_lk_anchors(&normalized);
	let bare_tables = unwrap_lk_tables(&no_lk_anchors);
	let branded = name_brand_title(&bare_tables);
	let compounds = keep_compounds_whole(&branded);
	let prose = keep_prose_whole(&compounds);
	let typeset_html = typeset(&prose);
	let parens = tighten_parens(&typeset_html);
	let widowed = keep_last_words_together(&parens);
	let anchored = anchor_headings(&widowed);
	let short_code = keep_short_code_whole(&anchored);
	let tables = wrap_tables(&short_code);
	frame_code(&tables)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn live_realm_classifies_server_and_browser_samples() {
		assert_eq!(
			live_realm(
				"ts",
				"",
				r#"import { createEngine } from "@canvist/headless";"#
			),
			Some("server")
		);
		assert_eq!(
			live_realm(
				"ts",
				"no_run",
				r#"import { createEngine } from "@canvist/headless";"#
			),
			None
		);
		assert_eq!(
			live_realm(
				"ts",
				"no_run live",
				r#"import { mount } from "@canvist/web";"#
			),
			Some("browser")
		);
		assert_eq!(live_realm("ts", "", r#"import React from "react";"#), None);
	}

	#[test]
	fn split_after_lede_splits_after_h1_and_first_paragraph() {
		let html = "<h1 id=\"t\">Title</h1>\n<p>Lede paragraph.</p>\n<h2>Next</h2>";
		let (open, rest) = split_after_lede(html);
		assert_eq!(open, "<h1 id=\"t\">Title</h1>\n<p>Lede paragraph.</p>");
		assert_eq!(rest, "\n<h2>Next</h2>");
	}
}
