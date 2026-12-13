//! SSR renderer for the landing page (`/`):
//! `Hero` (+ `VideoSlot`), `EveryPixel`, `Everywhere`, `Together`, `FreeForever`, `Cta`.

use leptoskit_web::html::*;

use crate::data::platforms::PLATFORMS;
use crate::data::platforms::PlatformStatus;
use crate::data::services::SERVICES;
use crate::data::services::ServiceStatus;
use crate::ssr::assets::BrandAssets;
use crate::ssr::assets::CSS_LANDING;
use crate::ssr::assets::GITHUB_URL;
use crate::ssr::layout::PageMeta;
use crate::ssr::layout::render_base_page;
use crate::ssr::pixel_render::PixelDocument;

/// Pre-computed data passed into [`render_landing_page`].
pub struct LandingData<'a> {
	pub keystroke_today: &'a str,
	pub pixel: &'a PixelDocument,
	pub wasm_note: &'a str,
}

/// Renders the `/` landing page.
pub fn render_landing_page(data: &LandingData<'_>, origin: &str, brand: &BrandAssets) -> String {
	let mut meta = PageMeta::new(
		"canvist",
		"canvist is an open-source rich-text editor that paints every pixel itself. One Rust core \
		 renders to a canvas on the web, desktop, iOS, Android, Flutter, React Native and Lynx, \
		 with real-time collaboration on its own CRDT.",
		"/",
		origin,
	);
	meta.page_css = CSS_LANDING;

	let deck = div()
		.class("deck")
		.child(render_hero())
		.child(render_every_pixel(data))
		.child(render_everywhere())
		.child(render_together())
		.child(render_free_forever())
		.child(render_cta(brand))
		.child(
			HtmlElement::new("lk-island")
				.attr("data-lk-island", "PixelDemo")
				.attr("data-lk-props", "{}")
				.attr("hidden", ""),
		)
		.child(
			HtmlElement::new("lk-island")
				.attr("data-lk-island", "Everywhere")
				.attr("data-lk-props", "{}")
				.attr("hidden", ""),
		)
		.child(
			HtmlElement::new("lk-island")
				.attr("data-lk-island", "Together")
				.attr("data-lk-props", "{}")
				.attr("hidden", ""),
		);

	render_base_page(&meta, brand, HtmlNode::from(deck))
}

fn render_hero() -> HtmlElement {
	const SWATCHES: [u8; 5] = [7, 4, 3, 2, 1];
	let mut fan = div().class("fan").attr("aria-hidden", "true");
	for (index, chip) in SWATCHES.iter().enumerate() {
		fan = fan.child(span().attr(
			"style",
			format!("--i: {index}; --fan-bg: var(--chip-{chip});"),
		));
	}

	section()
		.class("chip hero")
		.attr("data-chip", "0")
		.id("top")
		.attr("aria-labelledby", "hero-title")
		.child(
			div()
				.class("chip-inner hero__grid")
				.child(
					div().class("hero__stage").child(
						div().class("hero__lockup").raw_html(RawHtml::trusted(
							r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240.1 64" role="img" aria-label="canvist"><defs><clipPath id="hero-stem-clip"><rect x="223" y="0" width="16" height="50.5"></rect></clipPath><clipPath id="hero-drip-clip"><rect x="223" y="49.5" width="16" height="14.5"></rect></clipPath></defs><use href="#canvist-words"></use><rect class="logo-cover" x="-2.93" y="0" width="223.05" height="64"></rect><g class="hero-caret"><g class="hero-caret__pieces"><use href="#canvist-caret" clip-path="url(#hero-stem-clip)"></use><g class="hero-caret__drip"><use href="#canvist-caret" clip-path="url(#hero-drip-clip)"></use></g></g><use class="hero-caret__full" href="#canvist-caret"></use></g></svg>"##,
						)),
					),
				)
				.child(
					div()
						.class("hero__copy")
						.child(
							h1()
								.id("hero-title")
								.class("hero__title")
								.raw_html(RawHtml::trusted(
									"The <span class=\"nowrap\">rich-text</span> editor that paints every pixel itself.",
								)),
						)
						.child(
							p().class("hero__lede chip-muted")
								.raw_html(RawHtml::trusted(
									"One Rust core lays out and paints your text on a canvas: on the web, desktop and mobile, and in Flutter, <span class=\"nowrap\">React Native</span> and Lynx.",
								)),
						)
						.child(
							div()
								.class("hero__actions")
								.child(
									a().class("btn")
										.attr("href", "/docs/quick-start")
										.attr("data-capture", "hero: start building")
										.text("Start building"),
								)
								.child(
									a().class("btn btn--ghost")
										.attr("href", GITHUB_URL)
										.attr("data-capture", "hero: read the source")
										.text("Read the source"),
								),
						),
				)
				.child(div().class("hero__film").child(fan).child(render_video_slot())),
		)
}

