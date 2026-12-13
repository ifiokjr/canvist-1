//! 404 recovery page rendered on the server with nearest-route, alias, and
//! extension-section suggestions baked directly into the HTML response.

use leptoskit_web::html::*;

use crate::data::nearest_route::docs_slug_words;
use crate::data::nearest_route::is_external;
use crate::data::nearest_route::nearest_route;
use crate::ssr::SiteState;
use crate::ssr::assets::CSS_LOST;
use crate::ssr::layout::PageMeta;
use crate::ssr::layout::render_base_page;

/// Render the 404 page tailored to `missed_path` directly in SSR.
pub fn render_not_found(site: &SiteState, missed_path: &str) -> String {
	let in_docs = missed_path == "/docs" || missed_path.starts_with("/docs/");
	let guess = nearest_route(missed_path, &site.all_routes, &site.extension_anchors);
	let slug_words = docs_slug_words(missed_path);

	let mut search_href = "/docs?search".to_owned();
	if let Some(words) = &slug_words {
		search_href = format!("/docs?search={}", url_encode(words));
	}

	let mut chip = section()
		.class("lost__chip")
		.attr("aria-labelledby", "lost-title")
		.child(
			h1().id("lost-title")
				.class("page-title lost__title")
				.text("This swatch is missing from the deck."),
		)
		.child(p().class("lost__lede").text(
			"Nothing is painted here: the page you were after has moved, or never existed (error \
			 404).",
		));

	let mut actions = div().class("lost__actions");

	if let Some((target, title)) = guess {
		let away = is_external(&target);
		let suggestion_label = if target.starts_with("mailto:") {
			format!("Email {title}")
		} else {
			format!("Go to {title}")
		};

		chip = chip.child(
			p().class("lost__lede")
				.text("Did you mean ")
				.child(strong().text(&title))
				.text("?"),
		);

		let words = title.strip_prefix("the ").unwrap_or(&title);
		let broad = target == "/docs/extensions" && slug_words.is_some();
		if !away && target != "/" && !broad {
			search_href = format!("/docs?search={}", url_encode(words));
		}

		actions = actions.child(
			a().class("btn")
				.attr("href", &target)
				.text(suggestion_label),
		);
		if !away {
			actions = actions.child(
				a().class("btn btn--ghost")
					.attr("href", &search_href)
					.attr("data-lost-search", "")
					.text("Search the docs"),
			);
		}
		actions = actions.child(
			a().class("lost__browse")
				.attr("href", "/")
				.attr("data-lost-home", "")
				.text("Back to the start"),
		);
	} else if in_docs {
		actions = actions
			.child(
				a().class("btn")
					.attr("href", &search_href)
					.attr("data-lost-search", "")
					.text("Search the docs"),
			)
			.child(
				a().class("btn btn--ghost")
					.attr("href", "/docs/quick-start")
					.text("Pick your platform"),
			)
			.child(
				a().class("lost__browse")
					.attr("href", "/")
					.attr("data-lost-home", "")
					.text("Back to the start"),
			);
	} else {
		actions = actions
			.child(
				a().class("btn")
					.attr("href", "/")
					.attr("data-lost-home", "")
					.text("Back to the start"),
			)
			.child(
				a().class("btn btn--ghost")
					.attr("href", &search_href)
					.attr("data-lost-search", "")
					.text("Search the docs"),
			)
			.child(
				a().class("lost__browse")
					.attr("href", "/docs/quick-start")
					.text("Pick your platform"),
			);
	}

	chip = chip.child(actions);
	let body = div().class("deck lost").child(chip);

	let mut meta = PageMeta::new(
		"Not found",
		"This page doesn\u{2019}t exist.",
		"/404",
		&site.origin,
	);
	meta.robots = Some("noindex");
	meta.page_css = CSS_LOST;
	meta.needs_wasm = false;
	render_base_page(&meta, &site.brand, HtmlNode::from(body))
}

fn url_encode(input: &str) -> String {
	use std::fmt::Write as _;

	let mut out = String::with_capacity(input.len());
	for byte in input.bytes() {
		match byte {
			b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
				out.push(byte as char);
			}
			b' ' => out.push_str("%20"),
			_ => {
				let _ = write!(out, "%{byte:02X}");
			}
		}
	}
	out
}
