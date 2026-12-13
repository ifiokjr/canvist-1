//! SSR renderer for `/playground`: example picker, 51 switchable extensions
//! from `canvist_headless`, code panel, and output/peers/export/console panels.

use leptoskit_web::html::*;

use crate::data::playground::DEFAULT_EXAMPLE;
use crate::data::playground::EXAMPLES;
use crate::data::playground::EXTENSION_COUNT;
use crate::data::playground::ExtensionEntry;
use crate::data::playground::SWITCH_NOTE;
use crate::data::playground::example_by_id;
use crate::ssr::assets::BrandAssets;
use crate::ssr::assets::CSS_CODE_HIGHLIGHT;
use crate::ssr::assets::CSS_PLAYGROUND;
use crate::ssr::assets::CSS_SANDBOX;
use crate::ssr::docs::highlight_code_block;
use crate::ssr::layout::PageMeta;
use crate::ssr::layout::render_base_page;

/// Renders `/playground`.
pub fn render_playground_page(
	starter_kit: &[ExtensionEntry],
	extras: &[ExtensionEntry],
	origin: &str,
	brand: &BrandAssets,
) -> String {
	let default_example = example_by_id(DEFAULT_EXAMPLE);
	let highlighted_code = highlight_code_block(default_example.code_lang, default_example.code);

	let mut examples_fs = fieldset()
		.class("pg-examples")
		.child(legend().class("visually-hidden").text("Example"));
	for ex in EXAMPLES {
		let summary = ex.summary.replace("{count}", &EXTENSION_COUNT.to_string());
		examples_fs = examples_fs.child(
			label()
				.class("pg-example")
				.child(
					input()
						.attr("type", "radio")
						.attr("name", "example")
						.attr("value", ex.id)
						.bool_attr("checked", ex.id == DEFAULT_EXAMPLE),
				)
				.child(span().class("pg-example__title").text(ex.title))
				.child(span().class("pg-example__summary").text(summary)),
		);
	}

	let render_group = |id: &str, title_text: &str, note_html: &str, list: &[ExtensionEntry]| {
		let mut ul_el = ul();
		for ext in list {
			let cmds = if ext.commands.is_empty() {
				"no commands".to_owned()
			} else {
				ext.commands.join("\u{00a0}· ")
			};
			let desc_id = format!("pg-extension-{}", ext.name);
			ul_el = ul_el.child(
				li().class("pg-extension")
					.child(
						label()
							.child(
								input()
									.attr("type", "checkbox")
									.class("check")
									.attr("name", "extension")
									.attr("value", ext.name)
									.attr("aria-describedby", &desc_id)
									.bool_attr("disabled", true),
							)
							.child(span().class("pg-extension__name").text(ext.name)),
					)
					.child(
						span()
							.class("pg-extension__commands")
							.id(&desc_id)
							.text(cmds),
					),
			);
		}
		fieldset()
			.class("pg-extensions__group")
			.attr("data-group", id)
			.child(
				legend()
					.text(format!("{title_text} "))
					.child(span().raw_html(RawHtml::trusted(note_html))),
			)
			.child(ul_el)
	};

	let pg_work = div()
		.class("pg-work")
		.child(a().class("pg-skip").attr("href", "#pg-code-title").text("Skip to the code"))
		.child(
			a().class("pg-skip")
				.attr("href", "#pg-output-title")
				.text("Skip to the output"),
		)
		.child(
			nav()
				.class("pg-jump")
				.attr("aria-label", "Jump to panel")
				.child(span().class("pg-jump__label").attr("aria-hidden", "true").text("Jump to"))
				.child(
					a().class("pill-link")
						.attr("href", "#pg-code-title")
						.text("Code")
						.raw_html(RawHtml::trusted(
							"<svg viewBox=\"0 0 12 12\" width=\"12\" height=\"12\" aria-hidden=\"true\"><path d=\"M6 2v7.5M2.75 6.5 6 9.75 9.25 6.5\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" /></svg>",
						)),
				)
				.child(
					a().class("pill-link")
						.attr("href", "#pg-output-title")
						.text("Output")
						.raw_html(RawHtml::trusted(
							"<svg viewBox=\"0 0 12 12\" width=\"12\" height=\"12\" aria-hidden=\"true\"><path d=\"M6 2v7.5M2.75 6.5 6 9.75 9.25 6.5\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" /></svg>",
						)),
				),
		)
		.child(
			section()
				.class("pg-panel pg-extensions")
				.attr("data-extensions", "")
				.attr("data-open", "")
				.attr("aria-labelledby", "pg-extensions-title")
				.child(
					div()
						.class("pg-panel__head pg-extensions__head")
						.child(
							h2().id("pg-extensions-title")
								.class("pg-panel__title")
								.text("Extensions"),
						)
						.child(span().class("pg-extensions__count").attr("data-extensions-count", ""))
						.child(
							button()
								.attr("type", "button")
								.class("pg-extensions__toggle")
								.attr("aria-expanded", "true")
								.attr("aria-controls", "pg-extensions-body")
								.attr("data-extensions-toggle", "")
								.child(span().class("visually-hidden").text("Toggle extensions")),
						),
				)
				.child(
					div()
						.class("pg-extensions__body")
						.id("pg-extensions-body")
						.attr("data-extensions-body", "")
						.child(
							p().class("pg-extensions__note")
								.attr("data-extensions-note", "")
								.text(SWITCH_NOTE),
						)
						.child(render_group(
							"starter-kit",
							"StarterKit",
							"What <code>createEditor</code> loads when you pass no list.",
							starter_kit,
						))
						.child(render_group(
							"extras",
							"Beyond the StarterKit",
							"In <code>@canvist/headless/full</code>.",
							extras,
						)),
				),
		)
		.child(script().raw_html(RawHtml::trusted(
			r#"if(!matchMedia("(min-width: 64.0625rem)").matches){const p=document.currentScript.previousElementSibling;p.removeAttribute("data-open");const b=p.querySelector("[data-extensions-body]");const t=p.querySelector("[data-extensions-toggle]");if(b)b.hidden=true;if(t)t.setAttribute("aria-expanded","false");}"#,
		)))
		.child(
			section()
				.class("pg-panel pg-code")
				.attr("aria-labelledby", "pg-code-title")
				.child(
					div()
						.class("pg-panel__head")
						.child(
							h2().id("pg-code-title")
								.class("pg-panel__title")
								.attr("tabindex", "-1")
								.text("Code"),
						)
						.child(
							div()
								.class("pg-files")
								.attr("role", "tablist")
								.attr("aria-label", "Files")
								.attr("data-files", "")
								.child(
									button()
										.attr("type", "button")
										.id("pg-file-source")
										.attr("role", "tab")
										.attr("aria-controls", "pg-file-source-panel")
										.attr("aria-selected", "true")
										.attr("tabindex", "0")
										.attr("data-file", "source")
										.text(default_example.code_label),
								)
								.child(
									button()
										.attr("type", "button")
										.id("pg-file-markdown")
										.attr("role", "tab")
										.attr("aria-controls", "pg-file-markdown-panel")
										.attr("aria-selected", "false")
										.attr("tabindex", "-1")
										.attr("data-file", "markdown")
										.text("document.md"),
								),
						),
				)
				.child(
					div()
						.class("pg-code__editors")
						.attr("data-editors", "")
						.attr("data-ssr-example", default_example.id)
						.child(
							div()
								.id("pg-file-source-panel")
								.attr("role", "tabpanel")
								.attr("aria-labelledby", "pg-file-source")
								.attr("data-file-panel", "source")
								.child(
									div()
										.class("pg-code__static")
										.attr("tabindex", "0")
										.attr("role", "textbox")
										.attr("aria-multiline", "true")
										.attr("aria-label", format!("{}, source", default_example.code_label))
										.attr("aria-describedby", "pg-code-hint")
										.raw_html(RawHtml::trusted(highlighted_code)),
								),
						)
						.child(
							div()
								.id("pg-file-markdown-panel")
								.attr("role", "tabpanel")
								.attr("aria-labelledby", "pg-file-markdown")
								.attr("hidden", "")
								.attr("data-file-panel", "markdown")
								.child(
									textarea()
										.class("pg-md-editor")
										.attr("aria-label", "document.md, editable Markdown input")
										.attr("aria-describedby", "pg-code-hint")
										.attr("spellcheck", "false")
										.attr("data-md-input", "")
										.text(default_example.markdown),
								),
						),
				)
				.child(
					div()
						.class("pg-code__bar")
						.child(
							button()
								.class("pg-run")
								.attr("type", "button")
								.attr("data-run", "")
								.text("Run"),
						)
						.child(
							span()
								.class("pg-code__hint")
								.id("pg-code-hint")
								.raw_html(RawHtml::trusted(
									"<kbd>Ctrl</kbd> or <kbd>Cmd</kbd> + <kbd>Enter</kbd> runs it, or edit the canvas directly. <kbd>Esc</kbd> then <kbd>Tab</kbd> leaves the code.",
								)),
						)
						.child(
							p().class("pg-status")
								.attr("role", "status")
								.attr("data-status", "")
								.text("Loading canvist…"),
						),
				),
		)
		.child(
			section()
				.class("pg-panel pg-output")
				.attr("aria-labelledby", "pg-output-title")
				.child(
					div()
						.class("pg-panel__head")
						.child(
							h2().id("pg-output-title")
								.class("pg-panel__title")
								.attr("tabindex", "-1")
								.text("Output"),
						)
						.child(p().class("pg-ports").attr("data-ports", "")),
				)
				.child(
					div()
						.class("pg-peers")
						.attr("data-peers-section", "")
						.child(
							div()
								.class("pg-subhead")
								.child(h3().text("Browser"))
								.child(
									button()
										.class("pg-small-button")
										.attr("type", "button")
										.attr("data-add-peer", "")
										.text("Add a peer"),
								),
						)
						.child(div().class("pg-peers__grid").attr("data-peers", "")),
				)
				.child(
					div()
						.class("pg-server-doc")
						.attr("data-server-doc-section", "")
						.attr("hidden", "")
						.child(div().class("pg-subhead").child(h3().text("The document’s output")))
						.child(div().attr("data-server-doc", "")),
				)
				.child(
					div()
						.class("pg-console")
						.child(
							div()
								.class("pg-subhead")
								.child(h3().text("Console"))
								.child(
									button()
										.class("pg-small-button")
										.attr("type", "button")
										.attr("data-clear", "")
										.text("Clear"),
								),
						)
						.child(div().attr("data-console", "")),
				),
		);

	let deck = div()
		.class("deck pg")
		.attr("data-playground", "")
		.attr("data-state", "loading")
		.attr("data-default-example", DEFAULT_EXAMPLE)
		.child(
			section()
				.class("pg-head chip split")
				.attr("data-chip", "1")
				.attr("aria-labelledby", "pg-title")
				.child(
					div()
						.class("pg-head__text")
						.child(
							h1().id("pg-title")
								.class("pg-head__title page-title")
								.text("Playground"),
						)
						.child(p().class("pg-head__lede").raw_html(RawHtml::trusted(
							"canvist, every extension and live CRDT peers, running natively in \
							 WebAssembly in this tab. Toggle extensions or edit the document and \
							 it&nbsp;updates live.",
						))),
				)
				.child(examples_fs),
		)
		.child(pg_work)
		.child(
			HtmlElement::new("lk-island")
				.attr("data-lk-island", "Playground")
				.attr("data-lk-props", "{}")
				.attr("hidden", ""),
		);

	let description = format!(
		"Try canvist in your browser: switch any of its {EXTENSION_COUNT} extensions on and off, \
		 edit live documents on canvas, and sync CRDT peers in the same tab."
	);
	let page_css = format!("{CSS_PLAYGROUND}\n{CSS_SANDBOX}\n{CSS_CODE_HIGHLIGHT}");
	let mut meta = PageMeta::new("Playground", &description, "/playground", origin);
	meta.preload_mono = true;
	meta.page_css = &page_css;
	render_base_page(&meta, brand, HtmlNode::from(deck))
}