fn render_video_slot() -> HtmlElement {
	figure()
		.class("film")
		.attr("data-video-slot", "")
		.attr("aria-labelledby", "film-caption")
		.child(
			div()
				.class("film__frame")
				.raw_html(RawHtml::trusted(
					r#"<picture><source media="(prefers-color-scheme: dark)" srcset="/assets/film-still-dark.png" type="image/png" data-scheme="dark" /><img src="/assets/film-still.png" width="1297" height="730" alt="canvist painting Markdown shortcuts: typed Markdown snaps into a heading, a list, a quote, a task and a code block." loading="eager" fetchpriority="high" decoding="async" /></picture>"#,
				))
				.child(script().raw_html(RawHtml::trusted(
					r#"(()=>{const p=()=>{const t=document.documentElement.dataset.theme;const m=t==="dark"?"all":t==="light"?"not all":"(prefers-color-scheme: dark)";for(const s of document.querySelectorAll("[data-video-slot] source[data-scheme=dark]"))s.media=m;};p();document.addEventListener("canvist:theme",p);const toggles=document.querySelectorAll("[data-theme-toggle]");let w=false;const warm=()=>{if(w)return;w=true;for(const s of document.querySelectorAll("[data-video-slot] source[data-scheme=dark]")){const img=s.parentElement?.querySelector("img");if(!img)continue;const o=new Image();o.src=matchMedia(s.media).matches?img.src:s.srcset;}};for(const t of toggles){t.addEventListener("pointerenter",warm,{once:true});t.addEventListener("focus",warm,{once:true});}})();"#,
				))),
		)
		.child(
			figcaption()
				.child(
					span()
						.id("film-caption")
						.text("Markdown shortcuts")
						.child(span().class("film__by").text(", painted by canvist")),
				)
				.child(
					a().class("film__link")
						.attr("href", "/playground")
						.attr("data-capture", "hero: try it live")
						.text("Try it live")
						.child(span().class("visually-hidden").text(" in the playground"))
						.raw_html(RawHtml::trusted(
							"<svg viewBox=\"0 0 12 12\" aria-hidden=\"true\" width=\"12\" height=\"12\"><path d=\"M2 6h7.5M6.5 2.5 10 6l-3.5 3.5\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"></path></svg>",
						)),
				),
		)
}

