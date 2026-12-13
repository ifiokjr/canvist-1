//! The `/docs` sidebar, built from `docs/src/SUMMARY.md` so the mdBook and the
//! site share one table of contents.

use std::collections::HashMap;
use std::collections::HashSet;

use super::links::docs_route;

/// mdBook only reads this exact filename (`SUMMARY.md`).
pub const SUMMARY_PATH: &str = "SUMMARY.md";

/// Base URL for "Edit this page on GitHub" links.
pub const EDIT_BASE: &str = "https://github.com/canvist/canvist/edit/main/";

/// A source Markdown file loaded from `docs/src` or `crates|packages/*/readme.md`.
#[derive(Clone, Debug)]
pub struct DocsSourcePage {
	/// Docs path, such as `guides/performance.md` or virtual `crates/canvist_model.md`.
	pub path: String,
	/// Path relative to the repository root, for edit links.
	pub source: String,
	/// Raw Markdown body.
	pub body: String,
	/// Whether this file comes from `docs/src` (`true`) or a crate/package readme (`false`).
	pub in_book: bool,
}

/// One navigation entry in the docs sidebar and pager.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocsLink {
	pub path: String,
	pub source: String,
	pub route: String,
	/// Full title used for `<title>` and prev/next pager.
	pub title: String,
	/// Sidebar label with redundant group prefix trimmed.
	pub label: String,
	pub group: String,
}

/// One sidebar section of docs links.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocsGroup {
	pub title: String,
	pub links: Vec<DocsLink>,
}

/// One `[Title](./path.md)` entry parsed from `SUMMARY.md`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SummaryEntry {
	pub path: String,
	pub title: String,
	pub part: Option<String>,
}

struct GroupRule {
	title: &'static str,
	folders: &'static [&'static str],
	trim_cloud_prefix: bool,
}

const GROUP_RULES: &[GroupRule] = &[
	GroupRule {
		title: "Get started",
		folders: &["", "quick-start"],
		trim_cloud_prefix: false,
	},
	GroupRule {
		title: "Core concepts",
		folders: &["concepts"],
		trim_cloud_prefix: false,
	},
	GroupRule {
		title: "Extensions",
		folders: &["extensions"],
		trim_cloud_prefix: false,
	},
	GroupRule {
		title: "Guides",
		folders: &["guides"],
		trim_cloud_prefix: false,
	},
	GroupRule {
		title: "AI agents",
		folders: &["agents"],
		trim_cloud_prefix: false,
	},
	GroupRule {
		title: "canvist Cloud",
		folders: &["cloud"],
		trim_cloud_prefix: true,
	},
	GroupRule {
		title: "Reference",
		folders: &["reference"],
		trim_cloud_prefix: false,
	},
	GroupRule {
		title: "Rust crates",
		folders: &["crates"],
		trim_cloud_prefix: false,
	},
	GroupRule {
		title: "Packages",
		folders: &["packages"],
		trim_cloud_prefix: false,
	},
];

/// Parses `[Title](./path.md)` entries from mdBook's `SUMMARY.md` in order.
pub fn parse_summary(markdown: &str) -> Vec<SummaryEntry> {
	let mut entries = Vec::new();
	let mut seen = HashSet::new();
	let mut part: Option<String> = None;
	let mut saw_heading = false;

	for line in markdown.lines() {
		if let Some(rest) = line.strip_prefix('#')
			&& let Some(heading) = rest.strip_prefix(' ')
		{
			let title = heading.trim();
			if !title.is_empty() {
				// First `# Summary` is the book title, not a part heading.
				if saw_heading {
					part = Some(title.to_owned());
				}
				saw_heading = true;
				continue;
			}
		}

		let trimmed = line.trim_start();
		let Some(after_bullet) = trimmed
			.strip_prefix('-')
			.or_else(|| trimmed.strip_prefix('*'))
		else {
			continue;
		};
		let after_space = after_bullet.trim_start();
		if after_space.len() == after_bullet.len() {
			continue;
		}
		let Some(after_open) = after_space.strip_prefix('[') else {
			continue;
		};
		let Some(close_bracket) = after_open.find(']') else {
			continue;
		};
		let title = after_open[..close_bracket].trim();
		let rest = &after_open[close_bracket + 1..];
		let Some(after_paren) = rest.strip_prefix('(') else {
			continue;
		};
		let Some(close_paren) = after_paren.find(')') else {
			continue;
		};
		let raw_path = &after_paren[..close_paren];
		if raw_path.contains(char::is_whitespace)
			|| !std::path::Path::new(raw_path)
				.extension()
				.is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
		{
			continue;
		}
		let clean_path = raw_path
			.strip_prefix("./")
			.or_else(|| raw_path.strip_prefix('/'))
			.unwrap_or(raw_path);
		if !seen.insert(clean_path.to_owned()) {
			continue;
		}
		entries.push(SummaryEntry {
			path: clean_path.to_owned(),
			title: title.to_owned(),
			part: part.clone(),
		});
	}

	entries
}

