//! SSR renderer for `/docs` and `/docs/*` pages (`DocsLayout`, `DocsSidebar`,
//! `DocsSearch`, `DocsToc`, `DocsPager`).

use leptoskit_web::html::*;

use crate::ssr::assets::BrandAssets;
use crate::ssr::assets::CSS_CODE_HIGHLIGHT;
use crate::ssr::assets::CSS_DOCS;
use crate::ssr::assets::CSS_DOCS_LIVE;
use crate::ssr::assets::CSS_DOCS_SEARCH;
use crate::ssr::assets::CSS_SANDBOX;
use crate::ssr::docs::DocsHeading;
use crate::ssr::docs::RenderedDocPage;
use crate::ssr::docs::enhance::keep_compounds_in_text;
use crate::ssr::docs::enhance::split_after_lede;
use crate::ssr::docs::nav::DocsGroup;
use crate::ssr::docs::nav::DocsLink;
use crate::ssr::docs::nav::sidebar_group_of;
use crate::ssr::layout::PageMeta;
use crate::ssr::layout::preload_font;
use crate::ssr::layout::render_base_page;

/// Renders a complete HTML document for `page`.
pub fn render_docs_page(
	page: &RenderedDocPage,
	nav_groups: &[DocsGroup],
	origin: &str,
	brand: &BrandAssets,
) -> String {
	let section = sidebar_group_of(&page.link.group, &page.link.path);
	let (opening, body) = split_after_lede(&page.html);

	let mut page_css = format!("{CSS_DOCS}\n{CSS_DOCS_SEARCH}\n{CSS_CODE_HIGHLIGHT}");
	if page.has_live_samples {
		page_css.push('\n');
		page_css.push_str(CSS_DOCS_LIVE);
		page_css.push('\n');
		page_css.push_str(CSS_SANDBOX);
	}

	let mut extra_head = vec![HtmlNode::from(script().raw_html(RawHtml::trusted(
		"document.documentElement.classList.add(\"docs-js\");",
	)))];
	if page.preload_box {
		extra_head.push(HtmlNode::from(preload_font(
			"/assets/fonts/geist-mono-box.woff2",
		)));
	}
	if page.preload_symbols {
		extra_head.push(HtmlNode::from(preload_font(
			"/assets/fonts/geist-mono-symbols.woff2",
		)));
	}
	if !page.glyph_css.is_empty() {
		extra_head.push(HtmlNode::from(
			style().raw_html(RawHtml::trusted(page.glyph_css.clone())),
		));
	}

	let mut meta = PageMeta::new(
		&page.link.title,
		&page.description,
		&page.link.route,
		origin,
	);
	meta.preload_mono = true;
	meta.skip_target = "#content";
	meta.page_css = &page_css;
	meta.extra_head = extra_head;

	let mut main_col = div().class("docs-main").child(
		article()
			.class("docs-article")
			.id("content")
			.attr("tabindex", "-1")
			.child(HtmlNode::raw(RawHtml::trusted(opening.to_owned())))
			.child(render_toc(&page.headings, TocVariant::Inline))
			.child(HtmlNode::raw(RawHtml::trusted(body.to_owned()))),
	);

	if page.has_dark_pictures {
		main_col = main_col.child(script().raw_html(RawHtml::trusted(
			r##"(()=>{const p=()=>{const t=document.documentElement.dataset.theme;const m=t==="dark"?"all":t==="light"?"not all":"(prefers-color-scheme: dark)";for(const s of document.querySelectorAll("#content source[data-scheme=dark]"))s.media=m;};p();document.addEventListener("canvist:theme",p);})();"##,
		)));
	}

	main_col = main_col.child(render_pager(
		page.prev.as_ref(),
		page.next.as_ref(),
		&page.edit_url,
	));

	let content = div()
		.class("docs")
		.child(
			div().class("docs-bar").child(
				div()
					.class("docs-bar__inner")
					.child(
						button()
							.class("docs-menu")
							.attr("type", "button")
							.attr("aria-expanded", "false")
							.attr("aria-controls", "docs-drawer")
							.attr("data-docs-menu", "")
							.raw_html(RawHtml::trusted(
								"<svg class=\"docs-icon\" viewBox=\"0 0 20 20\" width=\"18\" \
								 height=\"18\" aria-hidden=\"true\"><path d=\"M3 5.5h14M3 10h14M3 \
								 14.5h9\" stroke=\"currentColor\" stroke-width=\"1.75\" \
								 stroke-linecap=\"round\"></path></svg>",
							))
							.child(span().class("docs-menu__label").text("Menu"))
							.child(span().class("docs-menu__section").text(section)),
					)
					.child(
						nav()
							.class("docs-crumbs")
							.attr("aria-label", "Breadcrumb")
							.child(
								ol().child(li().child(a().attr("href", "/docs").text("Docs")))
									.child(li().child(span().text(section))),
							),
					)
					.child(render_search()),
			),
		)
		.child(
			div()
				.class("docs-shell")
				.child(div().class("docs-sidebar").child(render_sidebar(
					nav_groups,
					&page.link.route,
					"side",
				)))
				.child(main_col)
				.child(render_toc(&page.headings, TocVariant::Aside)),
		)
		.child(render_drawer())
		.child(
			p().class("visually-hidden")
				.attr("role", "status")
				.attr("data-docs-announce", ""),
		)
		.child(
			HtmlElement::new("lk-island")
				.attr("data-lk-island", "DocsPage")
				.attr(
					"data-lk-props",
					if page.has_live_samples {
						r#"{"live":true}"#
					} else {
						r#"{"live":false}"#
					},
				)
				.attr("hidden", ""),
		);

	render_base_page(&meta, brand, HtmlNode::from(content))
}

