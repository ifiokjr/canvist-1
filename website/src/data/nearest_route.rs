//! Nearest-route recovery for `/404` and unknown paths.
//!
//! Ported from `website/src/lib/nearest-route.ts` so the server can suggest
//! the exact destination directly in the 404 SSR response (with zero client
//! JavaScript required!).

/// Levenshtein edit distance, stopping early once it passes `limit`.
pub fn edit_distance(a: &str, b: &str, limit: usize) -> usize {
	let a_chars: Vec<char> = a.chars().collect();
	let b_chars: Vec<char> = b.chars().collect();
	if a_chars.len().abs_diff(b_chars.len()) > limit {
		return limit.saturating_add(1);
	}
	let mut previous: Vec<usize> = (0..=b_chars.len()).collect();
	let mut current = vec![0; b_chars.len() + 1];
	for (i, a_ch) in a_chars.iter().enumerate() {
		current[0] = i + 1;
		let mut best = i + 1;
		for (j, b_ch) in b_chars.iter().enumerate() {
			let cost = usize::from(a_ch != b_ch);
			let value = (previous[j + 1] + 1)
				.min(current[j] + 1)
				.min(previous[j] + cost);
			current[j + 1] = value;
			best = best.min(value);
		}
		if best > limit {
			return limit.saturating_add(1);
		}
		std::mem::swap(&mut previous, &mut current);
	}
	previous[b_chars.len()]
}

fn percent_decode(input: &str) -> String {
	let bytes = input.as_bytes();
	let mut out = Vec::with_capacity(bytes.len());
	let mut idx = 0;
	while idx < bytes.len() {
		if bytes[idx] == b'%'
			&& idx + 2 < bytes.len()
			&& let (Some(hi), Some(lo)) = (hex_val(bytes[idx + 1]), hex_val(bytes[idx + 2]))
		{
			out.push((hi << 4) | lo);
			idx += 3;
			continue;
		}
		out.push(bytes[idx]);
		idx += 1;
	}
	String::from_utf8(out).unwrap_or_else(|_| input.to_owned())
}

const fn hex_val(byte: u8) -> Option<u8> {
	match byte {
		b'0'..=b'9' => Some(byte - b'0'),
		b'a'..=b'f' => Some(byte - b'a' + 10),
		b'A'..=b'F' => Some(byte - b'A' + 10),
		_ => None,
	}
}

fn normalise(path: &str) -> String {
	let decoded = percent_decode(path).to_lowercase();
	let mut s = decoded.as_str();
	if let Some(stripped) = s.strip_suffix(".html").or_else(|| s.strip_suffix(".htm")) {
		s = stripped;
	}
	if let Some(stripped) = s
		.strip_suffix("/index")
		.or_else(|| s.strip_suffix("/readme"))
	{
		s = stripped;
	}
	let trimmed = s.trim_end_matches('/');
	if trimmed.is_empty() {
		"/".to_owned()
	} else {
		trimmed.to_owned()
	}
}

fn last_segment(path: &str) -> &str {
	path.rsplit_once('/').map_or(path, |(_, tail)| tail)
}

fn parent_of(path: &str) -> &str {
	path.rsplit_once('/').map_or("", |(head, _)| head)
}

/// How many edits a name of this length may carry and still be a guess.
pub fn allowance(name: &str, same_folder: bool) -> usize {
	let len = name.chars().count();
	if len < 5 {
		usize::from(same_folder && len >= 3)
	} else {
		len / 4
	}
}

/// True when `typed` reads as `name` with letters left out (`plygrnd` -> `playground`).
pub fn is_shorthand(typed: &str, name: &str) -> bool {
	let typed_chars: Vec<char> = typed.chars().collect();
	let name_chars: Vec<char> = name.chars().collect();
	if typed_chars.len() < 4 || typed_chars.len() >= name_chars.len() {
		return false;
	}
	if typed_chars[0] != name_chars[0]
		|| (typed_chars.len() as f64) < (name_chars.len() as f64) * 0.6
	{
		return false;
	}
	let mut at = 0;
	for ch in name_chars {
		if ch == typed_chars[at] {
			at += 1;
			if at == typed_chars.len() {
				return true;
			}
		}
	}
	false
}

/// An alias that leaves the site: a mail address or an external HTTP(S) URL.
pub fn is_external(target: &str) -> bool {
	target.starts_with("mailto:") || target.starts_with("http://") || target.starts_with("https://")
}