/// Strips inline Markdown markup from a heading or prose paragraph.
pub fn plain_text(markdown: &str) -> String {
	// Strip Markdown links/images `![alt](url)` or `[label](url)` -> label/alt.
	let mut without_links = String::with_capacity(markdown.len());
	let bytes = markdown.as_bytes();
	let mut i = 0;
	while i < bytes.len() {
		let is_img = bytes[i] == b'!' && bytes.get(i + 1) == Some(&b'[');
		if is_img || bytes[i] == b'[' {
			let bracket_start = if is_img { i + 1 } else { i };
			if let Some(rel_close) = markdown[bracket_start + 1..].find(']') {
				let close_bracket = bracket_start + 1 + rel_close;
				if bytes.get(close_bracket + 1) == Some(&b'(')
					&& let Some(rel_paren) = markdown[close_bracket + 2..].find(')')
				{
					without_links.push_str(&markdown[bracket_start + 1..close_bracket]);
					i = close_bracket + 2 + rel_paren + 1;
					continue;
				}
			}
		}
		if let Some(ch) = markdown[i..].chars().next() {
			without_links.push(ch);
			i += ch.len_utf8();
		} else {
			break;
		}
	}

	// Remove backticks and asterisks.
	let no_ticks: String = without_links
		.chars()
		.filter(|ch| *ch != '`' && *ch != '*')
		.collect();

	// Strip emphasis underscores around words while keeping `canvist_model`.
	let mut unemph = String::with_capacity(no_ticks.len());
	let chars: Vec<char> = no_ticks.chars().collect();
	let mut idx = 0;
	while idx < chars.len() {
		if chars[idx] == '_' {
			let prev_is_word =
				idx > 0 && (chars[idx - 1].is_alphanumeric() || chars[idx - 1] == '_');
			if !prev_is_word && let Some(end_rel) = chars[idx + 1..].iter().position(|c| *c == '_')
			{
				let end = idx + 1 + end_rel;
				let next_is_word = end + 1 < chars.len()
					&& (chars[end + 1].is_alphanumeric() || chars[end + 1] == '_');
				if end > idx + 1 && !next_is_word {
					for ch in &chars[idx + 1..end] {
						unemph.push(*ch);
					}
					idx = end + 1;
					continue;
				}
			}
		}
		unemph.push(chars[idx]);
		idx += 1;
	}

	unemph.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text of the page's first `# Heading`, if present.
pub fn first_heading(body: &str) -> Option<String> {
	for line in body.lines() {
		if let Some(rest) = line.strip_prefix("# ") {
			let trimmed = rest.trim().trim_end_matches('#').trim();
			if !trimmed.is_empty() {
				return Some(plain_text(trimmed));
			}
		}
	}
	None
}

/// The first prose paragraph of `body`, trimmed to `max_length` characters.
pub fn first_paragraph(body: &str, max_length: usize) -> Option<String> {
	let mut stripped = String::with_capacity(body.len());
	let mut in_fence = false;
	for line in body.lines() {
		if line.starts_with("```") {
			in_fence = !in_fence;
			continue;
		}
		if !in_fence {
			stripped.push_str(line);
			stripped.push('\n');
		}
	}

	let mut current = String::new();
	let mut blocks = Vec::new();
	for line in stripped.lines() {
		if line.trim().is_empty() {
			if !current.trim().is_empty() {
				blocks.push(current.trim().to_owned());
				current.clear();
			}
		} else {
			if !current.is_empty() {
				current.push('\n');
			}
			current.push_str(line);
		}
	}
	if !current.trim().is_empty() {
		blocks.push(current.trim().to_owned());
	}

	let paragraph = blocks.into_iter().find(|block| {
		if block.is_empty() {
			return false;
		}
		if block.starts_with('#')
			|| block.starts_with('|')
			|| block.starts_with('>')
			|| block.starts_with('<')
			|| block.starts_with("![")
			|| block.starts_with("- ")
			|| block.starts_with("* ")
			|| block.starts_with("+ ")
		{
			return false;
		}
		// Ordered list item (`1. `).
		let digits = block.bytes().take_while(u8::is_ascii_digit).count();
		if digits > 0 && block[digits..].starts_with(". ") {
			return false;
		}
		true
	})?;

	let text = plain_text(&paragraph);
	if text.chars().count() <= max_length {
		return Some(text);
	}
	let cut: String = text.chars().take(max_length.saturating_sub(1)).collect();
	if let Some(last_space) = cut.rfind(' ') {
		Some(format!("{}…", &cut[..last_space]))
	} else {
		Some(format!("{cut}…"))
	}
}

fn folder_of(path: &str) -> &str {
	match path.find('/') {
		Some(slash) => &path[..slash],
		None => "",
	}
}

fn title_case(folder: &str) -> String {
	let spaced: String = folder
		.split(['-', '_'])
		.filter(|seg| !seg.is_empty())
		.collect::<Vec<_>>()
		.join(" ");
	let mut chars = spaced.chars();
	match chars.next() {
		Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
		None => String::new(),
	}
}

fn fallback_title(path: &str) -> String {
	let name = path.strip_suffix(".md").unwrap_or(path);
	let folder = folder_of(path);
	if folder == "crates" || folder == "packages" {
		return name[folder.len() + 1..].to_owned();
	}
	title_case(name)
}

fn trim_cloud_prefix(title: &str) -> String {
	let lower = title.to_ascii_lowercase();
	let rest_offset = if let Some(after) = lower.strip_prefix("canvist ") {
		let ws = after.len() - after.trim_start().len();
		let after_ws = &after[ws..];
		if let Some(after_cloud) = after_ws.strip_prefix("cloud") {
			let after_colon = after_cloud.strip_prefix(':').unwrap_or(after_cloud);
			let trimmed_start = after_colon.trim_start();
			if trimmed_start.len() < after_colon.len() {
				Some(title.len() - trimmed_start.len())
			} else {
				None
			}
		} else {
			None
		}
	} else if let Some(after_cloud) = lower.strip_prefix("cloud") {
		let after_colon = after_cloud.strip_prefix(':').unwrap_or(after_cloud);
		let trimmed_start = after_colon.trim_start();
		if trimmed_start.len() < after_colon.len() {
			Some(title.len() - trimmed_start.len())
		} else {
			None
		}
	} else {
		None
	};

	match rest_offset {
		Some(offset) if !title[offset..].is_empty() => title[offset..].to_owned(),
		_ => title.to_owned(),
	}
}

fn is_readme(path: &str) -> bool {
	let lower = path.to_ascii_lowercase();
	lower == "readme.md" || lower.ends_with("/readme.md")
}

/// Groups every page into sidebar sections in `SUMMARY.md` part order, then
/// `GROUP_RULES` folder order.
pub fn build_docs_nav(pages: &[DocsSourcePage], summary: &[SummaryEntry]) -> Vec<DocsGroup> {
	let by_path: HashMap<&str, &DocsSourcePage> = pages
		.iter()
		.map(|page| (page.path.as_str(), page))
		.collect();
	let summary_map: HashMap<&str, &SummaryEntry> = summary
		.iter()
		.map(|entry| (entry.path.as_str(), entry))
		.collect();

	let mut ordered: Vec<&str> = summary
		.iter()
		.map(|entry| entry.path.as_str())
		.filter(|path| by_path.contains_key(path))
		.collect();
	let mut extra: Vec<&str> = pages
		.iter()
		.map(|page| page.path.as_str())
		.filter(|path| !summary_map.contains_key(path))
		.collect();
	extra.sort_unstable();
	ordered.extend(extra);

	let mut parts: Vec<&str> = Vec::new();
	for entry in summary {
		if let Some(part) = entry.part.as_deref()
			&& !parts.contains(&part)
		{
			parts.push(part);
		}
	}

	let group_order = |title: &str| -> usize {
		if let Some(pos) = parts.iter().position(|part| *part == title) {
			return pos;
		}
		if let Some(pos) = GROUP_RULES.iter().position(|rule| rule.title == title) {
			return parts.len() + pos;
		}
		parts.len() + GROUP_RULES.len()
	};

	let mut groups: HashMap<String, DocsGroup> = HashMap::new();
	for path in ordered {
		let Some(page) = by_path.get(path) else {
			continue;
		};
		let entry = summary_map.get(path).copied();
		let folder = folder_of(path);
		let rule = GROUP_RULES
			.iter()
			.find(|candidate| candidate.folders.contains(&folder));
		let default_group = rule.map_or_else(|| title_case(folder), |found| found.title.to_owned());
		let group_title = entry
			.and_then(|item| item.part.clone())
			.unwrap_or(default_group);
		let title = entry
			.map(|item| item.title.clone())
			.or_else(|| first_heading(&page.body))
			.unwrap_or_else(|| fallback_title(path));
		let label = if rule.is_some_and(|found| found.trim_cloud_prefix) {
			trim_cloud_prefix(&title)
		} else {
			title.clone()
		};
		let link = DocsLink {
			path: page.path.clone(),
			source: page.source.clone(),
			route: docs_route(path),
			title,
			label,
			group: group_title.clone(),
		};
		let group = groups.entry(group_title.clone()).or_insert_with(|| {
			DocsGroup {
				title: group_title,
				links: Vec::new(),
			}
		});
		if is_readme(path) && folder.is_empty() {
			group.links.insert(0, link);
		} else {
			group.links.push(link);
		}
	}

	let mut list: Vec<DocsGroup> = groups.into_values().collect();
	list.sort_by_key(|group| group_order(&group.title));
	list
}

/// Flattens sidebar groups in reading order, for previous and next links.
pub fn flatten(groups: &[DocsGroup]) -> Vec<DocsLink> {
	groups
		.iter()
		.flat_map(|group| group.links.iter().cloned())
		.collect()
}

/// Sidebar section title a page sits under (splits `"Get started"` into
/// `"Get started"`, `"Platforms"`, and `"Servers"`).
pub fn sidebar_group_of<'a>(group: &'a str, path: &str) -> &'a str {
	if group != "Get started" {
		return group;
	}
	if let Some(rest) = path.strip_prefix("quick-start/") {
		if rest.starts_with("server-") || rest == "ssr.md" {
			return "Servers";
		}
		if rest != "readme.md" {
			return "Platforms";
		}
	}
	group
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn summary_parser_tracks_parts_and_skips_book_title() {
		let entries = parse_summary(
			"# Summary\n\n[Introduction](./readme.md)\n\n# Get started\n\n- \
			 [Web](./quick-start/web.md)\n- [Server: Node](./quick-start/server-node.md)\n",
		);
		assert_eq!(entries.len(), 2);
		assert_eq!(entries[0].path, "quick-start/web.md");
		assert_eq!(entries[0].part.as_deref(), Some("Get started"));
		assert_eq!(
			sidebar_group_of("Get started", &entries[0].path),
			"Platforms"
		);
		assert_eq!(sidebar_group_of("Get started", &entries[1].path), "Servers");
	}

	#[test]
	fn first_paragraph_skips_headings_and_fences() {
		let md = "# Title\n\n```ts\nconst a = 1;\n```\n\n**canvist** works with `canvist_model` \
		          and [links](./a.md).\n";
		assert_eq!(
			first_paragraph(md, 160).as_deref(),
			Some("canvist works with canvist_model and links.")
		);
	}
}
