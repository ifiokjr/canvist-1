//! `DocsPage` island:
//! - Docs Search modal (`Ctrl/Cmd+K`, `/`, `?search=`/`#search=`) querying
//!   `/docs/search-index.json` with all 31 curated best bets
//! - "On this page" TOC scroll-spy and lazy narrow-screen inline TOC cloning
//! - Sidebar `openAt` positioning and mobile `#docs-drawer` modal
//! - Interactive `.docs-run` live sample runner powered by `CanvasEditorHost`

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

use canvist_headless::Format;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use wasm_bindgen_futures::JsFuture;
use web_sys::Element;
use web_sys::HtmlAnchorElement;
use web_sys::HtmlButtonElement;
use web_sys::HtmlDetailsElement;
use web_sys::HtmlDialogElement;
use web_sys::HtmlElement;
use web_sys::HtmlInputElement;
use web_sys::KeyboardEvent;
use web_sys::PointerEvent;
use web_sys::ResizeObserver;
use web_sys::Response;
use web_sys::ScrollIntoViewOptions;
use web_sys::ScrollLogicalPosition;
use web_sys::UrlSearchParams;

use crate::client::dom;
use crate::client::editor_host::CanvasEditorHost;
use crate::client::editor_host::EditorConfig;
use crate::data::pixel::pixel_theme_json;
use crate::data::search::MAX_HITS;
use crate::data::search::SearchHit;
use crate::data::search::SearchIndexEntry;
use crate::data::search::fallback_hit;
use crate::data::search::no_match_status;
use crate::data::search::search_entries;
use crate::data::search::status_for;

/// Hydrates all interactive widgets on `/docs` and `/docs/*`.
pub fn mount_docs_page(has_live_samples: bool) {
	mount_docs_search();
	mount_docs_toc();
	mount_docs_sidebar_and_drawer();
	if has_live_samples {
		mount_live_samples();
	}
}

struct SearchState {
	dialog: HtmlDialogElement,
	trigger: HtmlButtonElement,
	input: HtmlInputElement,
	list: HtmlElement,
	status: HtmlElement,
	more: HtmlButtonElement,
	clear: Option<HtmlButtonElement>,
	idle_message: String,
	entries: RefCell<Option<Vec<SearchIndexEntry>>>,
	loading: Cell<bool>,
	hits: RefCell<Vec<HtmlAnchorElement>>,
	active: Cell<isize>,
	expanded_term: RefCell<String>,
}

impl SearchState {
	fn sync_clear(&self) {
		if let Some(ref clear) = self.clear {
			clear.set_hidden(self.input.value().is_empty());
		}
	}

	fn set_active(&self, index: isize, scroll: bool) {
		let hits = self.hits.borrow();
		let prev = self.active.get();
		if prev >= 0
			&& let Some(old) = hits.get(prev as usize)
		{
			let _ = old.set_attribute("aria-selected", "false");
		}
		if hits.is_empty() {
			self.active.set(-1);
			let _ = self.input.remove_attribute("aria-activedescendant");
			return;
		}
		let len = hits.len() as isize;
		let next = ((index % len) + len) % len;
		self.active.set(next);
		if let Some(hit) = hits.get(next as usize) {
			let _ = hit.set_attribute("aria-selected", "true");
			let _ = self.input.set_attribute("aria-activedescendant", &hit.id());
			if scroll {
				let opts = ScrollIntoViewOptions::new();
				opts.set_block(ScrollLogicalPosition::Nearest);
				hit.scroll_into_view_with_scroll_into_view_options(&opts);
			}
		}
	}