struct SidebarSection {
	title: String,
	links: Vec<(String, String)>,
	fold: bool,
}

fn render_sidebar(groups: &[DocsGroup], current_route: &str, id_prefix: &str) -> HtmlElement {
	let mut sections: Vec<SidebarSection> = Vec::new();
	for group in groups {
		if group.title != "Get started" {
			let fold = group.title == "Rust crates" || group.title == "Packages";
			sections.push(SidebarSection {
				title: group.title.clone(),
				links: group
					.links
					.iter()
					.map(|l| (l.route.clone(), l.label.clone()))
					.collect(),
				fold,
			});
			continue;
		}
		let start: Vec<(String, String)> = group
			.links
			.iter()
			.filter(|l| sidebar_group_of(&l.group, &l.path) == "Get started")
			.map(|l| (l.route.clone(), l.label.clone()))
			.collect();
		let platforms: Vec<(String, String)> = group
			.links
			.iter()
			.filter(|l| sidebar_group_of(&l.group, &l.path) == "Platforms")
			.map(|l| (l.route.clone(), l.label.clone()))
			.collect();
		let servers: Vec<(String, String)> = group
			.links
			.iter()
			.filter(|l| sidebar_group_of(&l.group, &l.path) == "Servers")
			.map(|l| {
				let trimmed = l
					.label
					.strip_prefix("Server:")
					.map_or(l.label.as_str(), str::trim_start)
					.to_owned();
				(l.route.clone(), trimmed)
			})
			.collect();

		if !start.is_empty() {
			sections.push(SidebarSection {
				title: "Get started".to_owned(),
				links: start,
				fold: false,
			});
		}
		if !platforms.is_empty() {
			sections.push(SidebarSection {
				title: "Platforms".to_owned(),
				links: platforms,
				fold: false,
			});
		}
		if !servers.is_empty() {
			sections.push(SidebarSection {
				title: "Servers".to_owned(),
				links: servers,
				fold: false,
			});
		}
	}

	let mut nav_el = nav().class("docs-nav").attr("aria-label", "Docs");
	for (idx, section) in sections.iter().enumerate() {
		let group_id = format!("{id_prefix}-docs-group-{idx}");
		let is_open = !section.fold
			|| section
				.links
				.iter()
				.any(|(route, _)| route == current_route);

		let mut list = ul().attr("aria-labelledby", &group_id);
		for (route, label) in &section.links {
			let aria_current = (route == current_route).then_some("page");
			list = list.child(
				li().child(
					a().attr("href", route)
						.attr_opt("aria-current", aria_current)
						.text(label),
				),
			);
		}

		if section.fold {
			let count_str = section.links.len().to_string();
			nav_el = nav_el.child(
				details()
					.class("docs-nav__group docs-nav__fold")
					.bool_attr("open", is_open)
					.child(
						summary()
							.class("docs-nav__title")
							.id(&group_id)
							.text(&section.title)
							.child(
								span()
									.class("docs-nav__count")
									.text(count_str)
									.child(span().class("visually-hidden").text(" pages")),
							),
					)
					.child(list),
			);
		} else {
			nav_el = nav_el.child(
				div()
					.class("docs-nav__group")
					.child(
						p().class("docs-nav__title")
							.id(&group_id)
							.text(&section.title),
					)
					.child(list),
			);
		}
	}

	nav_el
}