fn render_every_pixel(data: &LandingData<'_>) -> HtmlElement {
	let keystroke_nbsp = data.keystroke_today.replace(' ', "\u{00a0}");
	section()
		.class("beat pixel")
		.id("every-pixel")
		.attr("aria-labelledby", "pixel-title")
		.child(
			div()
				.class("chip-inner split split--late pixel__grid")
				.child(
					div()
						.class("pixel__copy beat-copy")
						.child(
							h2().id("pixel-title")
								.class("section-title")
								.text("Type into the real engine."),
						)
						.child(p().class("lede beat-muted").text(
							"This is canvist running in your browser. No contenteditable: every \
							 letter you type is laid out and painted by canvist itself.",
						))
						.child(
							p().class("pixel__proof")
								.child(
									a().attr(
										"href",
										"/docs/guides/performance#performance-budgets",
									)
									.child(span().class("pixel__number").text(keystroke_nbsp))
									.text(" ")
									.child(
										span().class("pixel__claim").raw_html(RawHtml::trusted(
											"for the core to apply a keystroke in a <span \
											 class=\"nowrap\">100,000-block</span> document.",
										)),
									),
								)
								.child(
									span().class("pixel__note").text(
										"Painting it takes one frame, timed under the editor.",
									),
								),
						),
				)
				.child(
					div()
						.class("sheet")
						.attr("data-pixel-demo", "")
						.attr("data-state", "idle")
						.child(style().raw_html(RawHtml::trusted(data.pixel.css.clone())))
						.child(
							div()
								.class("sheet__paper")
								.attr(
									"style",
									format!(
										"--pixel-page: light-dark({}, {})",
										data.pixel.page_light, data.pixel.page_dark
									),
								)
								.child(
									div()
										.class("sheet__editor")
										.id("pixel-editor")
										.attr("data-pixel-editor", "")
										.raw_html(RawHtml::trusted(data.pixel.html.clone())),
								),
						)
						.child(
							div()
								.class("sheet__foot")
								.child(
									div()
										.class("sheet__load")
										.child(
											button()
												.class("btn sheet__start")
												.attr("type", "button")
												.attr("data-pixel-start", "")
												.child(
													span()
														.class("sheet__start-words")
														.child(
															span()
																.class("sheet__start-sizer")
																.attr("aria-hidden", "true")
																.text("Loading the editor…"),
														)
														.child(
															span()
																.attr("data-pixel-start-label", "")
																.text("Load the editor"),
														),
												),
										)
										.child(
											p().class("code-label")
												.attr("role", "status")
												.attr("data-pixel-status", "")
												.text(data.wasm_note),
										),
								)
								.child(
									p().class("readout")
										.attr("data-pixel-readout", "")
										.child(
											span()
												.class("readout__pair")
												.child(
													span()
														.class(
															"readout__label readout__label--source",
														)
														.child(
															span()
																.class("readout__sizer")
																.attr("aria-hidden", "true")
																.text(
																	"Your keystroke to painted \
																	 frame",
																),
														)
														.child(
															span()
																.attr("data-pixel-source", "")
																.text("Keystroke to painted frame"),
														),
												)
												.child(
													span()
														.class("readout__value")
														.attr("data-pixel-last", "")
														.text("–"),
												),
										)
										.child(
											span()
												.class("readout__pair")
												.child(
													span().class("readout__label").text("median"),
												)
												.child(
													span()
														.class("readout__value")
														.attr("data-pixel-p50", "")
														.text("–"),
												),
										),
								),
						),
				),
		)
}

