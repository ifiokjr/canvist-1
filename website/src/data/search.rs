//! Docs search index types, best bets, word-match filtering, and ranking
//! shared between the SSR index generator and the `wasm32` search modal.
//!
//! Replaces Pagefind with a pure-Rust/WASM full-text search over the sections
//! extracted by `leptoskit_docs` + the 31 curated best bets from
//! `website/src/components/docs/search-results.ts`.

use serde::Deserialize;
use serde::Serialize;

/// Maximum results initially shown in the docs search modal.
pub const MAX_HITS: usize = 8;

/// One section entry serialized into `/docs/search-index.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchIndexEntry {
	pub title: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub section: Option<String>,
	pub url: String,
	pub text: String,
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub terms: Vec<String>,
}

/// One row displayed in the search modal listbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
	pub title: String,
	pub section: Option<String>,
	pub url: String,
	/// Escaped HTML excerpt (may contain `<mark>...</mark>` highlights).
	pub excerpt_html: String,
}

/// Fallback hit offered when nothing matches.
pub fn fallback_hit() -> SearchHit {
	SearchHit {
		title: "Pick your platform".to_owned(),
		section: None,
		url: "/docs/quick-start".to_owned(),
		excerpt_html: "Find your platform, see what works there today, and jump to its \
		               five-minute quick start."
			.to_owned(),
	}
}

/// Status line when nothing matches `term`.
pub fn no_match_status(term: &str) -> String {
	format!(
		"Nothing in the docs mentions \u{201c}{term}\u{201d}. Start from Pick your platform, or \
		 try another word."
	)
}

/// Status line describing match counts.
pub fn status_for(term: &str, matches: usize, shown: usize) -> String {
	let count = matches.max(shown);
	let pages = if count == 1 {
		format!("1 page matches \u{201c}{term}\u{201d}.")
	} else {
		format!("{count} pages match \u{201c}{term}\u{201d}.")
	};
	if count > shown {
		format!("{pages} Showing the top {shown}.")
	} else {
		pages
	}
}