const QUICK_START: &str = "/docs/quick-start";
const SECURITY_POLICY: &str = "https://github.com/canvist/canvist/security/policy";

/// Static aliases for common mistyped or migrated URLs.
fn lookup_alias(path: &str) -> Option<(&'static str, Option<&'static str>)> {
	let hit = match path {
		"/docs/api" | "/docs/reference/api" => ("/docs/reference/web-api", None),
		"/docs/apis" | "/docs/api-reference" => ("/docs/reference", None),
		"/docs/getting-started"
		| "/docs/get-started"
		| "/docs/install"
		| "/docs/installation"
		| "/getting-started"
		| "/get-started"
		| "/install"
		| "/download"
		| "/downloads" => (QUICK_START, None),
		"/docs/changelog" | "/changes" | "/releases" | "/release-notes" => ("/changelog", None),
		"/docs/upgrade" | "/docs/upgrading" | "/docs/migration" | "/docs/migrating"
		| "/upgrade" | "/migration" => {
			(
				"/docs/quick-start#upgrading-from-021",
				Some("Upgrading from 0.2.1"),
			)
		}
		"/docs/self-host" | "/docs/self-hosting" | "/self-host" | "/self-hosting" => {
			("/docs/cloud/self-hosting", None)
		}
		"/docs/guides/colab"
		| "/docs/colab"
		| "/docs/collab"
		| "/docs/collaboration"
		| "/docs/guides/collab"
		| "/collab"
		| "/colab"
		| "/collaboration" => ("/docs/guides/collaboration", None),
		"/docs/pricing"
		| "/docs/billing"
		| "/docs/cloud/pricing"
		| "/docs/cloud/plans"
		| "/docs/cloud/price" => ("/docs/cloud/billing", None),
		"/roadmap" => ("/services", None),
		"/cloud" | "/services/cloud" => ("/services", Some("canvist Cloud")),
		"/login" | "/signin" | "/sign-in" | "/signup" | "/sign-up" | "/dashboard" => {
			("/services", Some("canvist Cloud early access"))
		}
		"/enterprise" => ("/pricing", Some("the Enterprise plan")),
		"/contact" | "/support" => ("mailto:support@canvist.dev", Some("support@canvist.dev")),
		"/security" | "/.well-known/security.txt" => (SECURITY_POLICY, Some("the security policy")),
		_ => return None,
	};
	Some(hit)
}

/// Match TipTap-style `/docs/extensions/<name>` URLs to sections of `/docs/extensions`.
pub fn extension_section(path: &str, extensions: &[(String, String)]) -> Option<(String, String)> {
	let rest = path.strip_prefix("/docs/extensions/")?;
	if rest.is_empty() || rest.contains('/') {
		return None;
	}
	let stripped = rest
		.strip_prefix("extension-")
		.or_else(|| rest.strip_prefix("extension_"))
		.or_else(|| rest.strip_prefix("canvist-"))
		.or_else(|| rest.strip_prefix("canvist_"))
		.unwrap_or(rest)
		.replace('_', "-");
	let singular = stripped.strip_suffix('s').unwrap_or(&stripped);
	let without_suffix = stripped.strip_suffix("-extension").unwrap_or(&stripped);
	for (anchor, title) in extensions {
		if anchor == &stripped || anchor == singular || anchor == without_suffix {
			return Some((
				format!("/docs/extensions#{anchor}"),
				format!("the {title} extension"),
			));
		}
	}
	if extensions.is_empty() {
		None
	} else {
		Some((
			"/docs/extensions".to_owned(),
			"the extension catalogue".to_owned(),
		))
	}
}

