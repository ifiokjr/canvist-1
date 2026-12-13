//! Changelog loader for `/changelog`:
//! - Strict `user`-stream JSON validation from `website/src/content/changelog/*.json`
//!   (rejecting any non-`user` stream or developer change type).
//! - Latest editor release parser from root `changelog.md`.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

use super::docs::render_markdown_fragment;

/// Valid user-stream change types declared in `monochange.toml`.
pub const USER_CHANGE_TYPES: &[&str] = &["user_feature", "user_fix", "user_change", "pricing"];

/// A validated user-stream changelog entry with rendered HTML details.
#[derive(Clone, Debug)]
pub struct AppChangelogEntry {
	pub change_type: String,
	pub summary: String,
	pub html: String,
}

/// One section of an app release (`New`, `Plans and pricing`, `Changed`, `Fixed`).
#[derive(Clone, Debug)]
pub struct AppChangelogSection {
	pub title: String,
	pub entries: Vec<AppChangelogEntry>,
}

/// One validated app release from `website/src/content/changelog/<version>.json`.
#[derive(Clone, Debug)]
pub struct AppChangelogRelease {
	pub version: String,
	pub date: String,
	pub sections: Vec<AppChangelogSection>,
}

/// One headline of the latest editor release from root `changelog.md`.
#[derive(Clone, Debug)]
pub struct EditorEntry {
	pub title: String,
	pub url: String,
	pub summary: String,
	pub migration: Option<String>,
}

/// One section of the latest editor release.
#[derive(Clone, Debug)]
pub struct EditorSection {
	pub title: String,
	pub entries: Vec<EditorEntry>,
}

/// Latest editor release parsed from root `changelog.md`.
#[derive(Clone, Debug)]
pub struct EditorRelease {
	pub version: String,
	pub date: String,
	pub url: String,
	pub sections: Vec<EditorSection>,
}

/// Loaded changelog state for `/changelog`.
#[derive(Clone, Debug)]
pub struct ChangelogData {
	pub app_releases: Vec<AppChangelogRelease>,
	pub editor_release: Option<EditorRelease>,
}

impl ChangelogData {
	/// Loads app releases from `website/src/content/changelog` and the latest
	/// editor release from `changelog.md` under `content_root`.
	pub fn load(content_root: &Path) -> Result<Self, String> {
		let dir = content_root.join("website/src/content/changelog");
		let app_releases = load_app_releases(&dir)?;
		let editor_md = fs::read_to_string(content_root.join("changelog.md")).unwrap_or_default();
		let editor_release =
			latest_editor_release(&editor_md, "https://github.com/canvist/canvist");
		Ok(Self {
			app_releases,
			editor_release,
		})
	}
}