/// Curated best bet for high-intent documentation queries.
pub fn best_bet_for(raw_term: &str) -> Option<SearchHit> {
	let term = raw_term.trim().to_lowercase();
	if term.is_empty() {
		return None;
	}
	let starts_any = |prefixes: &[&str]| prefixes.iter().any(|p| term.starts_with(p));
	let words: Vec<&str> = term
		.split(|c: char| !c.is_alphanumeric())
		.filter(|w| !w.is_empty())
		.collect();
	let has_word = |targets: &[&str]| words.iter().any(|w| targets.contains(w));

	let hit = |title: &str, section: Option<&str>, url: &str, excerpt: &str| {
		SearchHit {
			title: title.to_owned(),
			section: section.map(str::to_owned),
			url: url.to_owned(),
			excerpt_html: escape_html(excerpt),
		}
	};

	if starts_any(&[
		"quickstart",
		"quick start",
		"get started",
		"getting started",
		"install",
	]) {
		return Some(hit(
			"Pick your platform",
			None,
			"/docs/quick-start",
			"Find your platform, see what works there today, and jump to its five-minute quick \
			 start.",
		));
	}
	if starts_any(&[
		"collab",
		"colab",
		"realtime",
		"real-time",
		"real time",
		"multiplayer",
		"crdt",
		"coedit",
		"co-edit",
	]) {
		return Some(hit(
			"Collaboration",
			None,
			"/docs/guides/collaboration",
			"Put live editors in a room, merge edits in any order, run a sync server, or use \
			 canvist Cloud.",
		));
	}
	if starts_any(&["accessib", "a11y", "screenreader", "screen reader"])
		|| words.first() == Some(&"aria")
	{
		return Some(hit(
			"Text input on the web",
			Some("Screen readers"),
			"/docs/guides/web-input#screen-readers",
			"A hidden copy of the document beside the canvas, a named textbox, and an axe audit \
			 on every change.",
		));
	}
	if has_word(&["tiptap", "remirror", "prosemirror"]) {
		return Some(hit(
			"Parity with TipTap and Remirror",
			None,
			"/docs/extensions/parity",
			"Which TipTap and Remirror extensions canvist has, and what each one is called here.",
		));
	}
	if starts_any(&[
		"slash",
		"suggest",
		"@mention",
		"@ mention",
		"mention",
		"autocomplete",
	]) {
		return Some(hit(
			"Extensions",
			Some("Mentions, hashtags, and emoji"),
			"/docs/extensions#mentions-hashtags-and-emoji",
			"One suggestion system: a trigger character starts a query, and you show your own \
			 popup at the caret with the matches.",
		));
	}
	if starts_any(&["api key", "apikey", "token", "auth", "jwt"]) {
		return Some(hit(
			"canvist Cloud Sync",
			Some("1. Mint a client token on your server"),
			"/docs/cloud/sync#1-mint-a-client-token-on-your-server",
			"Your API key stays on your server. For each user, mint a short-lived client token \
			 that covers only the documents they may open.",
		));
	}
	if starts_any(&[
		"native sync",
		"native crdt",
		"canvist-sync",
		"canvist sync",
		"yjs",
		"y-websocket",
		"ywebsocket",
		"hocuspocus",
		"yrs",
		"fromyjs",
		"from yjs",
		"from_yjs",
	]) {
		return Some(hit(
			"Collaboration",
			Some("Which release has native sync"),
			"/docs/guides/collaboration#which-release-has-native-sync",
			"0.2.2 on the registries syncs through Yjs and y-websocket; canvist\u{2019}s own CRDT \
			 and the canvist-sync protocol ship in the next release.",
		));
	}
	if matches!(
		term.as_str(),
		"plugin" | "plugins" | "extension" | "extensions"
	) {
		return Some(hit(
			"Extensions",
			None,
			"/docs/concepts/extensions",
			"Every feature is an extension: how they shape your editor, so you register exactly \
			 the features your app needs.",
		));
	}
	if starts_any(&[
		"mobile keyboard",
		"virtual keyboard",
		"on-screen keyboard",
		"onscreen keyboard",
		"soft keyboard",
		"touch keyboard",
		"android keyboard",
		"gboard",
	]) {
		return Some(hit(
			"Text input on the web",
			None,
			"/docs/guides/web-input",
			"Typing, composition and on-screen keyboards: a hidden textarea follows the caret, \
			 and Gboard\u{2019}s Unidentified keys arrive through beforeinput.",
		));
	}
	if starts_any(&[
		"readonly",
		"read-only",
		"read only",
		"editable",
		"non-editable",
		"seteditable",
		"set editable",
		"disable editing",
		"lock editor",
	]) {
		return Some(hit(
			"Quick start: Web",
			Some("6. Read-only editors and placeholders"),
			"/docs/quick-start/web#6-read-only-editors-and-placeholders",
			"Start an editor read-only, or switch it later with setEditable; give an empty editor \
			 placeholder text.",
		));
	}
	if starts_any(&["mobile", "ios", "iphone", "ipad", "android"]) {
		return Some(hit(
			"Pick your platform",
			None,
			"/docs/quick-start",
			"iOS, Android, Flutter, React Native and the rest: see what works on each today, and \
			 open its quick start.",
		));
	}
	if starts_any(&["ime", "input method", "composition", "preedit"]) {
		return Some(hit(
			"Text input on the web",
			Some("Composition, the clipboard, and drops"),
			"/docs/guides/web-input#composition-the-clipboard-and-drops",
			"Japanese, Chinese and Korean input methods compose in place, and key bindings wait \
			 until the composition ends.",
		));
	}
	if starts_any(&["dictat", "speech", "voice"]) {
		return Some(hit(
			"Dictation",
			None,
			"/docs/guides/dictation",
			"Let people talk into the editor: run the dictation relay, give your app tokens, and \
			 dictate from iOS and Android.",
		));
	}
	if starts_any(&[
		"license",
		"licence",
		"unlicense",
		"public domain",
		"open source",
		"opensource",
		"free",
	]) {
		return Some(hit(
			"Introduction",
			Some("Why canvist"),
			"/docs#why-canvist",
			"Free forever: the code is released into the public domain under the Unlicense.",
		));
	}
	if starts_any(&["pric", "cost", "plan", "billing", "mad"]) {
		return Some(hit(
			"Plans and billing",
			None,
			"/docs/cloud/billing",
			"What canvist Cloud costs: plans, monthly active documents, overage and conversions.",
		));
	}
	if starts_any(&[
		"svelte", "angular", "solid", "astro", "qwik", "preact", "ember", "alpine",
	]) || words.first() == Some(&"lit")
	{
		return Some(hit(
			"Quick start: Web",
			None,
			"/docs/quick-start/web",
			"@canvist/web puts a live editor on any web page: give createEditor an element, from \
			 whichever framework renders it.",
		));
	}
	if starts_any(&["electron", "tauri", "wails", "neutralino"]) {
		return Some(hit(
			"Quick start: Web",
			None,
			"/docs/quick-start/web",
			"An Electron or Tauri window is a web page, so @canvist/web is its editor. For a \
			 native Rust window, see Quick start: Desktop.",
		));
	}
	if starts_any(&[
		"roadmap",
		"road map",
		"planned",
		"whats next",
		"what's next",
		"coming soon",
		"upcoming",
	]) {
		return Some(hit(
			"Parity with TipTap and Remirror",
			Some("How to read the status"),
			"/docs/extensions/parity#how-to-read-the-status",
			"What ships today, what is planned and what won't ship, feature by feature, with \
			 notes on how planned features will work.",
		));
	}
	if matches!(term.as_str(), "overview" | "cloud overview") {
		return Some(hit(
			"canvist Cloud",
			None,
			"/docs/cloud",
			"The overview of canvist Cloud: Sync, Convert and History, their status, and how to \
			 get a project.",
		));
	}
	if starts_any(&["self-host", "self host", "selfhost"]) {
		return Some(hit(
			"Self-hosting",
			None,
			"/docs/cloud/self-hosting",
			"Run canvist Cloud's server yourself, built from the same source and Dockerfile, \
			 free, with no caps.",
		));
	}
	if starts_any(&[
		"migrat",
		"upgrad",
		"breaking",
		"0.2.2",
		"headless split",
		"package split",
	]) {
		return Some(hit(
			"Pick your platform",
			Some("Upgrading from 0.2.1"),
			"/docs/quick-start#upgrading-from-021",
			"0.2.2 splits @canvist/headless into packages you pick from: what to import from \
			 @canvist/collab, @canvist/ssr, and @canvist/scene now.",
		));
	}
	if starts_any(&["undo", "redo"]) {
		return Some(hit(
			"Extensions",
			Some("History"),
			"/docs/extensions#history",
			"Undo and redo: the commands and the keys (Mod-z, Mod-Shift-z, Mod-y).",
		));
	}
	if matches!(
		term.as_str(),
		"node"
			| "nodejs"
			| "node.js"
			| "deno"
			| "bun"
			| "worker"
			| "workers"
			| "cloudflare workers"
			| "server"
	) {
		return Some(hit(
			"Quick start: TypeScript",
			None,
			"/docs/quick-start/server-typescript",
			"Add canvist to a Node, Deno, Bun, or Workers project, then load, edit, and export a \
			 document with typed commands.",
		));
	}
	if starts_any(&["pdf", "docx", "conver"])
		|| matches!(
			term.as_str(),
			"word" | "word doc" | "word docs" | "word document" | "word documents" | "word files"
		) {
		return Some(hit(
			"canvist Cloud Convert",
			None,
			"/docs/cloud/convert",
			"Convert between JSON, HTML, Markdown, and plain text with one HTTP call. PDF and \
			 Word files aren't supported.",
		));
	}
	if matches!(
		term.as_str(),
		"image"
			| "images"
			| "video"
			| "videos"
			| "youtube"
			| "audio"
			| "media"
			| "file"
			| "files"
			| "attachment"
			| "attachments"
			| "upload image"
			| "insert image"
	) {
		return Some(hit(
			"Extensions",
			Some("Media"),
			"/docs/extensions#media",
			"Images, YouTube and Twitch videos, audio, and file attachments: atomic blocks whose \
			 attributes say what to show.",
		));
	}
	if starts_any(&["spell"]) {
		return Some(hit(
			"Parity with TipTap and Remirror",
			Some("Spellcheck"),
			"/docs/extensions/parity#spellcheck",
			"No spelling underlines yet: a canvas holds no text for the browser to check. \
			 Autocorrect, suggestions, and dictation still work.",
		));
	}
	if starts_any(&[
		"rtl",
		"bidi",
		"right-to-left",
		"right to left",
		"arabic",
		"hebrew",
		"i18n",
	]) {
		return Some(hit(
			"Parity with TipTap and Remirror",
			Some("Editing behaviour"),
			"/docs/extensions/parity#editing-behaviour",
			"Bidirectional text is built in: layout runs the Unicode bidi algorithm on each \
			 block, and a block's direction can be set by hand.",
		));
	}
	if starts_any(&["word count", "wordcount", "character count", "char count"]) {
		return Some(hit(
			"Extensions",
			Some("Character count"),
			"/docs/extensions#character-count",
			"Counts characters and words, and with a limit, refuses edits that would take the \
			 document past it.",
		));
	}
	if starts_any(&[
		"onchange",
		"on change",
		"onupdate",
		"on update",
		"subscribe",
		"event",
		"listener",
		"watch changes",
	]) {
		return Some(hit(
			"Browser API reference",
			Some("Editor"),
			"/docs/reference/web-api#editor",
			"editor.subscribe(listener) calls back after every change to the document, the \
			 selection, focus, or editable, and returns an unsubscribe function.",
		));
	}
	if starts_any(&[
		"getjson",
		"get json",
		"gethtml",
		"get html",
		"gettext",
		"get text",
		"getmarkdown",
		"tojson",
		"tohtml",
		"export",
		"serial",
		"save",
		"setcontent",
		"set content",
	]) {
		return Some(hit(
			"Import and export",
			Some("Export"),
			"/docs/guides/import-export#export",
			"Read a document as ProseMirror JSON, HTML, Markdown, or text with export, and load \
			 it back with setContent.",
		));
	}
	if starts_any(&[
		"custom extension",
		"write extension",
		"build extension",
		"create extension",
		"extension api",
	]) {
		return Some(hit(
			"Build your own editor",
			Some("Add your own extension"),
			"/docs/extensions/build-your-own-editor#add-your-own-extension",
			"When the catalogue doesn't have what you need, write an extension in Rust: a \
			 command, a keyboard shortcut, and a typed handle.",
		));
	}
	if starts_any(&["browser", "safari", "firefox", "chrome", "chromium", "edge"]) {
		return Some(hit(
			"Quick start: Web",
			None,
			"/docs/quick-start/web",
			"@canvist/web works in Chromium, Firefox, and Safari, and its tests run in all three \
			 on every change.",
		));
	}
	if has_word(&[
		"lexical",
		"slate",
		"slatejs",
		"quill",
		"quilljs",
		"ckeditor",
		"editorjs",
		"draftjs",
		"lexxy",
		"vs",
		"versus",
		"alternative",
		"alternatives",
		"compare",
		"comparison",
	]) {
		return Some(hit(
			"Introduction",
			Some("Why canvist"),
			"/docs#why-canvist",
			"How canvist differs from contenteditable editors: one Rust core paints every pixel, \
			 on every platform, with typed APIs.",
		));
	}
	None
}