	fn show(&self, message: &str, results: &[SearchHit], hidden_count: usize) {
		let Some(doc) = dom::document() else {
			return;
		};
		self.status.set_text_content(Some(message));
		self.more.set_hidden(hidden_count == 0);
		self.more.set_disabled(false);
		let _ = self.more.remove_attribute("aria-busy");
		if hidden_count > 0 {
			self.more
				.set_text_content(Some(&format!("Show all {}", results.len() + hidden_count)));
		}

		self.list.set_inner_html("");
		let mut rendered = Vec::with_capacity(results.len());
		for (index, hit) in results.iter().enumerate() {
			let Ok(el) = doc.create_element("a") else {
				continue;
			};
			let Ok(link) = el.dyn_into::<HtmlAnchorElement>() else {
				continue;
			};
			let link_id = format!("docs-search-hit-{index}");
			link.set_class_name("docs-search__hit");
			link.set_id(&link_id);
			link.set_href(&hit.url);
			let _ = link.set_attribute("role", "option");
			let _ = link.set_attribute("aria-selected", "false");
			link.set_tab_index(-1);

			if let Ok(heading) = doc.create_element("span") {
				heading.set_class_name("docs-search__hit-title");
				let heading_id = format!("{link_id}-title");
				heading.set_id(&heading_id);
				let _ = link.set_attribute("aria-labelledby", &heading_id);
				heading.set_text_content(Some(&hit.title));
				if let Some(ref sec) = hit.section {
					if let Ok(sep) = doc.create_element("span") {
						sep.set_class_name("visually-hidden");
						sep.set_text_content(Some(", "));
						let _ = heading.append_child(&sep);
					}
					if let Ok(sec_el) = doc.create_element("span") {
						sec_el.set_class_name("docs-search__hit-section");
						sec_el.set_text_content(Some(sec));
						let _ = heading.append_child(&sec_el);
					}
				}
				let _ = link.append_child(&heading);
			}
			if let Ok(excerpt) = doc.create_element("span") {
				excerpt.set_class_name("docs-search__hit-excerpt");
				let excerpt_id = format!("{link_id}-excerpt");
				excerpt.set_id(&excerpt_id);
				let _ = link.set_attribute("aria-describedby", &excerpt_id);
				excerpt.set_inner_html(&hit.excerpt_html);
				let _ = link.append_child(&excerpt);
			}
			let _ = self.list.append_child(&link);
			rendered.push(link);
		}
		let has_hits = !rendered.is_empty();
		*self.hits.borrow_mut() = rendered;
		let _ = self
			.input
			.set_attribute("aria-expanded", if has_hits { "true" } else { "false" });
		self.active.set(-1);
		self.set_active(0, false);
	}

	fn run_query(self: &Rc<Self>) {
		let term = self.input.value();
		let trimmed = term.trim();
		self.sync_clear();
		if trimmed.is_empty() {
			self.show(&self.idle_message, &[], 0);
			return;
		}
		let entries_opt = self.entries.borrow().clone();
		let Some(entries) = entries_opt else {
			self.status.set_text_content(Some("Searching…"));
			self.ensure_index();
			return;
		};
		let all_hits = search_entries(trimmed, &entries);
		if all_hits.is_empty() {
			self.show(&no_match_status(trimmed), &[fallback_hit()], 0);
			return;
		}
		let show_all = *self.expanded_term.borrow() == trimmed;
		let shown = if show_all {
			all_hits.len()
		} else {
			all_hits.len().min(MAX_HITS)
		};
		let hidden = all_hits.len().saturating_sub(shown);
		let status_msg = status_for(trimmed, all_hits.len(), shown);
		self.show(&status_msg, &all_hits[..shown], hidden);
	}

	fn ensure_index(self: &Rc<Self>) {
		if self.entries.borrow().is_some() || self.loading.get() {
			return;
		}
		self.loading.set(true);
		let st = self.clone();
		wasm_bindgen_futures::spawn_local(async move {
			let fetched = fetch_search_index().await;
			st.loading.set(false);
			match fetched {
				Ok(entries) => {
					*st.entries.borrow_mut() = Some(entries);
					if !st.input.value().trim().is_empty() {
						st.run_query();
					}
				}
				Err(_) => {
					st.status
						.set_text_content(Some("Search index could not be loaded. Try again."));
				}
			}
		});
	}

	fn open(self: &Rc<Self>, preset: Option<&str>) {
		if !self.dialog.open() {
			let _ = self.dialog.show_modal();
			let _ = self.trigger.set_attribute("aria-expanded", "true");
		}
		if let Some(q) = preset {
			self.input.set_value(q);
		}
		let _ = self.input.focus();
		self.input.select();
		self.ensure_index();
		self.run_query();
	}
}

async fn fetch_search_index() -> Result<Vec<SearchIndexEntry>, String> {
	let win = dom::window().ok_or_else(|| "no window".to_owned())?;
	let resp_val = JsFuture::from(win.fetch_with_str("/docs/search-index.json"))
		.await
		.map_err(|_| "fetch failed".to_owned())?;
	let resp: Response = resp_val.dyn_into().map_err(|_| "bad response".to_owned())?;
	if !resp.ok() {
		return Err(format!("HTTP {}", resp.status()));
	}
	let text_val = JsFuture::from(resp.text().map_err(|_| "text failed".to_owned())?)
		.await
		.map_err(|_| "text await failed".to_owned())?;
	let text = text_val.as_string().unwrap_or_default();
	serde_json::from_str(&text).map_err(|err| format!("json parse error: {err}"))
}