/// Parses and validates a single app release JSON file.
pub fn parse_app_release(
	value: &serde_json::Value,
	source: &str,
) -> Result<AppChangelogRelease, String> {
	let obj = value
		.as_object()
		.ok_or_else(|| format!("{source}: expected a JSON object"))?;
	let title = obj
		.get("title")
		.and_then(serde_json::Value::as_str)
		.ok_or_else(|| format!("{source}: `title` must be a string"))?;
	let (version, date) = parse_version_title(title)
		.ok_or_else(|| format!("{source}: title `{title}` must read `<version> (<YYYY-MM-DD>)`"))?;

	let raw_sections = obj
		.get("sections")
		.and_then(serde_json::Value::as_array)
		.ok_or_else(|| format!("{source}: `sections` must be an array"))?;

	let mut sections = Vec::with_capacity(raw_sections.len());
	for (s_idx, raw_sec) in raw_sections.iter().enumerate() {
		let where_sec = format!("{source} section {}", s_idx + 1);
		let sec_obj = raw_sec
			.as_object()
			.ok_or_else(|| format!("{where_sec}: sections must be objects"))?;
		let sec_title = sec_obj
			.get("title")
			.and_then(serde_json::Value::as_str)
			.ok_or_else(|| format!("{where_sec}: `title` must be a string"))?
			.to_owned();
		let raw_entries = sec_obj
			.get("entries")
			.and_then(serde_json::Value::as_array)
			.ok_or_else(|| format!("{where_sec}: `entries` must be an array"))?;

		let mut entries = Vec::with_capacity(raw_entries.len());
		for (e_idx, raw_entry) in raw_entries.iter().enumerate() {
			let where_entry = format!("{where_sec} entry {}", e_idx + 1);
			let entry_obj = raw_entry
				.as_object()
				.ok_or_else(|| format!("{where_entry}: entries must be objects"))?;
			let stream = entry_obj
				.get("stream")
				.and_then(serde_json::Value::as_str)
				.ok_or_else(|| format!("{where_entry}: `stream` must be a string"))?;
			if stream != "user" {
				return Err(format!(
					"{where_entry}: entry from the `{stream}` stream; only the `user` stream \
					 belongs on the website"
				));
			}
			let change_type = entry_obj
				.get("change_type")
				.and_then(serde_json::Value::as_str)
				.ok_or_else(|| format!("{where_entry}: `change_type` must be a string"))?;
			if !USER_CHANGE_TYPES.contains(&change_type) {
				return Err(format!(
					"{where_entry}: change type `{change_type}` is not user-facing (expected one \
					 of {})",
					USER_CHANGE_TYPES.join(", ")
				));
			}
			let summary = entry_obj
				.get("summary")
				.and_then(serde_json::Value::as_str)
				.ok_or_else(|| format!("{where_entry}: `summary` must be a string"))?
				.to_owned();
			let details_raw = entry_obj
				.get("details_markdown")
				.and_then(serde_json::Value::as_str)
				.unwrap_or("");
			let details = strip_user_impact_heading(details_raw);
			let html = if details.is_empty() {
				String::new()
			} else {
				render_markdown_fragment(details)
			};

			entries.push(AppChangelogEntry {
				change_type: change_type.to_owned(),
				summary,
				html,
			});
		}

		sections.push(AppChangelogSection {
			title: sec_title,
			entries,
		});
	}

	Ok(AppChangelogRelease {
		version,
		date,
		sections,
	})
}

fn load_app_releases(directory: &Path) -> Result<Vec<AppChangelogRelease>, String> {
	if !directory.exists() {
		return Ok(Vec::new());
	}
	let mut releases = Vec::new();
	let entries = fs::read_dir(directory)
		.map_err(|err| format!("failed to read {}: {err}", directory.display()))?;
	for entry in entries.flatten() {
		let path = entry.path();
		let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
			continue;
		};
		if !path
			.extension()
			.is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
		{
			continue;
		}
		let raw = fs::read_to_string(&path)
			.map_err(|err| format!("failed to read {}: {err}", path.display()))?;
		let value: serde_json::Value =
			serde_json::from_str(&raw).map_err(|err| format!("{name}: invalid JSON: {err}"))?;
		releases.push(parse_app_release(&value, name)?);
	}
	releases.sort_by(|a, b| compare_versions_descending(&a.version, &b.version));
	Ok(releases)
}

fn parse_version_title(title: &str) -> Option<(String, String)> {
	let (version, rest) = title.split_once(" (")?;
	let date = rest.strip_suffix(')')?;
	if !is_semver(version) || !is_iso_date(date) {
		return None;
	}
	Some((version.to_owned(), date.to_owned()))
}

fn is_semver(version: &str) -> bool {
	let (core, pre) = match version.split_once('-') {
		Some((c, p)) => (c, Some(p)),
		None => (version, None),
	};
	let parts: Vec<&str> = core.split('.').collect();
	if parts.len() != 3
		|| parts
			.iter()
			.any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()))
	{
		return false;
	}
	if let Some(p) = pre {
		!p.is_empty()
			&& p.bytes()
				.all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
	} else {
		true
	}
}

fn is_iso_date(date: &str) -> bool {
	let b = date.as_bytes();
	b.len() == 10
		&& b[4] == b'-'
		&& b[7] == b'-'
		&& b[0..4].iter().all(u8::is_ascii_digit)
		&& b[5..7].iter().all(u8::is_ascii_digit)
		&& b[8..10].iter().all(u8::is_ascii_digit)
}

fn strip_user_impact_heading(details: &str) -> &str {
	let trimmed = details.trim_start();
	let hashes = trimmed.bytes().take_while(|b| *b == b'#').count();
	if (1..=6).contains(&hashes) {
		let rest = &trimmed[hashes..];
		if let Some(after) = rest.strip_prefix(" User impact")
			&& let Some(nl) = after.find('\n')
			&& after[..nl].trim().is_empty()
		{
			return after[nl + 1..].trim();
		}
	}
	trimmed.trim()
}

