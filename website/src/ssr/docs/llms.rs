//! `/llms.txt` and `/llms-full.txt` generation from `docs/src/SUMMARY.md`.

use super::links::docs_route;
use super::links::normalize_posix;
use super::nav::first_heading;
use super::nav::first_paragraph;

const SUMMARY_LINE: &str =
	"canvist is a rich-text editor you build from extensions. A Rust core paints every pixel to a \
	 canvas, the same engine runs in the browser (with React and Vue), in React Native, Flutter, \
	 iOS, Android, desktop, and Lynx apps, and on servers (TypeScript, Rust, Dart), documents \
	 collaborate (the 0.2.2 packages on the registries sync through Yjs and y-websocket's \
	 protocol; canvist's own CRDT, `canvist_crdt`, and the binary `canvist-sync` v1 protocol are \
	 on `main`, ship in the next release, and are what canvist Cloud Sync speaks), and typed APIs \
	 make calling an unregistered extension a compile error.";

const NOTES: &[&str] = &[
	"canvist 0.2.2 is published on npm (`@canvist/*`), crates.io (`canvist`, `canvist_desktop` \
	 and the other crates), pub.dev (`canvist`, `canvist_flutter`, `canvist_extensions`), Maven \
	 Central (`io.github.ifiokjr:canvist-android`), and Swift Package Manager \
	 (`github.com/canvist/canvist-swift`). Install from the registry, as each quick start shows. \
	 Two exceptions: `@canvist/extension-markdown-reveal` is not on npm (import `markdownReveal` \
	 from `@canvist/headless/full` or `@canvist/web/full`), and the iOS `Canvist` pod is not on \
	 CocoaPods. `canvist_crdt` on crates.io is only a placeholder until the next release. Until \
	 1.0, a minor release can change APIs.",
	"Available: `canvist` (Rust), `@canvist/headless` (Node, Deno, Bun, Workers), \
	 `@canvist/collab` (the same, as collaborating peers: Yjs in 0.2.2, `canvist-sync` v1 from \
	 the next release), `@canvist/ssr` (server-side rendering), `@canvist/scene` (canvas scenes \
	 on servers), `@canvist/core` (types and extension descriptors, no WebAssembly), `canvist` \
	 (Dart), `canvist_flutter`, `canvist_desktop` (macOS, Windows, and Linux), `@canvist/web`, \
	 `@canvist/react`, `@canvist/vue`, `@canvist/canvas`, the `Canvist` Swift package (iOS), and \
	 `canvist-android`. In preview: `@canvist/react-native` and `@canvist/lynx`, which are on npm \
	 but need the iOS `Canvist` pod built from the repository, because it isn't on CocoaPods. One \
	 package per extension is on npm as `@canvist/extension-<name>` (for example \
	 `@canvist/extension-table`, 42 of them at 0.2.2); `@canvist/headless/full` and \
	 `@canvist/web/full` bundle them all. In Dart every extension is in `canvist_extensions`. Do \
	 not invent other packages.",
	"Read the agent guide first: it has the minimal integration per platform, a checklist, and \
	 common pitfalls.",
];

/// One page of the book in `SUMMARY.md` order.
#[derive(Clone, Debug)]
pub struct LlmsPage {
	pub path: String,
	pub title: String,
	pub part: Option<String>,
	pub markdown: String,
}

fn absolute(route: &str, origin: &str) -> String {
	let base = origin.trim_end_matches('/');
	if route.starts_with('/') {
		format!("{base}{route}")
	} else {
		format!("{base}/{route}")
	}
}

/// Drops the book's `<h1 class="brand-title">...</h1>` HTML logo header.
fn without_html(markdown: &str) -> String {
	if let Some(start) = markdown.find("<h1 class=\"brand-title\">")
		&& let Some(end_rel) = markdown[start..].find("</h1>")
	{
		let after = markdown[start + end_rel + "</h1>".len()..].trim_start();
		return format!("{}# canvist\n\n{after}", &markdown[..start]);
	}
	markdown.to_owned()
}