fn mount_docs_search() {
	let Some(doc) = dom::document() else {
		return;
	};
	let (Some(trigger), Some(dialog)) = (
		dom::query::<HtmlButtonElement>(&doc, "[data-docs-search-open]"),
		dom::query::<HtmlDialogElement>(&doc, "#docs-search"),
	) else {
		return;
	};
	let (Some(input), Some(list), Some(status), Some(more)) = (
		dom::query_in::<HtmlInputElement>(&dialog, "input"),
		dom::query_in::<HtmlElement>(&dialog, "[role=listbox]"),
		dom::query_in::<HtmlElement>(&dialog, "[data-docs-search-status]"),
		dom::query_in::<HtmlButtonElement>(&dialog, "[data-docs-search-more]"),
	) else {
		return;
	};

	// Adapt keyboard shortcut hint for macOS.
	if let Some(kbd) = dom::query_in::<HtmlElement>(&trigger, "[data-docs-kbd]") {
		let is_mac = dom::window()
			.and_then(|w| w.navigator().platform().ok())
			.is_some_and(|p| p.to_ascii_lowercase().contains("mac"));
		if is_mac {
			kbd.set_text_content(Some("⌘ K"));
		}
	}

	let idle_message = status
		.text_content()
		.map(|s| s.trim().to_owned())
		.unwrap_or_default();
	let clear = dom::query_in::<HtmlButtonElement>(&dialog, "[data-docs-search-clear]");

	let state = Rc::new(SearchState {
		dialog: dialog.clone(),
		trigger: trigger.clone(),
		input: input.clone(),
		list: list.clone(),
		status,
		more: more.clone(),
		clear: clear.clone(),
		idle_message,
		entries: RefCell::new(None),
		loading: Cell::new(false),
		hits: RefCell::new(Vec::new()),
		active: Cell::new(-1),
		expanded_term: RefCell::new(String::new()),
	});

	// Warm index on hover/focus of trigger.
	{
		let st = state.clone();
		dom::listen(&trigger, "pointerenter", move |_| st.ensure_index());
	}
	{
		let st = state.clone();
		dom::listen(&trigger, "focus", move |_| st.ensure_index());
	}
	{
		let st = state.clone();
		dom::listen(&trigger, "click", move |_| st.open(None));
	}

	// Close handlers.
	{
		let trig = trigger.clone();
		dom::listen(&dialog, "close", move |_| {
			let _ = trig.set_attribute("aria-expanded", "false");
		});
	}
	{
		let dlg = dialog.clone();
		dom::listen(&dialog, "click", move |event| {
			if event.target().as_ref() == Some(dlg.as_ref()) {
				dlg.close();
			}
		});
	}
	if let Some(close_btn) = dom::query_in::<HtmlButtonElement>(&dialog, "[data-docs-search-close]")
	{
		let dlg = dialog.clone();
		dom::listen(&close_btn, "click", move |_| dlg.close());
	}

	// Input, Clear, Show all, and keyboard navigation.
	{
		let st = state.clone();
		dom::listen(&input, "input", move |_| {
			st.expanded_term.borrow_mut().clear();
			st.run_query();
		});
	}
	if let Some(ref clear_btn) = clear {
		let st = state.clone();
		dom::listen(clear_btn, "click", move |_| {
			st.input.set_value("");
			st.expanded_term.borrow_mut().clear();
			st.run_query();
			let _ = st.input.focus();
		});
	}
	{
		let st = state.clone();
		dom::listen(&more, "click", move |_| {
			st.input
				.value()
				.trim()
				.clone_into(&mut st.expanded_term.borrow_mut());
			st.run_query();
		});
	}
	{
		let st = state.clone();
		dom::listen(&input, "keydown", move |event| {
			let Ok(ke) = event.dyn_into::<KeyboardEvent>() else {
				return;
			};
			match ke.key().as_str() {
				"ArrowDown" => {
					ke.prevent_default();
					st.set_active(st.active.get() + 1, true);
				}
				"ArrowUp" => {
					ke.prevent_default();
					st.set_active(st.active.get() - 1, true);
				}
				"Enter" => {
					let idx = st.active.get();
					let href = if idx >= 0 {
						st.hits
							.borrow()
							.get(idx as usize)
							.map(HtmlAnchorElement::href)
					} else {
						None
					};
					if let Some(url) = href {
						ke.prevent_default();
						st.dialog.close();
						if let Some(win) = dom::window() {
							let _ = win.location().assign(&url);
						}
					}
				}
				_ => {}
			}
		});
	}

	// Pointer hover syncs active option; click on same-page anchor closes dialog cleanly.
	{
		let st = state.clone();
		dom::listen(&list, "pointermove", move |event| {
			let Ok(pe) = event.dyn_into::<PointerEvent>() else {
				return;
			};
			if pe.pointer_type() != "mouse" {
				return;
			}
			let Some(target) = pe.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
				return;
			};
			if let Ok(Some(link)) = target.closest("a[role=option]") {
				let id = link.id();
				let pos = st.hits.borrow().iter().position(|h| h.id() == id);
				if let Some(idx) = pos
					&& st.active.get() != idx as isize
				{
					st.set_active(idx as isize, false);
				}
			}
		});
	}
	{
		let dlg = dialog.clone();
		dom::listen(&list, "click", move |event| {
			let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
				return;
			};
			if target.closest("a[role=option]").ok().flatten().is_some() {
				dlg.close();
			}
		});
	}

	// Global `Ctrl/Cmd+K` and `/` shortcuts.
	{
		let st = state.clone();
		dom::listen(&doc, "keydown", move |event| {
			let Ok(ke) = event.dyn_into::<KeyboardEvent>() else {
				return;
			};
			let key = ke.key();
			if (ke.ctrl_key() || ke.meta_key()) && !ke.alt_key() && key.eq_ignore_ascii_case("k") {
				ke.prevent_default();
				if st.dialog.open() {
					st.dialog.close();
				} else {
					st.open(None);
				}
				return;
			}
			if key == "/" && !ke.ctrl_key() && !ke.meta_key() && !ke.alt_key() && !st.dialog.open()
			{
				let in_field = ke
					.target()
					.and_then(|t| t.dyn_into::<Element>().ok())
					.is_some_and(|el| {
						let tag = el.tag_name();
						matches!(tag.as_str(), "INPUT" | "TEXTAREA" | "SELECT")
							|| el.get_attribute("contenteditable").is_some()
							|| el.get_attribute("role").as_deref() == Some("textbox")
					});
				if !in_field {
					ke.prevent_default();
					st.open(None);
				}
			}
		});
	}

	// Open automatically if `?search=...` or `#search=...` was handed over (e.g. from 404).
	if let Some(win) = dom::window() {
		let query_param = win
			.location()
			.search()
			.ok()
			.and_then(|s| UrlSearchParams::new_with_str(&s).ok())
			.and_then(|p| p.get("search"));
		let has_bare_search =
			win.location().search().ok().is_some_and(|s| {
				s == "?search" || s.starts_with("?search&") || s.contains("&search=")
			});
		if let Some(q) = query_param {
			state.open(Some(&q));
		} else if has_bare_search {
			state.open(Some(""));
		}
	}
}