/// Compares two semver strings descending (newest first).
pub fn compare_versions_descending(left: &str, right: &str) -> Ordering {
	fn split_semver(v: &str) -> (Vec<u64>, Option<&str>) {
		let (core, pre) = match v.split_once('-') {
			Some((c, p)) => (c, Some(p)),
			None => (v, None),
		};
		let nums: Vec<u64> = core
			.split('.')
			.map(|s| s.parse::<u64>().unwrap_or(0))
			.collect();
		(nums, pre)
	}
	let (a_nums, a_pre) = split_semver(left);
	let (b_nums, b_pre) = split_semver(right);
	for i in 0..3 {
		let a = a_nums.get(i).copied().unwrap_or(0);
		let b = b_nums.get(i).copied().unwrap_or(0);
		if a != b {
			return b.cmp(&a);
		}
	}
	match (a_pre, b_pre) {
		(None, None) => Ordering::Equal,
		(None, Some(_)) => Ordering::Less,
		(Some(_), None) => Ordering::Greater,
		(Some(a), Some(b)) => b.cmp(a),
	}
}

/// GitHub heading slug algorithm with `-1`, `-2` duplicate suffixes.
pub fn github_slug<S: std::hash::BuildHasher>(
	heading: &str,
	seen: &mut HashMap<String, usize, S>,
) -> String {
	let base: String = heading
		.to_lowercase()
		.chars()
		.filter_map(|ch| {
			if ch.is_alphanumeric() || ch == '_' || ch == '-' {
				Some(ch)
			} else if ch.is_whitespace() {
				Some('-')
			} else {
				None
			}
		})
		.collect();
	let count = seen.entry(base.clone()).or_insert(0);
	let current = *count;
	*count += 1;
	if current == 0 {
		base
	} else {
		format!("{base}-{current}")
	}
}

fn editor_section_title(raw: &str) -> String {
	match raw.trim().to_ascii_lowercase().as_str() {
		"feature" => "New".to_owned(),
		"changed" => "Changed".to_owned(),
		"fixed" => "Fixed".to_owned(),
		"performance" => "Faster".to_owned(),
		_ => raw.trim().to_owned(),
	}
}

fn editor_headline_override(written: &str) -> &str {
	match written {
		"Write the table spans the grid was built with to HTML" => {
			"Table HTML keeps the spans browsers allow"
		}
		"Fix bugs found reviewing every extension" => "Fixes from a review of every extension",
		"Escape only what would read as Markdown syntax" => {
			"Markdown export escapes only what reads as syntax"
		}
		"Lay out long words without rescanning them for every grapheme" => {
			"Long words lay out without rescanning every grapheme"
		}
		other => other,
	}
}

fn editor_summary_override(written: &str) -> Option<&'static str> {
	match written {
		"Lay out long words without rescanning them for every grapheme" => {
			Some(
				"A word with no break, such as a pasted URL, now wraps without rescanning the \
				 whole word at every cut, so a 40,000-character word no longer takes most of a \
				 second to lay out.",
			)
		}
		_ => None,
	}
}

fn code_crate_names(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	let mut in_tick = false;
	let bytes = text.as_bytes();
	let mut i = 0;

	while i < bytes.len() {
		if bytes[i] == b'`' {
			in_tick = !in_tick;
			out.push('`');
			i += 1;
			continue;
		}
		if !in_tick && text[i..].starts_with("canvist_") {
			let word_start =
				i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
			if word_start {
				let mut j = i + "canvist_".len();
				while j < bytes.len()
					&& (bytes[j].is_ascii_lowercase()
						|| bytes[j].is_ascii_digit()
						|| bytes[j] == b'_')
				{
					j += 1;
				}
				let word_end =
					j == bytes.len() || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_');
				if word_end && j > i + "canvist_".len() {
					out.push('`');
					out.push_str(&text[i..j]);
					out.push('`');
					i = j;
					continue;
				}
			}
		}
		if let Some(ch) = text[i..].chars().next() {
			out.push(ch);
			i += ch.len_utf8();
		} else {
			break;
		}
	}
	out
}

fn is_meta_line(trimmed: &str) -> bool {
	trimmed.starts_with("_Packages:")
		|| trimmed.starts_with("_Packages_")
		|| trimmed.starts_with("_Owner:")
		|| trimmed.starts_with("_Owner_")
		|| trimmed.starts_with("_Review:")
		|| trimmed.starts_with("_Review_")
}