fn render_search() -> HtmlNode {
	let trigger = button()
		.class("docs-search-open")
		.attr("type", "button")
		.attr("aria-haspopup", "dialog")
		.attr("aria-expanded", "false")
		.attr("aria-controls", "docs-search")
		.attr("aria-keyshortcuts", "Control+K Meta+K")
		.attr("data-docs-search-open", "")
		.raw_html(RawHtml::trusted(
			"<svg class=\"docs-icon\" viewBox=\"0 0 20 20\" width=\"18\" height=\"18\" \
			 aria-hidden=\"true\"><circle cx=\"8.5\" cy=\"8.5\" r=\"5.75\" fill=\"none\" \
			 stroke=\"currentColor\" stroke-width=\"1.75\"></circle><path d=\"m13 13 4.25 4.25\" \
			 stroke=\"currentColor\" stroke-width=\"1.75\" stroke-linecap=\"round\"></path></svg>",
		))
		.child(
			span()
				.class("docs-search-open__label")
				.text("Search")
				.child(span().class("docs-search-open__more").text(" docs")),
		)
		.child(
			kbd()
				.class("docs-search-open__kbd")
				.attr("aria-hidden", "true")
				.attr("data-docs-kbd", "")
				.text("Ctrl K"),
		);

	let dialog_el = HtmlElement::new("dialog")
		.id("docs-search")
		.class("docs-search")
		.attr("aria-labelledby", "docs-search-label")
		.child(
			div()
				.class("docs-search__panel")
				.child(
					div()
						.class("docs-search__field")
						.attr("role", "search")
						.child(
							label()
								.id("docs-search-label")
								.class("visually-hidden")
								.attr("for", "docs-search-input")
								.text("Search the docs"),
						)
						.raw_html(RawHtml::trusted(
							"<svg viewBox=\"0 0 20 20\" width=\"20\" height=\"20\" \
							 aria-hidden=\"true\"><circle cx=\"8.5\" cy=\"8.5\" r=\"5.75\" \
							 fill=\"none\" stroke=\"currentColor\" \
							 stroke-width=\"1.75\"></circle><path d=\"m13 13 4.25 4.25\" \
							 stroke=\"currentColor\" stroke-width=\"1.75\" \
							 stroke-linecap=\"round\"></path></svg>",
						))
						.child(
							input()
								.id("docs-search-input")
								.attr("type", "search")
								.attr("role", "combobox")
								.attr("aria-expanded", "false")
								.attr("aria-controls", "docs-search-results")
								.attr("aria-autocomplete", "list")
								.attr("autocomplete", "off")
								.attr("autocapitalize", "off")
								.attr("spellcheck", "false")
								.attr("enterkeyhint", "go")
								.attr("placeholder", "Search the docs"),
						)
						.child(
							button()
								.class("docs-search__clear")
								.attr("type", "button")
								.attr("hidden", "")
								.attr("data-docs-search-clear", "")
								.attr("aria-label", "Clear search")
								.raw_html(RawHtml::trusted(
									"<svg viewBox=\"0 0 20 20\" width=\"16\" height=\"16\" \
									 aria-hidden=\"true\"><path d=\"m6 6 8 8M14 6 6 14\" \
									 stroke=\"currentColor\" stroke-width=\"1.75\" \
									 stroke-linecap=\"round\"></path></svg>",
								)),
						)
						.child(
							button()
								.class("docs-search__close")
								.attr("type", "button")
								.attr("data-docs-search-close", "")
								.child(kbd().text("Esc"))
								.child(
									span()
										.class("docs-search__close-word")
										.attr("aria-hidden", "true")
										.text("Close"),
								)
								.child(span().class("visually-hidden").text("close search")),
						),
				)
				.child(
					div()
						.id("docs-search-results")
						.class("docs-search__results")
						.attr("role", "listbox")
						.attr("aria-label", "Search results")
						.attr("tabindex", "-1"),
				)
				.child(
					div()
						.class("docs-search__foot")
						.child(
							p().class("docs-search__status")
								.attr("role", "status")
								.attr("data-docs-search-status", "")
								.text("Search page titles, headings and text across the docs."),
						)
						.child(
							button()
								.class("docs-search__more")
								.attr("type", "button")
								.attr("hidden", "")
								.attr("data-docs-search-more", "")
								.text("Show all"),
						),
				)
				.child(
					p().class("docs-search__keys")
						.attr("aria-hidden", "true")
						.raw_html(RawHtml::trusted(
							"<span><kbd><svg viewBox=\"0 0 12 12\" width=\"10\" \
							 height=\"10\"><path d=\"M6 10V2M2.5 5.5 6 2l3.5 3.5\" fill=\"none\" \
							 stroke=\"currentColor\" stroke-width=\"1.6\" \
							 stroke-linecap=\"round\" \
							 stroke-linejoin=\"round\"></path></svg></kbd><kbd><svg viewBox=\"0 0 \
							 12 12\" width=\"10\" height=\"10\"><path d=\"M6 2v8M2.5 6.5 6 \
							 10l3.5-3.5\" fill=\"none\" stroke=\"currentColor\" \
							 stroke-width=\"1.6\" stroke-linecap=\"round\" \
							 stroke-linejoin=\"round\"></path></svg></kbd> \
							 move</span><span><kbd><svg viewBox=\"0 0 12 12\" width=\"10\" \
							 height=\"10\"><path d=\"M10 2.5v4H2.5M5 4 2.5 6.5 5 9\" \
							 fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" \
							 stroke-linecap=\"round\" \
							 stroke-linejoin=\"round\"></path></svg></kbd> \
							 open</span><span><kbd>Esc</kbd> close</span>",
						)),
				),
		);

	HtmlNode::fragment([HtmlNode::from(trigger), HtmlNode::from(dialog_el)])
}

