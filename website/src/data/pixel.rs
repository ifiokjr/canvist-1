//! Document, theme, and CSS helpers for the landing page's "Type into the real
//! engine" section (`EveryPixel`).

/// Markdown rendered on the server by `canvist_headless` + `canvist_layout`
/// and loaded into the live browser editor so SSR and Canvas2D line up identically.
pub const PIXEL_CONTENT_MD: &str = "\
**Paint, not markup.**

Every glyph here is laid out and painted by **canvist**, not the browser.

- *Italic*, **bold** and `code` share one canvas
- Laid out by one Rust core on every platform";

/// Text typed by the ghost typer once the live editor mounts.
pub const PIXEL_GHOST_TEXT: &str = " Click in and type.";

/// End of the paragraph the ghost types after.
pub const PIXEL_GHOST_AFTER: &str = "not the browser.";

/// JSON theme options matching `canvist_layout::Theme::from_json` for light or dark.
pub fn pixel_theme_json(dark: bool) -> String {
	let scheme = if dark { "dark" } else { "light" };
	format!(
		r#"{{"scheme":"{scheme}","bodyFamily":"Bricolage, sans-serif","codeFamily":"\"Geist Mono\", monospace","size":20}}"#
	)
}

/// Replace `.cv-doc`'s fixed pixel width with `width:auto;` so it fits its container.
pub fn fluid(css: &str, width: u32) -> Result<String, String> {
	let fixed = format!("width:{width}px;");
	let count = css.matches(&fixed).count();
	if count != 1 {
		return Err(format!(
			"Expected one \"{fixed}\" in canvist's stylesheet, found {count}"
		));
	}
	Ok(css.replacen(&fixed, "width:auto;", 1))
}

/// Extract the `.cv-doc` background hex colour from canvist's generated stylesheet.
pub fn page_color(css: &str) -> Result<String, String> {
	let start = css
		.find(".cv-doc{")
		.ok_or_else(|| "canvist's stylesheet has no .cv-doc rule".to_owned())?;
	let rest = &css[start..];
	let end = rest
		.find('}')
		.ok_or_else(|| "unterminated .cv-doc rule".to_owned())?;
	let rule = &rest[..end];
	let bg_pos = rule
		.find("background-color:#")
		.ok_or_else(|| "canvist's stylesheet sets no .cv-doc background".to_owned())?;
	let hex_start = bg_pos + "background-color:".len();
	let hex_end = rule[hex_start..]
		.find(|ch: char| !ch.is_ascii_hexdigit() && ch != '#')
		.map_or(rule.len(), |offset| hex_start + offset);
	let color = &rule[hex_start..hex_end];
	if color.len() < 4 {
		return Err("invalid hex color in .cv-doc background".to_owned());
	}
	Ok(color.to_owned())
}

#[derive(Debug)]
struct CssRule<'a> {
	selector: &'a str,
	declarations: Vec<(&'a str, &'a str)>,
}

fn parse_rules(css: &str) -> Option<Vec<CssRule<'_>>> {
	let mut rules = Vec::new();
	let bytes = css.as_bytes();
	let mut i = 0;
	while i < bytes.len() {
		while i < bytes.len() && bytes[i].is_ascii_whitespace() {
			i += 1;
		}
		if i >= bytes.len() {
			break;
		}
		if bytes[i] == b'@' {
			return None;
		}
		let open = css[i..].find('{')? + i;
		let selector = css[i..open].trim();
		let close = css[open + 1..].find('}')? + open + 1;
		let body = &css[open + 1..close];
		if body.contains('{') {
			return None;
		}
		let mut declarations = Vec::new();
		for raw in split_declarations(body) {
			let trimmed = raw.trim();
			if trimmed.is_empty() {
				continue;
			}
			let colon = trimmed.find(':')?;
			declarations.push((trimmed[..colon].trim(), trimmed[colon + 1..].trim()));
		}
		rules.push(CssRule {
			selector,
			declarations,
		});
		i = close + 1;
	}
	Some(rules)
}