fn mask_code_spans(input: &str) -> (String, Vec<String>) {
	let mut out = String::with_capacity(input.len());
	let mut codes = Vec::new();
	let bytes = input.as_bytes();
	let mut i = 0;

	while i < bytes.len() {
		if bytes[i] == b'`' {
			let run = bytes[i..].iter().take_while(|b| **b == b'`').count();
			let delim = &input[i..i + run];
			if let Some(close_rel) = input[i + run..].find(delim) {
				let end = i + run + close_rel + run;
				let idx = codes.len();
				codes.push(input[i..end].to_owned());
				out.push('\0');
				out.push_str(&idx.to_string());
				out.push('\0');
				i = end;
				continue;
			}
		}
		if let Some(ch) = input[i..].chars().next() {
			out.push(ch);
			i += ch.len_utf8();
		} else {
			break;
		}
	}
	(out, codes)
}

fn unmask_code_spans(input: &str, codes: &[String]) -> String {
	let mut out = String::with_capacity(input.len());
	let mut cursor = 0;
	while let Some(rel) = input[cursor..].find('\0') {
		let start = cursor + rel;
		out.push_str(&input[cursor..start]);
		if let Some(end_rel) = input[start + 1..].find('\0') {
			let num = &input[start + 1..start + 1 + end_rel];
			if let Ok(idx) = num.parse::<usize>()
				&& let Some(code) = codes.get(idx)
			{
				out.push_str(code);
				cursor = start + 1 + end_rel + 1;
				continue;
			}
		}
		cursor = start + 1;
	}
	out.push_str(&input[cursor..]);
	out
}

fn strip_inline_md(input: &str) -> String {
	// Strip `[label](url)` -> `label`, `**bold**` -> `bold`, `_em_` -> `em`.
	let mut no_links = String::with_capacity(input.len());
	let bytes = input.as_bytes();
	let mut i = 0;
	while i < bytes.len() {
		if bytes[i] == b'['
			&& let Some(cb_rel) = input[i + 1..].find(']')
		{
			let cb = i + 1 + cb_rel;
			if bytes.get(cb + 1) == Some(&b'(')
				&& let Some(cp_rel) = input[cb + 2..].find(')')
			{
				no_links.push_str(&input[i + 1..cb]);
				i = cb + 2 + cp_rel + 1;
				continue;
			}
		}
		if let Some(ch) = input[i..].chars().next() {
			no_links.push(ch);
			i += ch.len_utf8();
		} else {
			break;
		}
	}

	let no_bold = no_links.replace("**", "");
	// Drop `_word_` emphasis around word boundaries.
	let chars: Vec<char> = no_bold.chars().collect();
	let mut out = String::with_capacity(no_bold.len());
	let mut idx = 0;
	while idx < chars.len() {
		if chars[idx] == '_' {
			let prev_word = idx > 0 && (chars[idx - 1].is_alphanumeric() || chars[idx - 1] == '_');
			if !prev_word && let Some(end_rel) = chars[idx + 1..].iter().position(|c| *c == '_') {
				let end = idx + 1 + end_rel;
				let next_word = end + 1 < chars.len()
					&& (chars[end + 1].is_alphanumeric() || chars[end + 1] == '_');
				if end > idx + 1 && !next_word {
					for ch in &chars[idx + 1..end] {
						out.push(*ch);
					}
					idx = end + 1;
					continue;
				}
			}
		}
		out.push(chars[idx]);
		idx += 1;
	}
	out.trim().to_owned()
}

fn split_sentences(text: &str) -> Vec<&str> {
	let mut sentences = Vec::new();
	let mut start = 0;
	let bytes = text.as_bytes();
	let mut i = 0;
	while i < bytes.len() {
		if matches!(bytes[i], b'.' | b'!' | b'?' | b':') {
			let mut j = i + 1;
			while j < bytes.len() && bytes[j].is_ascii_whitespace() {
				j += 1;
			}
			if j > i + 1
				&& let Some(&next) = bytes.get(j)
				&& (next.is_ascii_uppercase() || next == 0)
			{
				sentences.push(text[start..=i].trim());
				start = j;
				i = j;
				continue;
			}
		}
		i += 1;
	}
	if start < text.len() {
		sentences.push(text[start..].trim());
	}
	sentences
}

