//! `PixelDemo` island ("Type into the real engine" on `/`):
//! Replaces SSR HTML with a live Canvas2D Canvist editor when scrolled into
//! view (or clicked), ghost-types `PIXEL_GHOST_TEXT` measuring keystroke-to-
//! painted-frame latency + rolling p50, hands over cleanly on user click/key,
//! and tracks light/dark theme switches.

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::HtmlButtonElement;
use web_sys::HtmlCanvasElement;
use web_sys::HtmlElement;

use crate::client::dom;
use crate::client::editor_host::CanvasEditorHost;
use crate::client::editor_host::EditorConfig;
use crate::data::pixel::PIXEL_CONTENT_MD;
use crate::data::pixel::PIXEL_GHOST_AFTER;
use crate::data::pixel::PIXEL_GHOST_TEXT;
use crate::data::pixel::pixel_theme_json;

const HISTORY: usize = 48;
const GHOST_CARET_MS: i32 = 3000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Source {
	Auto,
	You,
}

struct PixelState {
	root: HtmlElement,
	editor_el: HtmlElement,
	start: HtmlButtonElement,
	start_label: HtmlElement,
	status: HtmlElement,
	last_out: Option<HtmlElement>,
	p50_out: Option<HtmlElement>,
	source_out: Option<HtmlElement>,
	samples: RefCell<Vec<f64>>,
	source: Cell<Source>,
	editor: RefCell<Option<CanvasEditorHost>>,
	ghost_timer: Cell<i32>,
	caret_timer: Cell<i32>,
	ghost_done: Cell<bool>,
	ghost_typed: Cell<usize>,
	on_screen: Cell<bool>,
	waiting: Cell<bool>,
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
	if sorted.is_empty() {
		return 0.0;
	}
	let raw = (p * (sorted.len() as f64)).ceil() as isize - 1;
	let idx = raw.clamp(0, (sorted.len() - 1) as isize) as usize;
	sorted[idx]
}

fn saves_data() -> bool {
	let Some(win) = dom::window() else {
		return false;
	};
	let nav = win.navigator();
	if let Ok(conn) = js_sys::Reflect::get(&nav, &JsValue::from_str("connection"))
		&& !conn.is_undefined()
		&& !conn.is_null()
		&& let Ok(sd) = js_sys::Reflect::get(&conn, &JsValue::from_str("saveData"))
	{
		return sd.as_bool() == Some(true);
	}
	false
}

fn perf_now() -> f64 {
	dom::window()
		.and_then(|w| w.performance())
		.map_or(0.0, |p| p.now())
}

impl PixelState {
	fn record(&self, ms: f64) {
		let clamped = ms.max(0.1);
		let mut samples = self.samples.borrow_mut();
		samples.push(clamped);
		if samples.len() > HISTORY {
			samples.remove(0);
		}
		let mut sorted = samples.clone();
		sorted.sort_by(f64::total_cmp);
		if let Some(ref el) = self.last_out {
			el.set_text_content(Some(&format!("{clamped:.1} ms")));
		}
		if let Some(ref el) = self.p50_out {
			el.set_text_content(Some(&format!("{:.1} ms", percentile(&sorted, 0.5))));
		}
	}

	fn set_source(&self, next: Source) {
		if self.source.get() == next {
			return;
		}
		self.source.set(next);
		self.samples.borrow_mut().clear();
		if let Some(ref el) = self.source_out {
			el.set_text_content(Some(match next {
				Source::You => "Your keystroke to painted frame",
				Source::Auto => "Keystroke to painted frame",
			}));
		}
	}

	fn stop_ghost(&self) {
		dom::clear_timeout(self.ghost_timer.replace(0));
	}

	fn hand_over(&self) {
		let chars: Vec<char> = PIXEL_GHOST_TEXT.chars().collect();
		if self.source.get() == Source::Auto
			&& self.ghost_timer.get() != 0
			&& self.ghost_typed.get() < chars.len()
			&& let Some(ed) = self.editor.borrow().clone()
		{
			let rest: String = chars[self.ghost_typed.get()..].iter().collect();
			ed.insert_text(&rest);
			self.ghost_typed.set(chars.len());
		}
		self.set_source(Source::You);
		self.stop_ghost();
		dom::clear_timeout(self.caret_timer.replace(0));
	}