/// Nearest route `(href, title)` to `missed`, or `None` when nothing is close.
pub fn nearest_route(
	missed: &str,
	routes: &[(String, String)],
	extensions: &[(String, String)],
) -> Option<(String, String)> {
	let path = normalise(missed);
	if path == "/" {
		return None;
	}
	if let Some(ext) = extension_section(&path, extensions) {
		return Some(ext);
	}
	if let Some((target, title)) = lookup_alias(&path) {
		if is_external(target)
			&& let Some(title) = title
		{
			return Some((target.to_owned(), title.to_owned()));
		}
		let page = target.split('#').next().unwrap_or(target);
		if let Some(aliased) = routes
			.iter()
			.find(|(route, _)| route.eq_ignore_ascii_case(page))
		{
			return Some(match title {
				Some(custom) => (target.to_owned(), custom.to_owned()),
				None => aliased.clone(),
			});
		}
	}

	let in_docs = path == "/docs" || path.starts_with("/docs/");
	let name = last_segment(&path);
	let folder = parent_of(&path);
	// Rank using `score_x2` so shorthand ranks at `limit * 2 + 1` (after every real near miss).
	let mut best: Option<(&(String, String), usize, usize)> = None;
	for route in routes {
		let candidate = route.0.to_lowercase();
		if candidate == path {
			continue;
		}
		if in_docs && !candidate.starts_with("/docs") {
			continue;
		}
		let same_folder = parent_of(&candidate) == folder;
		let limit = allowance(name, same_folder);
		let target = last_segment(&candidate);
		let dist = edit_distance(name, target, limit);
		let score_x2 = if dist <= limit {
			dist * 2
		} else if same_folder && is_shorthand(name, target) {
			limit * 2 + 1
		} else {
			continue;
		};
		let whole = edit_distance(&path, &candidate, usize::MAX / 2);
		let better = match best {
			None => true,
			Some((_, best_score, best_whole)) => {
				score_x2 < best_score || (score_x2 == best_score && whole < best_whole)
			}
		};
		if better {
			best = Some((route, score_x2, whole));
		}
	}
	best.map(|(route, ..)| route.clone())
}

/// Extract clean search words from a missed `/docs/...` URL slug.
pub fn docs_slug_words(pathname: &str) -> Option<String> {
	let rest = pathname.strip_prefix("/docs/")?;
	let trimmed = rest.trim_end_matches('/');
	let slug = trimmed.rsplit('/').next()?;
	if slug.is_empty() {
		return None;
	}
	let decoded = percent_decode(slug);
	let without_ext = decoded
		.strip_suffix(".html")
		.or_else(|| decoded.strip_suffix(".htm"))
		.unwrap_or(&decoded);
	let words = without_ext
		.split(['-', '_'])
		.filter(|part| !part.is_empty())
		.collect::<Vec<_>>()
		.join(" ");
	if words.is_empty() { None } else { Some(words) }
}

#[cfg(test)]
mod tests {
	use super::*;

	fn sample_routes() -> Vec<(String, String)> {
		vec![
			("/".into(), "the home page".into()),
			("/pricing".into(), "Pricing".into()),
			("/services".into(), "Services".into()),
			("/services/sync".into(), "Sync".into()),
			("/playground".into(), "the playground".into()),
			("/changelog".into(), "the changelog".into()),
			("/docs".into(), "Introduction".into()),
			("/docs/quick-start".into(), "Pick your platform".into()),
			("/docs/guides/collaboration".into(), "Collaboration".into()),
			("/docs/extensions".into(), "Extensions".into()),
			(
				"/docs/reference/web-api".into(),
				"Browser API reference".into(),
			),
		]
	}

	#[test]
	fn recovers_typos_shorthand_aliases_and_extensions() {
		let routes = sample_routes();
		let extensions = vec![("table".into(), "Table".into())];
		assert_eq!(
			nearest_route("/pricng", &routes, &extensions),
			Some(("/pricing".into(), "Pricing".into()))
		);
		assert_eq!(
			nearest_route("/plygrnd", &routes, &extensions),
			Some(("/playground".into(), "the playground".into()))
		);
		assert_eq!(
			nearest_route("/services/synk", &routes, &extensions),
			Some(("/services/sync".into(), "Sync".into()))
		);
		assert_eq!(
			nearest_route("/docs/guides/colaboration", &routes, &extensions),
			Some(("/docs/guides/collaboration".into(), "Collaboration".into()))
		);
		assert_eq!(
			nearest_route("/docs/extensions/tables", &routes, &extensions),
			Some((
				"/docs/extensions#table".into(),
				"the Table extension".into()
			))
		);
		assert_eq!(
			nearest_route("/docs/api", &routes, &extensions),
			Some((
				"/docs/reference/web-api".into(),
				"Browser API reference".into()
			))
		);
		assert_eq!(
			nearest_route("/contact", &routes, &extensions),
			Some((
				"mailto:support@canvist.dev".into(),
				"support@canvist.dev".into()
			))
		);
		assert_eq!(nearest_route("/docs/nope", &routes, &extensions), None);
	}
}