/// Tokenize text into lowercase alphanumeric words.
pub fn words(text: &str) -> Vec<String> {
	text.to_lowercase()
		.split(|ch: char| !ch.is_alphanumeric())
		.filter(|w| !w.is_empty())
		.map(str::to_owned)
		.collect()
}

/// Whether `want` and `word` represent the same word or simple English inflection.
pub fn same_word(want: &str, word: &str) -> bool {
	let want_chars: Vec<char> = want.chars().collect();
	let word_chars: Vec<char> = word.chars().collect();
	let head = want_chars
		.len()
		.min(4)
		.max(want_chars.len().saturating_sub(2));
	if word_chars.len() >= head && word_chars[..head] == want_chars[..head] {
		return true;
	}
	if word_chars.len() >= 3 && want.starts_with(word) {
		let tail = &want[word.len()..];
		if matches!(
			tail,
			"s" | "es" | "d" | "ed" | "ing" | "r" | "er" | "rs" | "ers" | "ion" | "ions" | "ly"
		) || (tail.len() == 4 && tail.ends_with("ing"))
		{
			return true;
		}
	}
	let shared = want_chars
		.iter()
		.zip(word_chars.iter())
		.take_while(|(a, b)| a == b)
		.count();
	shared >= 5 && shared + 3 >= want_chars.len() && shared + 3 >= word_chars.len()
}