	fn show_ghost_caret(self: &Rc<Self>) {
		if self.source.get() != Source::Auto {
			return;
		}
		dom::clear_timeout(self.caret_timer.replace(0));
		let blinking = self.on_screen.get() && !self.ghost_done.get();
		if let Some(ed) = self.editor.borrow().clone() {
			ed.show_caret(blinking);
			if blinking && self.ghost_timer.get() == 0 {
				let st = self.clone();
				let id = dom::set_timeout(GHOST_CARET_MS, move || {
					st.caret_timer.set(0);
					st.ghost_done.set(true);
					if st.source.get() == Source::Auto
						&& let Some(editor) = st.editor.borrow().clone()
					{
						editor.show_caret(false);
					}
				});
				self.caret_timer.set(id);
			}
		}
	}

	fn ghost_type(self: &Rc<Self>, index: usize) {
		if self.source.get() == Source::You {
			return;
		}
		let Some(ed) = self.editor.borrow().clone() else {
			return;
		};
		let chars: Vec<char> = PIXEL_GHOST_TEXT.chars().collect();
		if index >= chars.len() {
			self.ghost_timer.set(0);
			self.show_ghost_caret();
			return;
		}
		let ch = chars[index];
		let started_at = perf_now();
		ed.insert_text(&ch.to_string());
		self.ghost_typed.set(index + 1);
		{
			let st = self.clone();
			dom::after_next_paint(move |painted_at| {
				st.record(painted_at - started_at);
			});
		}
		let pause = if ch == ' ' {
			70
		} else if matches!(ch, '.' | ',' | ':') {
			260
		} else {
			38 + (js_sys::Math::random() * 55.0) as i32
		};
		let st = self.clone();
		let id = dom::set_timeout(pause, move || st.ghost_type(index + 1));
		self.ghost_timer.set(id);
	}

	fn ensure_loaded(self: &Rc<Self>, focus_after: bool) {
		if let Some(ed) = self.editor.borrow().clone() {
			if focus_after {
				ed.focus();
			}
			return;
		}

		let had_focus = dom::document()
			.and_then(|d| d.active_element())
			.is_some_and(|el| el == *self.start.as_ref());

		let _ = self.root.set_attribute("data-state", "loading");
		let _ = self.start.set_attribute("aria-disabled", "true");
		let _ = self.start.set_attribute("aria-busy", "true");
		let started = perf_now();

		let dark = dom::color_scheme() == "dark";
		let mounted = CanvasEditorHost::mount(
			&self.editor_el,
			&EditorConfig {
				extensions: Vec::new(),
				theme_json: pixel_theme_json(dark),
				markdown: PIXEL_CONTENT_MD.to_owned(),
				client_id: 1,
				aria_label: "Sample document".to_owned(),
				min_height: 220.0,
				collab_client_id: None,
				initial_crdt_state: None,
			},
		);

		let Ok(live) = mounted else {
			let _ = self.root.set_attribute("data-state", "error");
			let _ = self.start.remove_attribute("aria-disabled");
			let _ = self.start.remove_attribute("aria-busy");
			self.start_label.set_text_content(Some("Try loading again"));
			self.status.set_text_content(Some(
				"The editor didn’t load. Check your connection and try again.",
			));
			return;
		};

		{
			let st = self.clone();
			live.set_on_keydown(move |ke| {
				if matches!(ke.key().as_str(), "Shift" | "Meta" | "Control" | "Alt") {
					return;
				}
				st.hand_over();
				let pressed_at = perf_now();
				let st_paint = st.clone();
				dom::after_next_paint(move |painted_at| {
					st_paint.record(painted_at - pressed_at);
				});
			});
		}

		*self.editor.borrow_mut() = Some(live.clone());
		let _ = self.start.remove_attribute("aria-disabled");
		let _ = self.start.remove_attribute("aria-busy");
		let _ = self.root.set_attribute("data-state", "ready");
		let _ = self.root.set_attribute(
			"data-load-ms",
			&((perf_now() - started).round() as u64).to_string(),
		);

		{
			let ed_theme = live.clone();
			dom::on_color_scheme_change(move || {
				ed_theme.set_theme_json(&pixel_theme_json(dom::color_scheme() == "dark"));
			});
		}

		live.caret_after_phrase(PIXEL_GHOST_AFTER);

		if focus_after || had_focus {
			live.caret_to_end();
			live.focus();
			self.set_source(Source::You);
		} else if dom::prefers_reduced_motion() {
			self.set_source(Source::You);
		} else if self.source.get() == Source::Auto {
			self.show_ghost_caret();
			self.ghost_type(0);
		}
	}