fn mount_docs_toc() {
	let Some(doc) = dom::document() else {
		return;
	};
	let Some(source_list) = dom::query::<HtmlElement>(&doc, "[data-docs-toc]") else {
		return;
	};
	let links = Rc::new(RefCell::new(dom::query_all_in::<HtmlAnchorElement>(
		&source_list,
		"a",
	)));
	let mut headings: Vec<HtmlElement> = Vec::new();
	for link in links.borrow().iter() {
		let hash = link.hash();
		if let Some(id) = hash.strip_prefix('#')
			&& !id.is_empty()
			&& !headings.iter().any(|h| h.id() == id)
			&& let Some(el) = doc.get_element_by_id(id)
			&& let Ok(html_el) = el.dyn_into::<HtmlElement>()
		{
			headings.push(html_el);
		}
	}
	let current = Rc::new(RefCell::new(String::new()));

	if let Some(inline_toc) = dom::query::<HtmlDetailsElement>(&doc, "[data-docs-toc-inline]") {
		let cloned = Cell::new(false);
		let source = source_list.clone();
		let toc_el = inline_toc.clone();
		let links_rc = links.clone();
		let cur_rc = current.clone();
		dom::listen(&inline_toc, "toggle", move |_| {
			if cloned.get() || !toc_el.open() {
				return;
			}
			cloned.set(true);
			if let Ok(node) = source.clone_node_with_deep(true)
				&& let Ok(clone_el) = node.dyn_into::<HtmlElement>()
			{
				let _ = toc_el.append_child(&clone_el);
				let cur = cur_rc.borrow().clone();
				for a in dom::query_all_in::<HtmlAnchorElement>(&clone_el, "a") {
					if a.hash().strip_prefix('#') == Some(cur.as_str()) {
						let _ = a.set_attribute("aria-current", "true");
					} else {
						let _ = a.remove_attribute("aria-current");
					}
					links_rc.borrow_mut().push(a);
				}
			}
		});
	}

	if headings.is_empty() {
		return;
	}

	let headings_rc = Rc::new(headings);
	let tops = Rc::new(RefCell::new(Vec::<f64>::new()));
	let max_scroll = Rc::new(Cell::new(0.0_f64));
	let queued = Rc::new(Cell::new(false));

	let measure = {
		let headings_rc = headings_rc.clone();
		let tops = tops.clone();
		let max_scroll = max_scroll.clone();
		Rc::new(move || {
			let Some(win) = dom::window() else {
				return;
			};
			let Some(doc) = dom::document() else {
				return;
			};
			let sy = win.scroll_y().unwrap_or(0.0);
			let mut next_tops = Vec::with_capacity(headings_rc.len());
			for h in headings_rc.iter() {
				next_tops.push(h.get_bounding_client_rect().top() + sy);
			}
			*tops.borrow_mut() = next_tops;
			let scroll_h = doc
				.document_element()
				.map_or(0.0, |e| f64::from(e.scroll_height()));
			let inner_h = win
				.inner_height()
				.ok()
				.and_then(|v| v.as_f64())
				.unwrap_or(0.0);
			max_scroll.set(scroll_h - inner_h - 2.0);
		})
	};

	let update = {
		let headings_rc = headings_rc.clone();
		let tops = tops.clone();
		let max_scroll = max_scroll.clone();
		let queued = queued.clone();
		let current = current.clone();
		let links = links.clone();
		Rc::new(move || {
			queued.set(false);
			let Some(win) = dom::window() else {
				return;
			};
			let y = win.scroll_y().unwrap_or(0.0);
			let inner_h = win
				.inner_height()
				.ok()
				.and_then(|v| v.as_f64())
				.unwrap_or(0.0);
			let next_id = if y > 0.0 && y >= max_scroll.get() {
				headings_rc.last().map(|h| h.id()).unwrap_or_default()
			} else {
				let threshold = y + (inner_h * 0.3).min(160.0);
				let mut active = headings_rc.first().map(|h| h.id()).unwrap_or_default();
				let tops_ref = tops.borrow();
				for (i, h) in headings_rc.iter().enumerate() {
					if tops_ref.get(i).copied().unwrap_or(f64::MAX) > threshold {
						break;
					}
					active = h.id();
				}
				active
			};
			if *current.borrow() == next_id {
				return;
			}
			current.borrow_mut().clone_from(&next_id);
			for link in links.borrow().iter() {
				if link.hash().strip_prefix('#') == Some(next_id.as_str()) {
					let _ = link.set_attribute("aria-current", "true");
				} else {
					let _ = link.remove_attribute("aria-current");
				}
			}
		})
	};

	let schedule = {
		let queued = queued.clone();
		let update = update.clone();
		Rc::new(move || {
			if queued.replace(true) {
				return;
			}
			let u = update.clone();
			dom::request_animation_frame(move |_| u());
		})
	};

	measure();
	update();

	if let Some(win) = dom::window() {
		let sc = schedule.clone();
		dom::listen_opts(&win, "scroll", false, true, move |_| sc());

		let m = measure.clone();
		let sc2 = schedule.clone();
		dom::listen_opts(&win, "resize", false, true, move |_| {
			m();
			sc2();
		});
	}

	if let Some(article) = dom::query::<Element>(&doc, ".docs-article") {
		let m = measure.clone();
		let sc = schedule.clone();
		let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |_: js_sys::Array| {
			m();
			sc();
		});
		if let Ok(observer) = ResizeObserver::new(cb.as_ref().unchecked_ref()) {
			observer.observe(&article);
			std::mem::forget(observer);
		}
		cb.forget();
	}
}