/// `/llms.txt`: index of every book page grouped by summary part.
pub fn llms_index(pages: &[LlmsPage], origin: &str) -> String {
	let mut lines = vec![
		"# canvist".to_owned(),
		String::new(),
		format!("> {SUMMARY_LINE}"),
		String::new(),
	];
	for note in NOTES {
		lines.push(format!("- {note}"));
	}
	let mut part: Option<&str> = None;
	for page in pages {
		let heading = page.part.as_deref().unwrap_or("Docs");
		if part != Some(heading) {
			lines.push(String::new());
			lines.push(format!("## {heading}"));
			lines.push(String::new());
			part = Some(heading);
		}
		let cleaned = without_html(&page.markdown);
		let summary = first_paragraph(&cleaned, 200);
		let link = format!(
			"- [{}]({})",
			page.title,
			absolute(&docs_route(&page.path), origin)
		);
		match summary {
			Some(desc) => lines.push(format!("{link}: {desc}")),
			None => lines.push(link),
		}
	}
	lines.push(String::new());
	lines.push("## Optional".to_owned());
	lines.push(String::new());
	lines.push(format!(
		"- [Every page in one file]({}): the full docs as markdown",
		absolute("/llms-full.txt", origin)
	));
	lines.push(
		"- [Source and examples](https://github.com/canvist/canvist): the repository".to_owned(),
	);
	lines.push(String::new());
	lines.join("\n")
}

/// `/llms-full.txt`: every book page concatenated with absolute links.
pub fn llms_full(pages: &[LlmsPage], origin: &str) -> String {
	let sections: Vec<String> = pages
		.iter()
		.map(|page| {
			let cleaned = without_html(&page.markdown);
			let body = absolute_links(&cleaned, &page.path, origin)
				.trim()
				.to_owned();
			let source = absolute(&docs_route(&page.path), origin);
			let title = if first_heading(&body).is_none() {
				format!("# {}\n\n", page.title)
			} else {
				String::new()
			};
			format!("{title}{body}\n\nSource: {source}")
		})
		.collect();
	format!(
		"# canvist\n\n> {SUMMARY_LINE}\n\n{}\n",
		sections.join("\n\n---\n\n")
	)
}

fn has_scheme(href: &str) -> bool {
	let Some(colon) = href.find(':') else {
		return false;
	};
	colon > 0 && href[..colon].bytes().all(|b| b.is_ascii_alphabetic())
}

/// Rewrites `./other.md#part` Markdown links relative to `path` into absolute URLs.
pub fn absolute_links(markdown: &str, path: &str, origin: &str) -> String {
	let dir = match path.rfind('/') {
		Some(idx) => &path[..idx],
		None => "",
	};
	let mut out = String::with_capacity(markdown.len() + 64);
	let mut cursor = 0;

	while let Some(rel) = markdown[cursor..].find("](") {
		let open_pos = cursor + rel;
		out.push_str(&markdown[cursor..open_pos + 2]);
		let href_start = open_pos + 2;
		let rest = &markdown[href_start..];
		let Some(close_rel) = rest.find(')') else {
			out.push_str(rest);
			return out;
		};
		let href = &rest[..close_rel];
		if href.is_empty()
			|| href.contains(char::is_whitespace)
			|| has_scheme(href)
			|| href.starts_with('#')
		{
			out.push_str(href);
		} else if href.starts_with('/') {
			out.push_str(&absolute(href, origin));
		} else {
			let (target, hash) = match href.split_once('#') {
				Some((before, after)) => (before, Some(after)),
				None => (href, None),
			};
			let joined = if dir.is_empty() {
				target.to_owned()
			} else {
				format!("{dir}/{target}")
			};
			let resolved = normalize_posix(&joined);
			if resolved.starts_with("..") {
				out.push_str(href);
			} else {
				let route = if std::path::Path::new(&resolved)
					.extension()
					.is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
				{
					docs_route(&resolved)
				} else {
					format!("/docs/{resolved}")
				};
				out.push_str(&absolute(&route, origin));
				if let Some(anchor) = hash {
					out.push('#');
					out.push_str(anchor);
				}
			}
		}
		out.push(')');
		cursor = href_start + close_rel + 1;
	}

	out.push_str(&markdown[cursor..]);
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn rewrites_relative_markdown_links() {
		let rewritten = absolute_links(
			"See [perf](./performance.md#budget) and [ext](../extensions/readme.md).",
			"guides/fonts.md",
			"https://canvist.dev",
		);
		assert_eq!(
			rewritten,
			"See [perf](https://canvist.dev/docs/guides/performance#budget) and [ext](https://canvist.dev/docs/extensions)."
		);
	}
}