/// Escape plain text for HTML output.
pub fn escape_html(text: &str) -> String {
	text.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
		.replace('"', "&quot;")
}

/// Score and search `entries` for `term`, deduplicating per page and prepending
/// any matching curated best bet.
pub fn search_entries(term: &str, entries: &[SearchIndexEntry]) -> Vec<SearchHit> {
	let wanted: Vec<String> = words(term)
		.into_iter()
		.filter(|w| w.chars().count() >= 2)
		.collect();
	let mut scored: Vec<(u32, &SearchIndexEntry)> = Vec::new();
	if !wanted.is_empty() {
		for entry in entries {
			let title_words = words(&entry.title);
			let section_words = entry.section.as_deref().map(words).unwrap_or_default();
			let text_words = words(&entry.text);
			let term_words: Vec<String> = entry.terms.iter().flat_map(|t| words(t)).collect();
			let mut score = 0u32;
			let mut matched_terms = 0usize;
			for want in &wanted {
				let mut hit_here = false;
				if title_words.iter().any(|w| same_word(want, w)) {
					score += 40;
					hit_here = true;
				}
				if section_words.iter().any(|w| same_word(want, w)) {
					score += 24;
					hit_here = true;
				}
				if term_words.iter().any(|w| same_word(want, w)) {
					score += 18;
					hit_here = true;
				}
				if text_words.iter().any(|w| same_word(want, w)) {
					score += 8;
					hit_here = true;
				}
				if hit_here {
					matched_terms += 1;
				}
			}
			if matched_terms == 0 {
				continue;
			}
			if matched_terms == wanted.len() {
				score += 30;
			}
			// Prefer guide/concept pages over raw crate/package readmes on ties.
			if !entry.url.starts_with("/docs/crates/") && !entry.url.starts_with("/docs/packages/")
			{
				score += 6;
			}
			scored.push((score, entry));
		}
	}
	scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.url.cmp(&b.1.url)));

	let mut seen_pages = std::collections::HashSet::new();
	let mut hits = Vec::new();
	if let Some(bet) = best_bet_for(term) {
		let page = bet.url.split('#').next().unwrap_or(&bet.url).to_owned();
		seen_pages.insert(page);
		hits.push(bet);
	}
	for (_, entry) in scored {
		let page = entry.url.split('#').next().unwrap_or(&entry.url).to_owned();
		if !seen_pages.insert(page) {
			continue;
		}
		hits.push(SearchHit {
			title: entry.title.clone(),
			section: entry.section.clone(),
			url: entry.url.clone(),
			excerpt_html: build_excerpt(&entry.text, &wanted),
		});
	}
	hits
}