fn open_at(scroller: &HtmlElement, here: &Element, inset: f64, lead: f64) {
	let origin = scroller.get_bounding_client_rect().top() - f64::from(scroller.scroll_top());
	let at = |node: &Element| node.get_bounding_client_rect().top() - origin;
	let view = f64::from(scroller.client_height()) - inset;
	let here_top = at(here) - inset;
	if here_top < view * 0.75 {
		scroller.set_scroll_top(0);
		return;
	}
	let group_title = here
		.closest(".docs-nav__group")
		.ok()
		.flatten()
		.and_then(|g| g.query_selector(".docs-nav__title").ok().flatten());
	let snap = if let Some(title) = group_title
		&& at(here) - at(&title) < view * 0.66
	{
		at(&title) - inset - lead
	} else {
		let target = here_top - view / 3.0;
		let mut best = 0.0_f64;
		for row in dom::query_all_in::<Element>(
			scroller,
			".docs-nav a, .docs-nav__title, .docs-nav__fold > summary",
		) {
			let top = at(&row) - inset - 4.0;
			if top <= target && top > best {
				best = top;
			}
		}
		best
	};
	scroller.set_scroll_top(snap.max(0.0).round() as i32);
}

fn mount_docs_sidebar_and_drawer() {
	let Some(doc) = dom::document() else {
		return;
	};
	if let Some(side) = dom::query::<HtmlElement>(&doc, ".docs-sidebar")
		&& let Some(here) = dom::query_in::<Element>(&side, r#"[aria-current="page"]"#)
		&& side.scroll_height() > side.client_height()
	{
		open_at(&side, &here, 0.0, 12.0);
	}

	let (Some(menu), Some(drawer), Some(drawer_panel)) = (
		dom::query::<HtmlButtonElement>(&doc, "[data-docs-menu]"),
		dom::query::<HtmlDialogElement>(&doc, "#docs-drawer"),
		dom::query::<HtmlElement>(&doc, "[data-docs-drawer-panel]"),
	) else {
		return;
	};

	let populated = Rc::new(Cell::new(false));
	{
		let drawer = drawer.clone();
		let panel = drawer_panel.clone();
		let menu_btn = menu.clone();
		let pop = populated.clone();
		dom::listen(&menu, "click", move |_| {
			if !pop.replace(true)
				&& let Some(doc) = dom::document()
				&& let Some(nav) = dom::query::<Element>(&doc, ".docs-sidebar .docs-nav")
				&& let Ok(cloned) = nav.clone_node_with_deep(true)
				&& let Ok(clone_el) = cloned.dyn_into::<Element>()
			{
				for node in dom::query_all_in::<Element>(&clone_el, "[id]") {
					let id = node.id();
					if let Some(rest) = id.strip_prefix("side-") {
						node.set_id(&format!("drawer-{rest}"));
					}
				}
				for node in dom::query_all_in::<Element>(&clone_el, "[aria-labelledby]") {
					if let Some(lbl) = node.get_attribute("aria-labelledby")
						&& let Some(rest) = lbl.strip_prefix("side-")
					{
						let _ = node.set_attribute("aria-labelledby", &format!("drawer-{rest}"));
					}
				}
				let _ = panel.append_child(&clone_el);
			}
			let _ = drawer.show_modal();
			let _ = menu_btn.set_attribute("aria-expanded", "true");
			if let Some(current) = dom::query_in::<Element>(&drawer, r#"[aria-current="page"]"#) {
				let head_h = dom::query_in::<HtmlElement>(&drawer, ".docs-drawer__head")
					.map_or(0.0, |h| f64::from(h.offset_height()) + 16.0);
				open_at(&drawer, &current, head_h, 12.0);
			}
		});
	}
	{
		let menu_btn = menu.clone();
		dom::listen(&drawer, "close", move |_| {
			let _ = menu_btn.set_attribute("aria-expanded", "false");
		});
	}
	{
		let dlg = drawer.clone();
		dom::listen(&drawer, "click", move |event| {
			if event.target().as_ref() == Some(dlg.as_ref()) {
				dlg.close();
			}
		});
	}
	if let Some(close_btn) = dom::query_in::<HtmlButtonElement>(&drawer, "[data-docs-drawer-close]")
	{
		let dlg = drawer.clone();
		dom::listen(&close_btn, "click", move |_| dlg.close());
	}
	if let Some(win) = dom::window()
		&& let Ok(Some(mql)) = win.match_media("(min-width: 60rem)")
	{
		let dlg = drawer.clone();
		let mql_check = mql.clone();
		dom::listen(&mql, "change", move |_| {
			if mql_check.matches() {
				dlg.close();
			}
		});
	}
}

fn mount_live_samples() {
	let Some(doc) = dom::document() else {
		return;
	};
	let Some(article) = dom::query::<HtmlElement>(&doc, ".docs-article") else {
		return;
	};
	dom::listen(&article, "click", move |event| {
		let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
			return;
		};
		let Ok(Some(run_el)) = target.closest(".docs-run") else {
			return;
		};
		let Ok(run_btn) = run_el.dyn_into::<HtmlButtonElement>() else {
			return;
		};
		let Ok(Some(frame)) = run_btn.closest(".docs-code") else {
			return;
		};
		let Some(pre) = dom::query_in::<HtmlElement>(&frame, "pre[data-live]") else {
			return;
		};
		let code = pre.inner_text();
		run_btn.remove();
		mount_inline_sample_runner(&frame, &code);
	});
}