#[derive(Copy, Clone)]
enum TocVariant {
	Aside,
	Inline,
}

fn render_toc(headings: &[DocsHeading], variant: TocVariant) -> HtmlNode {
	if headings.is_empty() {
		return HtmlNode::Fragment(Vec::new());
	}
	match variant {
		TocVariant::Aside => {
			let mut list = ul().class("docs-toc__list").attr("data-docs-toc", "");
			for h in headings {
				list = list.child(
					li().attr("data-depth", h.depth.to_string()).child(
						a().attr("href", format!("#{}", h.slug))
							.raw_html(RawHtml::trusted(keep_compounds_in_text(&h.text))),
					),
				);
			}
			HtmlNode::from(
				aside()
					.class("docs-toc")
					.attr("aria-labelledby", "docs-toc-title-aside")
					.child(
						p().class("docs-toc__title")
							.id("docs-toc-title-aside")
							.text("On this page"),
					)
					.child(list),
			)
		}
		TocVariant::Inline => {
			HtmlNode::from(
				details()
					.class("docs-toc-inline")
					.attr("data-docs-toc-inline", "")
					.child(summary().text("On this page")),
			)
		}
	}
}

fn render_pager(prev: Option<&DocsLink>, next: Option<&DocsLink>, edit_url: &str) -> HtmlElement {
	let mut foot = footer().class("docs-foot").child(
		a().class("docs-edit")
			.attr("href", edit_url)
			.raw_html(RawHtml::trusted(
				"<svg viewBox=\"0 0 16 16\" width=\"16\" height=\"16\" aria-hidden=\"true\"><path \
				 fill=\"currentColor\" d=\"M11.013 1.427a1.75 1.75 0 0 1 2.474 0l1.086 1.086a1.75 \
				 1.75 0 0 1 0 2.474l-8.61 8.61c-.21.21-.47.364-.756.445l-3.251.93a.75.75 0 0 \
				 1-.927-.928l.929-3.25c.081-.286.235-.547.445-.758l8.61-8.61Zm.176 4.823L9.75 \
				 4.81l-6.286 6.287a.253.253 0 0 0-.064.108l-.558 1.953 1.953-.558a.253.253 0 0 0 \
				 .108-.064Zm1.238-3.763a.25.25 0 0 0-.354 0L10.811 3.75l1.439 1.44 \
				 1.263-1.263a.25.25 0 0 0 0-.354Z\"></path></svg>",
			))
			.text("Edit this page on GitHub"),
	);

	if prev.is_some() || next.is_some() {
		let mut pager = nav()
			.class("docs-pager")
			.attr("aria-label", "Previous and next pages");
		if let Some(p_link) = prev {
			pager = pager.child(
				a().class("docs-pager__link")
					.attr("href", &p_link.route)
					.attr("rel", "prev")
					.child(
						span()
							.class("docs-pager__dir")
							.raw_html(RawHtml::trusted(
								"<svg class=\"docs-pager__arrow\" viewBox=\"0 0 12 12\" \
								 width=\"12\" height=\"12\" aria-hidden=\"true\"><path d=\"M7.5 \
								 2.5 4 6l3.5 3.5\" fill=\"none\" stroke=\"currentColor\" \
								 stroke-width=\"1.6\" stroke-linecap=\"round\" \
								 stroke-linejoin=\"round\"></path></svg>",
							))
							.text("Previous"),
					)
					.child(span().class("docs-pager__title").text(&p_link.title)),
			);
		}
		if let Some(n_link) = next {
			pager =
				pager.child(
					a().class("docs-pager__link docs-pager__link--next")
						.attr("href", &n_link.route)
						.attr("rel", "next")
						.child(span().class("docs-pager__dir").text("Next").raw_html(
							RawHtml::trusted(
								"<svg class=\"docs-pager__arrow\" viewBox=\"0 0 12 12\" \
								 width=\"12\" height=\"12\" aria-hidden=\"true\"><path d=\"M4.5 \
								 2.5 8 6 4.5 9.5\" fill=\"none\" stroke=\"currentColor\" \
								 stroke-width=\"1.6\" stroke-linecap=\"round\" \
								 stroke-linejoin=\"round\"></path></svg>",
							),
						))
						.child(span().class("docs-pager__title").text(&n_link.title)),
				);
		}
		foot = foot.child(pager);
	}

	foot
}

fn render_drawer() -> HtmlElement {
	HtmlElement::new("dialog")
		.id("docs-drawer")
		.class("docs-drawer")
		.attr("aria-label", "Docs navigation")
		.child(
			div()
				.class("docs-drawer__panel")
				.attr("data-docs-drawer-panel", "")
				.child(
					div()
						.class("docs-drawer__head")
						.child(span().class("docs-drawer__title").text("Docs"))
						.child(
							button()
								.class("docs-drawer__close")
								.attr("type", "button")
								.attr("data-docs-drawer-close", "")
								.raw_html(RawHtml::trusted(
									"<svg viewBox=\"0 0 20 20\" width=\"18\" height=\"18\" \
									 aria-hidden=\"true\"><path d=\"m5 5 10 10M15 5 5 15\" \
									 stroke=\"currentColor\" stroke-width=\"1.75\" \
									 stroke-linecap=\"round\"></path></svg>",
								))
								.child(span().class("visually-hidden").text("Close menu")),
						),
				),
		)
}