/// Build a short highlighted excerpt (~180 chars) centered around the first match.
fn build_excerpt(text: &str, wanted: &[String]) -> String {
	let lower = text.to_lowercase();
	let match_byte = wanted
		.iter()
		.filter_map(|w| lower.find(w.as_str()))
		.min()
		.unwrap_or(0);
	let start_byte = floor_char_boundary(text, match_byte.saturating_sub(48));
	let start = if start_byte > 0 {
		text[start_byte..]
			.find(char::is_whitespace)
			.map_or(start_byte, |off| start_byte + off + 1)
	} else {
		0
	};
	let end_limit = floor_char_boundary(text, (start + 170).min(text.len()));
	let end = if end_limit < text.len() {
		text[start..end_limit]
			.rfind(char::is_whitespace)
			.map_or(end_limit, |off| start + off)
	} else {
		text.len()
	};
	let slice = text[start..end].trim();
	let prefix = if start > 0 { "\u{2026}" } else { "" };
	let suffix = if end < text.len() { "\u{2026}" } else { "" };
	let highlighted = highlight_words(slice, wanted);
	format!("{prefix}{highlighted}{suffix}")
}

fn floor_char_boundary(s: &str, mut index: usize) -> usize {
	if index >= s.len() {
		return s.len();
	}
	while index > 0 && !s.is_char_boundary(index) {
		index -= 1;
	}
	index
}