fn split_declarations(body: &str) -> Vec<&str> {
	let mut out = Vec::new();
	let bytes = body.as_bytes();
	let mut start = 0;
	let mut quote: Option<u8> = None;
	let mut depth: usize = 0;
	let mut i = 0;
	while i < bytes.len() {
		let ch = bytes[i];
		if let Some(q) = quote {
			if ch == b'\\' && i + 1 < bytes.len() {
				i += 2;
				continue;
			}
			if ch == q {
				quote = None;
			}
			i += 1;
			continue;
		}
		match ch {
			b'"' | b'\'' => quote = Some(ch),
			b'(' => depth += 1,
			b')' => depth = depth.saturating_sub(1),
			b';' if depth == 0 => {
				out.push(&body[start..i]);
				start = i + 1;
			}
			_ => {}
		}
		i += 1;
	}
	out.push(&body[start..]);
	out
}

fn is_single_color(value: &str) -> bool {
	if value.eq_ignore_ascii_case("transparent") || value.eq_ignore_ascii_case("currentColor") {
		return true;
	}
	if let Some(hex) = value.strip_prefix('#') {
		return (3..=8).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit());
	}
	for prefix in [
		"rgb(", "rgba(", "hsl(", "hsla(", "oklch(", "oklab(", "lab(", "lch(", "hwb(", "color(",
	] {
		if value.len() > prefix.len()
			&& value[..prefix.len()].eq_ignore_ascii_case(prefix)
			&& value.ends_with(')')
			&& !value[prefix.len()..value.len() - 1].contains(')')
		{
			return true;
		}
	}
	false
}

fn find_color_tokens(value: &str) -> Vec<(usize, usize)> {
	let bytes = value.as_bytes();
	let mut spans = Vec::new();
	let mut i = 0;
	while i < bytes.len() {
		if bytes[i] == b'#' {
			let start = i;
			i += 1;
			while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
				i += 1;
			}
			let len = i - start - 1;
			if (3..=8).contains(&len) {
				spans.push((start, i));
			}
			continue;
		}
		let mut matched = false;
		for prefix in [
			"rgba(", "rgb(", "hsla(", "hsl(", "oklch(", "oklab(", "lab(", "lch(", "hwb(", "color(",
		] {
			if value.len() >= i + prefix.len()
				&& value[i..i + prefix.len()].eq_ignore_ascii_case(prefix)
				&& let Some(rel_end) = value[i + prefix.len()..].find(')')
			{
				let end = i + prefix.len() + rel_end + 1;
				spans.push((i, end));
				i = end;
				matched = true;
				break;
			}
		}
		if !matched {
			i += 1;
		}
	}
	spans
}

fn merge_color_value(light: &str, dark: &str) -> Option<String> {
	if is_single_color(light) && is_single_color(dark) {
		return Some(format!("light-dark({light},{dark})"));
	}
	let light_tokens = find_color_tokens(light);
	let dark_tokens = find_color_tokens(dark);
	if light_tokens.len() != dark_tokens.len() || light_tokens.is_empty() {
		return None;
	}
	let mut out = String::new();
	let mut l_pos = 0;
	let mut d_pos = 0;
	for ((ls, le), (ds, de)) in light_tokens.into_iter().zip(dark_tokens) {
		let l_prefix = &light[l_pos..ls];
		let d_prefix = &dark[d_pos..ds];
		if l_prefix != d_prefix {
			return None;
		}
		out.push_str(l_prefix);
		let lt = &light[ls..le];
		let dt = &dark[ds..de];
		if lt == dt {
			out.push_str(lt);
		} else {
			out.push_str("light-dark(");
			out.push_str(lt);
			out.push(',');
			out.push_str(dt);
			out.push(')');
		}
		l_pos = le;
		d_pos = de;
	}
	if light[l_pos..] != dark[d_pos..] {
		return None;
	}
	out.push_str(&light[l_pos..]);
	Some(out)
}

fn fallback_dark_css(light: &str, dark: &str) -> String {
	format!(
		"{light}@media (prefers-color-scheme: \
		 dark){{:root:not([data-theme=\"light\"]){{{dark}}}}}:root[data-theme=\"dark\"]{{{dark}}}"
	)
}