fn render_everywhere() -> HtmlElement {
	let mut hosts = div()
		.class("hosts")
		.attr("role", "tablist")
		.attr("aria-label", "Platforms");
	for (index, platform) in PLATFORMS.iter().enumerate() {
		let is_phone = matches!(platform.id, "ios" | "android" | "react-native" | "lynx");
		let is_live = platform.status == PlatformStatus::Live;
		let sr = if is_live {
			", runs today"
		} else {
			", in preview"
		};
		hosts = hosts.child(
			button()
				.attr("type", "button")
				.attr("role", "tab")
				.id(format!("host-tab-{}", platform.id))
				.attr("aria-controls", "host-stage")
				.attr("aria-selected", if index == 0 { "true" } else { "false" })
				.attr("tabindex", if index == 0 { "0" } else { "-1" })
				.attr("data-host", platform.id)
				.attr("data-host-name", platform.name)
				.bool_attr("data-phone", is_phone)
				.bool_attr("data-live", is_live)
				.text(platform.name)
				.child(span().class("visually-hidden").text(sr)),
		);
	}

	let first = &PLATFORMS[0];
	section()
		.class("chip everywhere")
		.attr("data-chip", "2")
		.id("everywhere")
		.attr("aria-labelledby", "everywhere-title")
		.attr("data-settle", "")
		.child(
			div()
				.class("chip-inner split split--late everywhere__grid")
				.attr("data-everywhere", "")
				.child(
					div()
						.class("everywhere__copy beat-copy")
						.child(
							h2().id("everywhere-title")
								.class("section-title")
								.text("One core. Every platform."),
						)
						.child(p().class("lede chip-muted").text(
							"Each host only gives canvist a surface to paint on and a way to read \
							 keys, so the same document looks the same everywhere.",
						))
						.child(hosts)
						.child(
							p().class("everywhere__note chip-muted")
								.child(
									span()
										.class("legend")
										.attr("aria-hidden", "true")
										.child(span().class("dot dot--live"))
										.text(" runs today"),
								)
								.child(
									span()
										.class("legend")
										.attr("aria-hidden", "true")
										.child(span().class("dot dot--preview"))
										.text(" in preview"),
								)
								.child(
									a().attr("href", "/docs/quick-start#whats-available-today")
										.text("See what’s available on each platform"),
								),
						)
						.child(
							button()
								.attr("type", "button")
								.class("tour-toggle")
								.attr("data-tour-toggle", "")
								.attr("data-running", "")
								.raw_html(RawHtml::trusted(
									"<svg viewBox=\"0 0 12 12\" aria-hidden=\"true\" width=\"12\" \
									 height=\"12\" data-tour-icon=\"pause\"><path d=\"M3.5 \
									 2.5v7M8.5 2.5v7\" stroke=\"currentColor\" stroke-width=\"2\" \
									 stroke-linecap=\"round\"></path></svg><svg viewBox=\"0 0 12 \
									 12\" aria-hidden=\"true\" width=\"12\" height=\"12\" \
									 data-tour-icon=\"play\"><path d=\"M3.5 2.2v7.6L9.8 6Z\" \
									 fill=\"currentColor\"></path></svg>",
								))
								.child(
									span()
										.class("tour-toggle__label")
										.child(
											span()
												.class("tour-toggle__sizer")
												.attr("aria-hidden", "true")
												.text("Pause the tour"),
										)
										.child(
											span()
												.attr("data-tour-label", "")
												.text("Pause the tour"),
										),
								),
						),
				)
				.child(
					div().class("stage").child(
						div()
							.class("device")
							.id("host-stage")
							.attr("role", "tabpanel")
							.attr("aria-labelledby", format!("host-tab-{}", first.id))
							.attr("data-device", first.id)
							.child(
								div()
									.class("device__bar")
									.attr("aria-hidden", "true")
									.child(HtmlElement::new("i"))
									.child(HtmlElement::new("i"))
									.child(HtmlElement::new("i")),
							)
							.child(
								p().class("visually-hidden")
									.attr("data-device-label", "")
									.text(format!(
										"The same note, painted by canvist on {}.",
										first.name
									)),
							)
							.child(
								div()
									.class("device__screen")
									.attr("aria-hidden", "true")
									.child(
										article()
											.class("doc")
											.child(p().class("doc__title").text("Field notes"))
											.child(p().class("doc__body").raw_html(
												RawHtml::trusted(
													"The caret is still <strong>wet</strong>. One \
													 Rust core painted every glyph here.",
												),
											))
											.child(
												ul().child(
													li().attr("data-done", "").text("Measure"),
												)
												.child(li().attr("data-done", "").text("Lay out"))
												.child(li().text("Paint")),
											)
											.child(
												p().class("doc__quote")
													.text("Same file, same pixels."),
											)
											.child(
												p().class("doc__more").text(
													"Started on the train, finished at a desk.",
												),
											)
											.child(
												div()
													.class("doc__bar")
													.child(HtmlElement::new("b").text("B"))
													.child(span().text("H"))
													.child(span().class("doc__list"))
													.child(span().class("doc__task")),
											),
									),
							),
					),
				),
		)
}