fn mount_inline_sample_runner(frame: &Element, code: &str) {
	let Some(doc) = dom::document() else {
		return;
	};
	let Ok(runner) = doc.create_element("div") else {
		return;
	};
	runner.set_class_name("docs-live");

	let sample_md = extract_sample_markdown(code);

	let Ok(bar) = doc.create_element("div") else {
		return;
	};
	bar.set_class_name("docs-live__bar");
	bar.set_inner_html(
		r#"<span class="docs-live__status">Live canvist editor (WebAssembly)</span><a class="pill-link" href="/playground">Open full playground →</a>"#,
	);
	let _ = runner.append_child(&bar);

	let Ok(editor_box) = doc
		.create_element("div")
		.and_then(|e| e.dyn_into::<HtmlElement>().map_err(|_| JsValue::NULL))
	else {
		return;
	};
	editor_box.set_class_name("docs-live__editor");
	let _ = editor_box.style().set_property("padding", "1rem");
	let _ = editor_box
		.style()
		.set_property("border-top", "1px solid var(--line)");
	let _ = runner.append_child(&editor_box);

	let Ok(out_pre) = doc
		.create_element("pre")
		.and_then(|e| e.dyn_into::<HtmlElement>().map_err(|_| JsValue::NULL))
	else {
		return;
	};
	out_pre.set_class_name("docs-live__output");
	let _ = out_pre.style().set_property("padding", "0.75rem 1rem");
	let _ = out_pre.style().set_property("margin", "0");
	let _ = out_pre
		.style()
		.set_property("font-family", "var(--font-mono)");
	let _ = out_pre.style().set_property("font-size", "var(--t-micro)");
	let _ = out_pre
		.style()
		.set_property("border-top", "1px solid var(--line)");
	let _ = out_pre.style().set_property("overflow-x", "auto");
	let _ = runner.append_child(&out_pre);

	let _ = frame.append_child(&runner);

	let dark = dom::color_scheme() == "dark";
	if let Ok(host) = CanvasEditorHost::mount(
		&editor_box,
		&EditorConfig {
			extensions: Vec::new(),
			theme_json: pixel_theme_json(dark),
			markdown: sample_md,
			client_id: 1,
			aria_label: "Live sample editor".to_owned(),
			min_height: 110.0,
			collab_client_id: None,
			initial_crdt_state: None,
		},
	) {
		out_pre.set_text_content(Some(&host.export(Format::Html)));
		let host_cb = host.clone();
		let out_cb = out_pre.clone();
		host.set_on_change(move || {
			out_cb.set_text_content(Some(&host_cb.export(Format::Html)));
		});
		let host_theme = host.clone();
		dom::on_color_scheme_change(move || {
			host_theme.set_theme_json(&pixel_theme_json(dom::color_scheme() == "dark"));
		});
	}
}

fn extract_sample_markdown(code: &str) -> String {
	if let Some(pos) = code.find("parse(\"markdown\",") {
		let rest = &code[pos + "parse(\"markdown\",".len()..];
		let trimmed = rest.trim_start();
		if let Some(after_q) = trimmed.strip_prefix('"')
			&& let Some(end_q) = after_q.find('"')
		{
			return after_q[..end_q].replace("\\n", "\n");
		}
	}
	"# Notes\n\nShip it **today** — edit this live document on canvas.".to_owned()
}