/// Merge light and dark `.cv-doc` stylesheets into one using `light-dark()`.
pub fn themed_css(light: &str, dark: &str) -> String {
	if light == dark {
		return light.to_owned();
	}
	let (Some(light_rules), Some(dark_rules)) = (parse_rules(light), parse_rules(dark)) else {
		return fallback_dark_css(light, dark);
	};
	if light_rules.len() != dark_rules.len() {
		return fallback_dark_css(light, dark);
	}
	let mut merged = String::new();
	let mut dark_overrides = String::new();
	for (lr, dr) in light_rules.iter().zip(dark_rules.iter()) {
		if lr.selector != dr.selector || lr.declarations.len() != dr.declarations.len() {
			return fallback_dark_css(light, dark);
		}
		let mut decls = Vec::with_capacity(lr.declarations.len());
		let mut overrides = Vec::new();
		for ((l_prop, l_val), (d_prop, d_val)) in lr.declarations.iter().zip(dr.declarations.iter())
		{
			if l_prop != d_prop {
				return fallback_dark_css(light, dark);
			}
			if l_val == d_val {
				decls.push(format!("{l_prop}:{l_val}"));
			} else if let Some(combined) = merge_color_value(l_val, d_val) {
				decls.push(format!("{l_prop}:{combined}"));
			} else {
				decls.push(format!("{l_prop}:{l_val}"));
				overrides.push(format!("{d_prop}:{d_val}"));
			}
		}
		merged.push_str(lr.selector);
		merged.push('{');
		merged.push_str(&decls.join(";"));
		merged.push('}');
		if !overrides.is_empty() {
			dark_overrides.push_str(dr.selector);
			dark_overrides.push('{');
			dark_overrides.push_str(&overrides.join(";"));
			dark_overrides.push('}');
		}
	}
	if dark_overrides.is_empty() {
		merged
	} else {
		fallback_dark_css(&merged, &dark_overrides)
	}
}

/// Hide list marker pseudo-element text from screen readers with CSS alt-text syntax.
pub fn silent_markers(css: &str) -> String {
	let needle = "::before{content:";
	let mut out = String::with_capacity(css.len() + 64);
	let mut rest = css;
	while let Some(pos) = rest.find(needle) {
		// Check whether the selector before `::before{content:` ends with `.cv-mk-...`.
		let before = &rest[..pos];
		let is_marker = before.rsplit_once(".cv-mk-").is_some_and(|(_, suffix)| {
			!suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
		});
		out.push_str(&rest[..pos + needle.len()]);
		rest = &rest[pos + needle.len()..];
		if is_marker && let Some(end) = rest.find([';', '}']) {
			let val = &rest[..end];
			out.push_str(val);
			out.push_str(";content:");
			out.push_str(val);
			out.push_str(" / \"\"");
			rest = &rest[end..];
		}
	}
	out.push_str(rest);
	out
}

/// Mark the server-rendered `.cv-doc` with `role="document"` and `aria-label`.
pub fn named_document(html: &str, label: &str) -> Result<String, String> {
	let open = "<div class=\"cv-doc\">";
	let Some(rest) = html.strip_prefix(open) else {
		return Err(format!("Expected canvist's HTML to start with {open}"));
	};
	Ok(format!(
		"<div class=\"cv-doc\" role=\"document\" aria-label=\"{label}\">{rest}"
	))
}

/// Align canvist's bold weight (`700`) with the site's `--w-strong` token (`650`).
pub fn token_weights(css: &str) -> String {
	css.replace("font-weight:700", "font-weight:var(--w-strong)")
		.replace("font-weight: 700", "font-weight:var(--w-strong)")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn transforms_cv_doc_css() {
		let light = ".cv-doc{width:640px;background-color:#ffffff;color:#17141f;font-weight:700}.\
		             cv-mk-1::before{content:\"•\"}";
		let dark = ".cv-doc{width:640px;background-color:#17141f;color:#f5f3ff;font-weight:700}.\
		            cv-mk-1::before{content:\"•\"}";
		assert_eq!(page_color(light).unwrap(), "#ffffff");
		assert_eq!(page_color(dark).unwrap(), "#17141f");
		let fl = fluid(light, 640).unwrap();
		let fd = fluid(dark, 640).unwrap();
		let merged = token_weights(&silent_markers(&themed_css(&fl, &fd)));
		assert!(merged.contains("width:auto"));
		assert!(merged.contains("light-dark(#ffffff,#17141f)"));
		assert!(merged.contains("font-weight:var(--w-strong)"));
		assert!(merged.contains("content:\"•\";content:\"•\" / \"\""));
		assert_eq!(
			named_document("<div class=\"cv-doc\"><p>hi</p></div>", "canvist editor").unwrap(),
			"<div class=\"cv-doc\" role=\"document\" aria-label=\"canvist editor\"><p>hi</p></div>"
		);
	}
}