fn shorten_sentence(text: &str, limit: usize) -> String {
	let cut = if text.len() > limit
		&& let Some(colon) = text.find(": ")
	{
		&text[..colon]
	} else {
		text
	};
	let trimmed = cut.trim_end_matches([':', ';', ',']);
	if trimmed.ends_with(['.', '!', '?']) {
		trimmed.to_owned()
	} else {
		format!("{trimmed}.")
	}
}

fn has_now_or_no_longer(s: &str) -> bool {
	let lower = s.to_ascii_lowercase();
	contains_word(&lower, "now") || lower.contains("no longer")
}

fn contains_word(haystack: &str, needle: &str) -> bool {
	let bytes = haystack.as_bytes();
	let mut cursor = 0;
	while let Some(rel) = haystack[cursor..].find(needle) {
		let start = cursor + rel;
		let end = start + needle.len();
		let before_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
		let after_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
		if before_ok && after_ok {
			return true;
		}
		cursor = start + 1;
	}
	false
}

fn is_dangling_sentence(s: &str) -> bool {
	const STARTERS: &[&str] = &[
		"Each", "It", "Its", "They", "Their", "This", "These", "That", "Those", "Both", "Either",
	];
	let first_word = s.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
	STARTERS.contains(&first_word)
}

/// Produces a concise one-sentence plain summary from an editor changelog entry's notes.
pub fn entry_summary(body: &[String]) -> String {
	let lines: Vec<&str> = body
		.iter()
		.map(String::as_str)
		.filter(|line| {
			let t = line.trim();
			!t.is_empty() && !is_meta_line(t) && !line.starts_with('|') && !line.starts_with('<')
		})
		.collect();
	let Some(&first) = lines.first() else {
		return String::new();
	};
	let is_list = first.starts_with("- ");
	let bold = first.starts_with("- **");
	let mut items = 0usize;
	for &line in &lines {
		if !line.starts_with("- ") || line.starts_with("- **") != bold {
			break;
		}
		items += 1;
	}

	let stripped_bullet = first.strip_prefix("- ").unwrap_or(first);
	let (masked_raw, codes) = mask_code_spans(stripped_bullet);
	let masked = strip_inline_md(&masked_raw);
	let sentences = split_sentences(&masked);
	let lead = sentences.first().copied().unwrap_or("");
	let now = sentences
		.iter()
		.take(3)
		.copied()
		.find(|text| has_now_or_no_longer(text));

	let mut sentence = shorten_sentence(now.unwrap_or(lead), 170);
	if let Some(now_text) = now
		&& now_text != lead
		&& is_dangling_sentence(now_text)
	{
		sentence = format!("{} {sentence}", shorten_sentence(lead, 0));
	}

	let text = unmask_code_spans(&sentence, &codes);
	let more = if is_list { items.saturating_sub(1) } else { 0 };
	if more > 0 {
		format!("{text} {more}\u{00a0}more in the notes.")
	} else {
		text
	}
}

fn heading_text(line: &str) -> Option<&str> {
	let hashes = line.bytes().take_while(|b| *b == b'#').count();
	if (1..=6).contains(&hashes) {
		line[hashes..].strip_prefix(' ').map(str::trim)
	} else {
		None
	}
}

fn extract_category_word(rest: &str) -> Option<&str> {
	let start = rest.find(|ch: char| ch.is_alphanumeric())?;
	let tail = &rest[start..];
	if tail
		.chars()
		.all(|ch| ch.is_alphanumeric() || ch == '_' || ch == ' ')
	{
		Some(tail.trim())
	} else {
		None
	}
}