fn highlight_words(text: &str, wanted: &[String]) -> String {
	let mut out = String::with_capacity(text.len() + 32);
	let mut word_buf = String::new();
	let flush = |buf: &mut String, out: &mut String| {
		if buf.is_empty() {
			return;
		}
		let lower = buf.to_lowercase();
		let escaped = escape_html(buf);
		if wanted.iter().any(|w| same_word(w, &lower)) {
			out.push_str("<mark>");
			out.push_str(&escaped);
			out.push_str("</mark>");
		} else {
			out.push_str(&escaped);
		}
		buf.clear();
	};
	for ch in text.chars() {
		if ch.is_alphanumeric() {
			word_buf.push(ch);
		} else {
			flush(&mut word_buf, &mut out);
			match ch {
				'&' => out.push_str("&amp;"),
				'<' => out.push_str("&lt;"),
				'>' => out.push_str("&gt;"),
				'"' => out.push_str("&quot;"),
				_ => out.push(ch),
			}
		}
	}
	flush(&mut word_buf, &mut out);
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn best_bets_and_ranking_work() {
		let bet = best_bet_for("undo").expect("undo best bet");
		assert_eq!(bet.url, "/docs/extensions#history");
		let tiptap = best_bet_for("vs tiptap").expect("tiptap best bet");
		assert_eq!(tiptap.url, "/docs/extensions/parity");
		let entries = vec![
			SearchIndexEntry {
				title: "Collaboration".into(),
				section: Some("Sync".into()),
				url: "/docs/guides/collaboration#sync".into(),
				text: "Merge edits in any order with CRDT peers.".into(),
				terms: vec!["canvist_crdt".into()],
			},
			SearchIndexEntry {
				title: "Theming".into(),
				section: None,
				url: "/docs/guides/theming".into(),
				text: "Customize colors and font families.".into(),
				terms: vec![],
			},
		];
		let results = search_entries("theming colors", &entries);
		assert_eq!(results.len(), 1);
		assert_eq!(results[0].url, "/docs/guides/theming");
		assert!(results[0].excerpt_html.contains("<mark>colors</mark>"));
	}
}