fn render_together() -> HtmlElement {
	section()
		.class("beat together")
		.id("together")
		.attr("aria-labelledby", "together-title")
		.child(
			div()
				.class("chip-inner split split--rev split--late together__grid")
				.child(
					div()
						.class("together__copy beat-copy")
						.child(
							h2().id("together-title")
								.class("section-title")
								.text("Write together."),
						)
						.child(p().class("lede beat-muted").text(
							"Every editor is a CRDT peer, so edits merge in any order. Everyone’s \
							 caret stays exactly where they left it, even while others type in \
							 front of it.",
						)),
				)
				.child(
					figure()
						.class("room")
						.attr("data-together", "")
						.child(
							HtmlElement::new("canvas")
								.class("room__canvas")
								.attr("data-together-canvas", "")
								.attr("role", "img")
								.attr(
									"aria-label",
									"Four carets, Ada, Kofi, Mei and you, type into the same \
									 sentence at once. Each insertion shifts the carets after it, \
									 and the sentence ends up as: Meet me at the big blue canvas \
									 tonight.",
								),
						)
						.child(
							figcaption()
								.class("room__caption")
								.child(
									div()
										.class("room__status")
										.child(
											span()
												.class("room__log")
												.child(
													span()
														.attr("data-together-log", "")
														.text("4 people in this document"),
												)
												.child(
													span()
														.class("room__sizer")
														.attr("aria-hidden", "true")
														.text(
															"All four edits merged. Same text for \
															 everyone.",
														),
												),
										)
										.child(
											button()
												.class("room__replay")
												.attr("type", "button")
												.attr("aria-disabled", "true")
												.attr("data-playing", "")
												.attr("data-together-replay", "")
												.child(
													span()
														.class("room__replay-words")
														.child(
															span()
																.class("room__replay-sizer")
																.attr("aria-hidden", "true")
																.text("Replaying…"),
														)
														.child(
															span()
																.attr(
																	"data-together-replay-label",
																	"",
																)
																.text("Replay"),
														),
												),
										),
								)
								.child(span().class("room__note").raw_html(RawHtml::trusted(
									"Simulated here with canvist’s own CRDT, which ships in the \
									 <a href=\"/docs/guides/collaboration#\
									 which-release-has-native-sync\">next release<span \
									 class=\"visually-hidden\"> of canvist with native \
									 sync</span></a>. <a \
									 href=\"/docs/guides/collaboration#run-a-sync-server\">Run a \
									 sync server yourself</a>, or join canvist Sync’s <a \
									 href=\"/services/sync\">early access<span \
									 class=\"visually-hidden\"> to canvist Sync</span></a>.",
								))),
						),
				),
		)
}