/// Parses the newest release from root `changelog.md`.
pub fn latest_editor_release(markdown: &str, repository_url: &str) -> Option<EditorRelease> {
	let lines: Vec<&str> = markdown.lines().collect();
	let start = lines.iter().position(|line| line.starts_with("## ["))?;
	let head = lines[start];
	let after_open = head.strip_prefix("## [")?;
	let (version, rest) = after_open.split_once("](")?;
	let (url, rest) = rest.split_once(") (")?;
	let date = rest.strip_suffix(')')?;
	if !is_iso_date(date) {
		return None;
	}

	let file = format!("{repository_url}/blob/v{version}/changelog.md");
	let mut seen: HashMap<String, usize> = HashMap::new();
	let mut in_fence = false;

	for &line in &lines[..start] {
		if line.starts_with("```") {
			in_fence = !in_fence;
		}
		if !in_fence && let Some(text) = heading_text(line) {
			github_slug(text, &mut seen);
		}
	}

	let mut sections: Vec<EditorSection> = Vec::new();
	let mut current_written: Option<String> = None;
	let mut body: Option<Vec<String>> = None;

	let finish = |sections: &mut Vec<EditorSection>,
	              written: &mut Option<String>,
	              body: &mut Option<Vec<String>>| {
		if let Some(notes) = body.take()
			&& let Some(sec) = sections.last_mut()
			&& let Some(entry) = sec.entries.last_mut()
		{
			let key = written.as_deref().unwrap_or("");
			entry.summary =
				editor_summary_override(key).map_or_else(|| entry_summary(&notes), str::to_owned);
		}
		*written = None;
	};

	for &line in &lines[start..] {
		if line.starts_with("```") {
			in_fence = !in_fence;
		}
		if in_fence {
			continue;
		}
		if line.starts_with("## ") && line != head {
			break;
		}
		// Collapsed `<summary><strong>...</strong></summary>` (e.g. Performance).
		if let Some(after) = line.strip_prefix("<summary><strong>")
			&& let Some(inner) = after.strip_suffix("</strong></summary>")
			&& let Some(word) = extract_category_word(inner)
		{
			finish(&mut sections, &mut current_written, &mut body);
			sections.push(EditorSection {
				title: editor_section_title(word),
				entries: Vec::new(),
			});
			continue;
		}

		let Some(text) = heading_text(line) else {
			if let Some(ref mut notes) = body {
				notes.push(line.to_owned());
			}
			continue;
		};

		let anchor = github_slug(text, &mut seen);
		if let Some(after_h3) = line.strip_prefix("### ")
			&& let Some(word) = extract_category_word(after_h3)
		{
			finish(&mut sections, &mut current_written, &mut body);
			sections.push(EditorSection {
				title: editor_section_title(word),
				entries: Vec::new(),
			});
			continue;
		}

		if line.starts_with("#### ") && !sections.is_empty() {
			finish(&mut sections, &mut current_written, &mut body);
			if let Some(sec) = sections.last_mut() {
				sec.entries.push(EditorEntry {
					title: code_crate_names(editor_headline_override(text)),
					url: format!("{file}#{anchor}"),
					summary: String::new(),
					migration: None,
				});
			}
			current_written = Some(text.to_owned());
			body = Some(Vec::new());
			continue;
		}

		let hashes = line.bytes().take_while(|b| *b == b'#').count();
		if (5..=6).contains(&hashes) && text.to_ascii_lowercase().starts_with("migrat") {
			let key = current_written.as_deref().unwrap_or("");
			if let Some(sec) = sections.last_mut()
				&& let Some(entry) = sec.entries.last_mut()
			{
				entry.migration = Some(format!("{file}#{anchor}"));
				if let Some(notes) = body.take() {
					entry.summary = editor_summary_override(key)
						.map_or_else(|| entry_summary(&notes), str::to_owned);
				}
				if entry.summary.is_empty() {
					entry
						.summary
						.push_str("Existing code needs an edit to upgrade.");
				} else {
					entry
						.summary
						.push_str(" Existing code needs an edit to upgrade.");
				}
			}
			continue;
		}

		if let Some(ref notes) = body
			&& notes
				.iter()
				.any(|kept| !kept.trim().is_empty() && !kept.starts_with('_'))
		{
			finish(&mut sections, &mut current_written, &mut body);
		}
	}
	finish(&mut sections, &mut current_written, &mut body);

	Some(EditorRelease {
		version: version.to_owned(),
		date: date.to_owned(),
		url: url.to_owned(),
		sections: sections
			.into_iter()
			.filter(|sec| !sec.entries.is_empty())
			.collect(),
	})
}