	fn take_over(self: &Rc<Self>) {
		self.hand_over();
		if self.editor.borrow().is_none() {
			self.start_label
				.set_text_content(Some("Loading the editor…"));
		}
		self.ensure_loaded(true);
	}
}

/// Hydrates `[data-pixel-demo]` on the landing page.
pub fn mount_pixel_demo() {
	let Some(doc) = dom::document() else {
		return;
	};
	let Some(root) = dom::query::<HtmlElement>(&doc, "[data-pixel-demo]") else {
		return;
	};
	let (Some(editor_el), Some(paper), Some(start), Some(start_label), Some(status)) = (
		dom::query_in::<HtmlElement>(&root, "[data-pixel-editor]"),
		dom::query_in::<HtmlElement>(&root, ".sheet__paper"),
		dom::query_in::<HtmlButtonElement>(&root, "[data-pixel-start]"),
		dom::query_in::<HtmlElement>(&root, "[data-pixel-start-label]"),
		dom::query_in::<HtmlElement>(&root, "[data-pixel-status]"),
	) else {
		return;
	};

	let state = Rc::new(PixelState {
		root: root.clone(),
		editor_el: editor_el.clone(),
		start: start.clone(),
		start_label,
		status,
		last_out: dom::query_in::<HtmlElement>(&root, "[data-pixel-last]"),
		p50_out: dom::query_in::<HtmlElement>(&root, "[data-pixel-p50]"),
		source_out: dom::query_in::<HtmlElement>(&root, "[data-pixel-source]"),
		samples: RefCell::new(Vec::new()),
		source: Cell::new(Source::Auto),
		editor: RefCell::new(None),
		ghost_timer: Cell::new(0),
		caret_timer: Cell::new(0),
		ghost_done: Cell::new(false),
		ghost_typed: Cell::new(0),
		on_screen: Cell::new(false),
		waiting: Cell::new(false),
	});

	{
		let st = state.clone();
		dom::listen(&start, "click", move |_| st.take_over());
	}

	{
		let st = state.clone();
		dom::listen_opts(&paper, "pointerdown", true, false, move |event| {
			if st.editor.borrow().is_none() {
				st.take_over();
				return;
			}
			st.hand_over();
			let on_canvas = event
				.target()
				.and_then(|t| t.dyn_into::<HtmlCanvasElement>().ok())
				.is_some();
			if !on_canvas && let Some(ed) = st.editor.borrow().clone() {
				event.prevent_default();
				ed.caret_to_end();
				ed.focus();
			}
		});
	}

	{
		let paper_scroll = paper.clone();
		let el_scroll = editor_el.clone();
		let scrolled = Cell::new(false);
		dom::listen_opts(&editor_el, "scroll", false, true, move |_| {
			let next = el_scroll.scroll_top() > 1;
			if next != scrolled.get() {
				scrolled.set(next);
				if next {
					let _ = paper_scroll.set_attribute("data-scrolled", "");
				} else {
					let _ = paper_scroll.remove_attribute("data-scrolled");
				}
			}
		});
	}

	let loads_itself = !dom::prefers_reduced_motion() && !saves_data();
	let st_vis = state.clone();
	dom::track_visibility(&root, move |visible| {
		st_vis.on_screen.set(visible);
		st_vis.show_ghost_caret();
		if visible && loads_itself && !st_vis.waiting.get() && st_vis.editor.borrow().is_none() {
			st_vis.waiting.set(true);
			let st_settle = st_vis.clone();
			dom::when_scroll_settles(300, move || {
				st_settle.waiting.set(false);
				if st_settle.on_screen.get() {
					st_settle.ensure_loaded(false);
				}
			});
		}
	});
}