fn render_free_forever() -> HtmlElement {
	let mut list = ul().class("services");
	for service in SERVICES {
		let data_status = match service.status {
			ServiceStatus::Next => "planned",
			ServiceStatus::Building => "building",
		};
		list = list.child(
			li().child(
				a().class("card-link")
					.attr("href", format!("/services/{}", service.id))
					.child(
						span()
							.class("services__head")
							.child(span().class("services__name").text(service.name))
							.raw_html(RawHtml::trusted(
								"<svg class=\"services__arrow\" viewBox=\"0 0 20 20\" \
								 width=\"20\" height=\"20\" aria-hidden=\"true\"><path d=\"M4 \
								 10h11m-4.5-4.5L15 10l-4.5 4.5\" fill=\"none\" \
								 stroke=\"currentColor\" stroke-width=\"2\" \
								 stroke-linecap=\"round\" stroke-linejoin=\"round\" /></svg>",
							)),
					)
					.child(
						span().class("services__status").child(
							span()
								.class("status")
								.attr("data-status", data_status)
								.child(span().class("visually-hidden").text("Status:"))
								.text(service.status_text),
						),
					)
					.child(
						span()
							.class("services__line chip-muted")
							.text(service.tagline),
					),
			),
		);
	}

	section()
		.class("chip free")
		.attr("data-chip", "6")
		.id("free")
		.attr("aria-labelledby", "free-title")
		.attr("data-settle", "")
		.child(
			div()
				.class("chip-inner free__inner")
				.child(
					div()
						.class("free__copy split split--late")
						.child(h2().id("free-title").class("section-title").raw_html(
							RawHtml::trusted(
								"<span class=\"free__lead\">Free forever.</span> Pay only to run \
								 the servers.",
							),
						))
						.child(p().class("lede chip-muted").text(
							"The editor, its server and every binding are public domain. canvist \
							 Cloud runs the servers for you, or you can build that server from \
							 its public source and Dockerfile and run it yourself.",
						)),
				)
				.child(list)
				.child(
					p().class("free__pricing")
						.child(
							a().attr("href", "/pricing")
								.attr("data-capture", "free: see pricing")
								.text("See preview pricing"),
						)
						.child(
							span()
								.class("chip-muted")
								.text("Hobby is free up to 1,000 monthly active documents."),
						),
				),
		)
}

fn render_cta(brand: &BrandAssets) -> HtmlElement {
	section()
		.class("chip cta")
		.attr("data-chip", "4")
		.id("start")
		.attr("aria-labelledby", "start-title")
		.attr("data-settle", "")
		.child(
			div()
				.class("chip-inner cta__inner split split--late")
				.child(
					div()
						.class("cta__mark")
						.attr("aria-hidden", "true")
						.raw_html(RawHtml::trusted(brand.mark_svg.clone())),
				)
				.child(
					div()
						.class("cta__copy")
						.child(
							h2().id("start-title")
								.class("cta__title")
								.text("Pick up the brush."),
						)
						.child(
							div()
								.class("cta__go")
								.child(
									div()
										.class("cta__actions")
										.child(
											a().class("btn cta__primary")
												.attr("href", "/docs/quick-start")
												.attr("data-capture", "cta: get started")
												.text("Start building"),
										)
										.child(
											a().class("btn btn--ghost")
												.attr("href", GITHUB_URL)
												.attr("data-capture", "cta: star on github")
												.text("Star on GitHub"),
										),
								)
								.child(
									div()
										.class("install")
										.child(
											span()
												.class("install__prompt")
												.attr("aria-hidden", "true")
												.text("$"),
										)
										.child(
											code()
												.class("install__cmd")
												.attr("data-install-cmd", "")
												.raw_html(RawHtml::trusted(
													"npm install <wbr />@canvist/web",
												)),
										)
										.child(
											button()
												.attr("type", "button")
												.class("install__copy")
												.attr("data-install-copy", "")
												.attr("data-copy-button", "")
												.attr("data-copy-target", "[data-install-cmd]")
												.attr("data-copy-status", "[data-install-status]")
												.attr("data-copy-copied", "Install command copied")
												.attr(
													"data-copy-selected",
													"Install command selected, ready to copy",
												)
												.child(
													span()
														.class("install__words")
														.child(
															span()
																.class("install__sizer")
																.attr("aria-hidden", "true")
																.text("Selected"),
														)
														.child(
															span()
																.attr("data-install-word", "")
																.attr("data-copy-word", "")
																.text("Copy"),
														),
												)
												.child(
													span()
														.class("visually-hidden")
														.text(" install command"),
												),
										)
										.child(
											span()
												.class("visually-hidden")
												.attr("role", "status")
												.attr("data-install-status", ""),
										),
								),
						),
				),
		)
}