/// Adds `class="nowrap"` to short `<a>` links (3 words or fewer, no inner tags).
pub fn nowrap_short_links(html: &str) -> String {
	if !html.contains("<a") {
		return html.to_owned();
	}
	let mut out = String::with_capacity(html.len() + 32);
	let mut cursor = 0;

	while let Some(rel) = html[cursor..].find("<a") {
		let start = cursor + rel;
		let after_a = html.as_bytes().get(start + 2).copied();
		if !matches!(after_a, Some(b'>' | b' ')) {
			out.push_str(&html[cursor..start + 2]);
			cursor = start + 2;
			continue;
		}
		let Some(open_end_rel) = html[start..].find('>') else {
			break;
		};
		let attrs = &html[start + 2..start + open_end_rel];
		let inner_start = start + open_end_rel + 1;
		let Some(close_rel) = html[inner_start..].find("</a>") else {
			break;
		};
		let inner = &html[inner_start..inner_start + close_rel];
		let end = inner_start + close_rel + "</a>".len();
		out.push_str(&html[cursor..start]);

		if !inner.contains('<') {
			let words = inner.split_whitespace().count();
			if (1..=3).contains(&words) {
				if let Some(cls_pos) = attrs.find("class=\"") {
					let insert = cls_pos + "class=\"".len();
					out.push_str("<a");
					out.push_str(&attrs[..insert]);
					out.push_str("nowrap ");
					out.push_str(&attrs[insert..]);
					out.push('>');
					out.push_str(inner);
					out.push_str("</a>");
					cursor = end;
					continue;
				}
				out.push_str("<a");
				out.push_str(attrs);
				out.push_str(" class=\"nowrap\">");
				out.push_str(inner);
				out.push_str("</a>");
				cursor = end;
				continue;
			}
		}

		out.push_str(&html[start..end]);
		cursor = end;
	}

	out.push_str(&html[cursor..]);
	out
}

/// Renders backtick spans as `<code>` and keeps hyphenated compounds whole with `.nowrap`.
pub fn with_code_and_compounds(text: &str) -> String {
	let escaped = text
		.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;");
	let mut out = String::with_capacity(escaped.len() + 32);
	let bytes = escaped.as_bytes();
	let mut i = 0;

	while i < bytes.len() {
		if escaped[i..].starts_with("``")
			&& let Some(end_rel) = escaped[i + 2..].find("``")
		{
			let inner = escaped[i + 2..i + 2 + end_rel].trim();
			out.push_str("<code>");
			out.push_str(inner);
			out.push_str("</code>");
			i = i + 2 + end_rel + 2;
			continue;
		}
		if bytes[i] == b'`'
			&& let Some(end_rel) = escaped[i + 1..].find('`')
		{
			out.push_str("<code>");
			out.push_str(&escaped[i + 1..i + 1 + end_rel]);
			out.push_str("</code>");
			i = i + 1 + end_rel + 1;
			continue;
		}
		// Scan non-space, non-backtick token to check for hyphenated compound.
		if !bytes[i].is_ascii_whitespace() {
			let mut j = i;
			while j < bytes.len() && !bytes[j].is_ascii_whitespace() && bytes[j] != b'`' {
				j += 1;
			}
			let token = &escaped[i..j];
			if token.contains('-') && !token.starts_with('-') && !token.ends_with('-') {
				out.push_str("<span class=\"nowrap\">");
				out.push_str(token);
				out.push_str("</span>");
			} else {
				out.push_str(token);
			}
			i = j;
			continue;
		}
		if let Some(ch) = escaped[i..].chars().next() {
			out.push(ch);
			i += ch.len_utf8();
		} else {
			break;
		}
	}
	out
}

/// Formats `YYYY-MM-DD` as `"12 April 2026"` (en-GB long date).
pub fn format_en_gb_date(iso: &str) -> String {
	const MONTHS: [&str; 12] = [
		"January",
		"February",
		"March",
		"April",
		"May",
		"June",
		"July",
		"August",
		"September",
		"October",
		"November",
		"December",
	];
	let parts: Vec<&str> = iso.split('-').collect();
	if parts.len() == 3
		&& let (Ok(year), Ok(month), Ok(day)) = (
			parts[0].parse::<u32>(),
			parts[1].parse::<usize>(),
			parts[2].parse::<u32>(),
		)
		&& (1..=12).contains(&month)
	{
		return format!("{day} {} {year}", MONTHS[month - 1]);
	}
	iso.to_owned()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn rejects_developer_stream_entries() {
		let bad = serde_json::json!({
			"title": "0.1.0 (2026-04-01)",
			"sections": [{
				"title": "Changed",
				"entries": [{
					"stream": "developer",
					"change_type": "user_change",
					"summary": "Internal refactor"
				}]
			}]
		});
		let err = parse_app_release(&bad, "0.1.0.json").unwrap_err();
		assert!(err.contains("only the `user` stream belongs on the website"));
	}

	#[test]
	fn formats_en_gb_dates() {
		assert_eq!(format_en_gb_date("2026-04-12"), "12 April 2026");
	}
}
