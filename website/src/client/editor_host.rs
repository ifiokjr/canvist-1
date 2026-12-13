//! Pure-Rust `wasm32` Canvas2D Canvist editor host over `canvist_headless` +
//! `canvist_layout`. Powers both the landing page's `EveryPixel` live editor
//! and `/playground`'s multi-extension + multi-peer CRDT editor canvases.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use canvist_headless::Doc;
use canvist_headless::Engine;
use canvist_headless::Format;
use canvist_headless::canvist_core::Caret as CoreCaret;
use canvist_headless::canvist_core::KeyPress;
use canvist_headless::canvist_core::LineEdge;
use canvist_headless::canvist_core::LineNavigator;
use canvist_headless::canvist_core::Modifiers;
use canvist_headless::canvist_core::NavigationError;
use canvist_headless::canvist_core::Platform;
use canvist_headless::canvist_core::VerticalDirection;
use canvist_headless::canvist_core::VerticalMotion;
use canvist_headless::canvist_extensions::StarterKitHandles;
use canvist_headless::canvist_model::Document;
use canvist_headless::canvist_model::Point;
use canvist_headless::canvist_model::Selection;
use canvist_layout::Caret;
use canvist_layout::Color;
use canvist_layout::DecorationKind;
use canvist_layout::DisplayItem;
use canvist_layout::DisplayList;
use canvist_layout::DisplayOptions;
use canvist_layout::DocumentLayout;
use canvist_layout::FontMetrics;
use canvist_layout::LayoutOptions;
use canvist_layout::MeasureBatch;
use canvist_layout::MeasureOutput;
use canvist_layout::Rect;
use canvist_layout::SlotKind;
use canvist_layout::StarterKitOptions;
use canvist_layout::TextMeasurer;
use canvist_layout::Theme;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::CanvasRenderingContext2d;
use web_sys::ClipboardEvent;
use web_sys::ContextAttributes2d;
use web_sys::HtmlCanvasElement;
use web_sys::HtmlElement;
use web_sys::HtmlTextAreaElement;
use web_sys::InputEvent;
use web_sys::KeyboardEvent;
use web_sys::PointerEvent;
use web_sys::ResizeObserver;

use crate::client::dom;

/// Adapter letting `canvist_core` query `DocumentLayout` for visual line motion
/// without overlapping borrows against `Doc`.
struct HostLines<'a> {
	layout: &'a mut DocumentLayout,
	measurer: &'a mut dyn TextMeasurer,
}

impl LineNavigator for HostLines<'_> {
	fn vertical(
		&mut self,
		doc: &Document,
		from: CoreCaret,
		direction: VerticalDirection,
		goal_x: Option<f32>,
	) -> Result<Option<VerticalMotion>, NavigationError> {
		let mut navigator = self.layout.navigator(doc, self.measurer);
		LineNavigator::vertical(&mut navigator, doc, from, direction, goal_x)
	}

	fn line_edge(
		&mut self,
		doc: &Document,
		at: CoreCaret,
		edge: LineEdge,
	) -> Result<CoreCaret, NavigationError> {
		let mut navigator = self.layout.navigator(doc, self.measurer);
		LineNavigator::line_edge(&mut navigator, doc, at, edge)
	}
}

/// Browser Canvas2D text measurer implementing `canvist_layout::TextMeasurer`
/// natively in Rust with zero JS bridge overhead.
struct BrowserMeasurer {
	ctx: CanvasRenderingContext2d,
	last_font: String,
}

impl BrowserMeasurer {
	fn new() -> Option<Self> {
		let doc = dom::document()?;
		let canvas = doc
			.create_element("canvas")
			.ok()?
			.dyn_into::<HtmlCanvasElement>()
			.ok()?;
		let ctx = canvas
			.get_context("2d")
			.ok()??
			.dyn_into::<CanvasRenderingContext2d>()
			.ok()?;
		Some(Self {
			ctx,
			last_font: String::new(),
		})
	}

	fn use_font(&mut self, css: &str) {
		if self.last_font != css {
			self.ctx.set_font(css);
			self.last_font.clear();
			self.last_font.push_str(css);
		}
	}
}

impl TextMeasurer for BrowserMeasurer {
	fn measure(&mut self, batch: &MeasureBatch<'_>, out: &mut MeasureOutput) {
		for &font_id in batch.metrics {
			let Some(spec) = batch.font(font_id) else {
				out.metrics.push(FontMetrics {
					ascent: 13.0,
					descent: 4.0,
				});
				continue;
			};
			let css = spec.css();
			self.use_font(&css);
			let fallback_ascent = spec.size * 0.85;
			let fallback_descent = spec.size * 0.25;
			if let Ok(tm) = self.ctx.measure_text("Mg") {
				let ascent = tm.font_bounding_box_ascent();
				let descent = tm.font_bounding_box_descent();
				if ascent.is_finite() && descent.is_finite() && ascent > 0.0 {
					out.metrics.push(FontMetrics {
						ascent: ascent as f32,
						descent: descent.max(0.0) as f32,
					});
				} else {
					out.metrics.push(FontMetrics {
						ascent: fallback_ascent,
						descent: fallback_descent,
					});
				}
			} else {
				out.metrics.push(FontMetrics {
					ascent: fallback_ascent,
					descent: fallback_descent,
				});
			}
		}

		for seg in batch.segments {
			let Some(spec) = batch.font(seg.font) else {
				for _ in seg.text.chars() {
					out.advances.push(8.0);
				}
				continue;
			};
			let css = spec.css();
			self.use_font(&css);

			let mut prev_w = 0.0_f64;
			for (idx, ch) in seg.text.char_indices() {
				let end = idx + ch.len_utf8();
				let w = self
					.ctx
					.measure_text(&seg.text[..end])
					.map_or(prev_w + f64::from(spec.size) * 0.5, |m| m.width());
				let adv = (w - prev_w).max(0.0) as f32;
				out.advances.push(adv);
				prev_w = w;
			}
		}
	}
}

/// Configuration for mounting a [`CanvasEditorHost`].
pub struct EditorConfig {
	pub extensions: Vec<String>,
	pub theme_json: String,
	pub markdown: String,
	pub client_id: u32,
	pub aria_label: String,
	pub min_height: f32,
	pub collab_client_id: Option<u64>,
	pub initial_crdt_state: Option<Vec<u8>>,
}

enum HostEngine {
	Starter(Engine<StarterKitHandles>),
	Named(Engine),
}

impl HostEngine {
	fn parse(&self, format: Format, input: &str) -> Result<Doc, canvist_headless::HeadlessError> {
		match self {
			Self::Starter(e) => e.parse(format, input),
			Self::Named(e) => e.parse(format, input),
		}
	}

	fn load_state(
		&self,
		state: &[u8],
		client_id: u64,
	) -> Result<Doc, canvist_headless::HeadlessError> {
		match self {
			Self::Starter(e) => e.from_state(state, client_id),
			Self::Named(e) => e.from_state(state, client_id),
		}
	}
}

type KeydownHandler = Rc<dyn Fn(&KeyboardEvent)>;

#[allow(
	clippy::struct_excessive_bools,
	reason = "distinct editor interaction flags"
)]
struct EditorInner {
	container: HtmlElement,
	canvas: HtmlCanvasElement,
	ctx: CanvasRenderingContext2d,
	textarea: HtmlTextAreaElement,
	engine: HostEngine,
	doc: Doc,
	theme: Arc<Theme>,
	layout: DocumentLayout,
	measurer: BrowserMeasurer,
	width: f32,
	min_height: f32,
	dpr: f32,
	focused: bool,
	force_caret: bool,
	caret_on: bool,
	composing: bool,
	drag_anchor: Option<Point>,
	on_change: Option<Rc<dyn Fn()>>,
	on_keydown: Option<KeydownHandler>,
	blink_interval: i32,
}

/// Handle to a live pure-Rust Canvas2D Canvist editor instance.
#[derive(Clone)]
pub struct CanvasEditorHost {
	inner: Rc<RefCell<EditorInner>>,
}

impl CanvasEditorHost {
	/// Mounts a Canvist Canvas2D editor inside `container`, replacing its children.
	pub fn mount(container: &HtmlElement, config: &EditorConfig) -> Result<Self, String> {
		let doc_dom = dom::document().ok_or_else(|| "no document".to_owned())?;
		let platform = detect_platform();
		let engine = if config.extensions.is_empty() {
			HostEngine::Starter(
				Engine::starter_kit()
					.with_client(config.client_id)
					.with_platform(platform),
			)
		} else {
			HostEngine::Named(
				Engine::named(&config.extensions)
					.map_err(|err| format!("failed to build engine: {err}"))?
					.with_client(config.client_id)
					.with_platform(platform),
			)
		};

		let mut doc = if let Some(ref state_bytes) = config.initial_crdt_state {
			let peer_id = config
				.collab_client_id
				.unwrap_or(u64::from(config.client_id));
			engine
				.load_state(state_bytes, peer_id)
				.map_err(|err| format!("failed to load collab state: {err}"))?
		} else {
			let mut parsed = engine
				.parse(Format::Markdown, &config.markdown)
				.map_err(|err| format!("failed to parse markdown: {err}"))?;
			if let Some(peer_id) = config.collab_client_id {
				let _ = parsed.share(peer_id);
			}
			parsed
		};

		let theme = build_theme(&config.theme_json)?;
		let measurer = BrowserMeasurer::new().ok_or_else(|| "cannot create measurer".to_owned())?;

		let wrapper = doc_dom
			.create_element("div")
			.map_err(|_| "failed to create wrapper".to_owned())?
			.dyn_into::<HtmlElement>()
			.map_err(|_| "wrapper cast failed".to_owned())?;
		wrapper.set_class_name("cv-host");
		let _ = wrapper.style().set_property("position", "relative");
		let _ = wrapper.style().set_property("width", "100%");

		let canvas = doc_dom
			.create_element("canvas")
			.map_err(|_| "failed to create canvas".to_owned())?
			.dyn_into::<HtmlCanvasElement>()
			.map_err(|_| "canvas cast failed".to_owned())?;
		canvas.set_class_name("cv-canvas");
		canvas.set_tab_index(0);
		let _ = canvas.set_attribute("role", "textbox");
		let _ = canvas.set_attribute("aria-multiline", "true");
		let _ = canvas.set_attribute("aria-label", &config.aria_label);
		let _ = canvas.style().set_property("display", "block");
		let _ = canvas.style().set_property("width", "100%");
		let _ = canvas.style().set_property("cursor", "text");
		let _ = canvas.style().set_property("touch-action", "pan-y");

		let attrs = ContextAttributes2d::new();
		attrs.set_alpha(false);
		let ctx = canvas
			.get_context_with_context_options("2d", &attrs)
			.map_err(|_| "2d context error".to_owned())?
			.ok_or_else(|| "no 2d context".to_owned())?
			.dyn_into::<CanvasRenderingContext2d>()
			.map_err(|_| "2d context cast failed".to_owned())?;

		// Visually hidden textarea captures keyboard, IME, and paste reliably across browsers.
		let textarea = doc_dom
			.create_element("textarea")
			.map_err(|_| "failed to create textarea".to_owned())?
			.dyn_into::<HtmlTextAreaElement>()
			.map_err(|_| "textarea cast failed".to_owned())?;
		textarea.set_tab_index(-1);
		let _ = textarea.set_attribute("aria-hidden", "true");
		let _ = textarea.set_attribute("autocomplete", "off");
		let _ = textarea.set_attribute("autocorrect", "off");
		let _ = textarea.set_attribute("autocapitalize", "off");
		let _ = textarea.set_attribute("spellcheck", "false");
		let _ = textarea.style().set_property("position", "absolute");
		let _ = textarea.style().set_property("top", "0");
		let _ = textarea.style().set_property("left", "0");
		let _ = textarea.style().set_property("width", "1px");
		let _ = textarea.style().set_property("height", "1px");
		let _ = textarea.style().set_property("opacity", "0");
		let _ = textarea.style().set_property("pointer-events", "none");
		let _ = textarea.style().set_property("padding", "0");
		let _ = textarea.style().set_property("border", "0");
		let _ = textarea.style().set_property("resize", "none");

		let _ = wrapper.append_child(&canvas);
		let _ = wrapper.append_child(&textarea);
		container.set_inner_html("");
		let _ = container.append_child(&wrapper);

		let width = container.get_bounding_client_rect().width().max(240.0) as f32;
		let dpr = dom::window().map_or(1.0, |w| w.device_pixel_ratio().clamp(1.0, 3.0)) as f32;
		let layout = DocumentLayout::new(doc.document(), theme.clone(), LayoutOptions::new(width));

		doc.record_commits();

		let inner = Rc::new(RefCell::new(EditorInner {
			container: container.clone(),
			canvas: canvas.clone(),
			ctx,
			textarea: textarea.clone(),
			engine,
			doc,
			theme,
			layout,
			measurer,
			width,
			min_height: config.min_height,
			dpr,
			focused: false,
			force_caret: false,
			caret_on: true,
			composing: false,
			drag_anchor: None,
			on_change: None,
			on_keydown: None,
			blink_interval: 0,
		}));

		let host = Self {
			inner: inner.clone(),
		};
		host.wire_events(container, &canvas, &textarea);
		host.render_now();
		Ok(host)
	}

	fn wire_events(
		&self,
		container: &HtmlElement,
		canvas: &HtmlCanvasElement,
		textarea: &HtmlTextAreaElement,
	) {
		// ResizeObserver keeps layout width matched to container.
		{
			let host = self.clone();
			let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |_: js_sys::Array| {
				host.sync_size();
			});
			if let Ok(observer) = ResizeObserver::new(cb.as_ref().unchecked_ref()) {
				observer.observe(container);
				std::mem::forget(observer);
			}
			cb.forget();
		}

		// Caret blink interval (530ms).
		if let Some(win) = dom::window() {
			let host = self.clone();
			let cb = Closure::<dyn FnMut()>::new(move || {
				let should_paint = {
					let mut st = host.inner.borrow_mut();
					if st.focused || st.force_caret {
						st.caret_on = !st.caret_on;
						true
					} else {
						false
					}
				};
				if should_paint {
					host.render_now();
				}
			});
			if let Ok(id) = win.set_interval_with_callback_and_timeout_and_arguments_0(
				cb.as_ref().unchecked_ref(),
				530,
			) {
				self.inner.borrow_mut().blink_interval = id;
			}
			cb.forget();
		}

		// Focus canvas -> focus hidden textarea so typing works seamlessly.
		{
			let host = self.clone();
			let ta = textarea.clone();
			dom::listen(canvas, "focus", move |_| {
				let _ = ta.focus();
				host.set_focused(true);
			});
		}
		{
			let host = self.clone();
			dom::listen(textarea, "focus", move |_| {
				host.set_focused(true);
			});
		}
		{
			let host = self.clone();
			dom::listen(textarea, "blur", move |_| {
				host.set_focused(false);
			});
		}

		// Pointer selection on canvas.
		{
			let host = self.clone();
			let ta = textarea.clone();
			dom::listen(canvas, "pointerdown", move |event| {
				let Ok(pe) = event.dyn_into::<PointerEvent>() else {
					return;
				};
				if pe.button() != 0 {
					return;
				}
				pe.prevent_default();
				let _ = ta.focus();
				let (x, y) = {
					let st = host.inner.borrow();
					let rect = st.canvas.get_bounding_client_rect();
					(
						(f64::from(pe.client_x()) - rect.left()) as f32,
						(f64::from(pe.client_y()) - rect.top()) as f32,
					)
				};
				host.handle_pointer_down(x, y, pe.shift_key(), pe.detail().max(1) as u32);
			});
		}
		{
			let host = self.clone();
			dom::listen(canvas, "pointermove", move |event| {
				let Ok(pe) = event.dyn_into::<PointerEvent>() else {
					return;
				};
				if pe.buttons() & 1 == 0 {
					return;
				}
				let (x, y) = {
					let st = host.inner.borrow();
					if st.drag_anchor.is_none() {
						return;
					}
					let rect = st.canvas.get_bounding_client_rect();
					(
						(f64::from(pe.client_x()) - rect.left()) as f32,
						(f64::from(pe.client_y()) - rect.top()) as f32,
					)
				};
				host.handle_pointer_move(x, y);
			});
		}
		if let Some(win) = dom::window() {
			let host = self.clone();
			dom::listen(&win, "pointerup", move |_| {
				host.inner.borrow_mut().drag_anchor = None;
			});
		}

		// Keyboard events on hidden textarea.
		{
			let host = self.clone();
			dom::listen(textarea, "keydown", move |event| {
				let Ok(ke) = event.dyn_into::<KeyboardEvent>() else {
					return;
				};
				let keydown_cb = host.inner.borrow().on_keydown.clone();
				if let Some(cb) = keydown_cb {
					cb(&ke);
				}
				if ke.is_composing() {
					return;
				}
				let key = ke.key();
				let mods = Modifiers {
					shift: ke.shift_key(),
					ctrl: ke.ctrl_key(),
					alt: ke.alt_key(),
					meta: ke.meta_key(),
				};

				// Select all (`Mod-a`).
				if (mods.ctrl || mods.meta) && !mods.alt && key.eq_ignore_ascii_case("a") {
					ke.prevent_default();
					let _ = host.inner.borrow_mut().doc.select_all();
					host.reset_blink_and_render(false);
					return;
				}

				// Let copy/cut/paste reach browser clipboard events.
				if (mods.ctrl || mods.meta)
					&& !mods.alt
					&& matches!(key.as_str(), "c" | "C" | "x" | "X" | "v" | "V")
				{
					return;
				}

				// Route control keys & shortcuts to Canvist keymap.
				let is_special = mods.ctrl || mods.meta || mods.alt || key.chars().count() > 1;
				if is_special {
					let handled = host.handle_key_press(&key, mods);
					if handled {
						ke.prevent_default();
					}
				}
			});
		}

		// Text input & IME composition.
		{
			let host = self.clone();
			let ta = textarea.clone();
			dom::listen(textarea, "compositionstart", move |_| {
				host.inner.borrow_mut().composing = true;
				ta.set_value("");
			});
		}
		{
			let host = self.clone();
			let ta = textarea.clone();
			dom::listen(textarea, "compositionend", move |_| {
				let text = ta.value();
				ta.set_value("");
				host.inner.borrow_mut().composing = false;
				if !text.is_empty() {
					host.insert_text(&text);
				}
			});
		}
		{
			let host = self.clone();
			let ta = textarea.clone();
			dom::listen(textarea, "input", move |event| {
				if host.inner.borrow().composing {
					return;
				}
				let input_type = event
					.dyn_ref::<InputEvent>()
					.map(InputEvent::input_type)
					.unwrap_or_default();
				let text = ta.value();
				ta.set_value("");
				if input_type == "insertLineBreak" || input_type == "insertParagraph" {
					host.handle_key_press("Enter", Modifiers::default());
				} else if input_type == "deleteContentBackward" {
					host.handle_key_press("Backspace", Modifiers::default());
				} else if !text.is_empty() {
					host.insert_text(&text);
				}
			});
		}

		// Paste & Copy.
		{
			let host = self.clone();
			dom::listen(textarea, "paste", move |event| {
				let Ok(ce) = event.dyn_into::<ClipboardEvent>() else {
					return;
				};
				if let Some(dt) = ce.clipboard_data()
					&& let Ok(text) = dt.get_data("text/plain")
					&& !text.is_empty()
				{
					ce.prevent_default();
					host.insert_text(&text);
				}
			});
		}
		{
			let host = self.clone();
			dom::listen(textarea, "copy", move |event| {
				let Ok(ce) = event.dyn_into::<ClipboardEvent>() else {
					return;
				};
				let text = host.selected_plain_text();
				if !text.is_empty()
					&& let Some(dt) = ce.clipboard_data()
				{
					ce.prevent_default();
					let _ = dt.set_data("text/plain", &text);
				}
			});
		}
	}

	/// Registers a callback fired whenever the document changes.
	pub fn set_on_change(&self, cb: impl Fn() + 'static) {
		self.inner.borrow_mut().on_change = Some(Rc::new(cb));
	}

	/// Registers a capture callback fired on every `keydown`.
	pub fn set_on_keydown(&self, cb: impl Fn(&KeyboardEvent) + 'static) {
		self.inner.borrow_mut().on_keydown = Some(Rc::new(cb));
	}

	/// Focuses the editor's hidden input so typing immediately enters this editor.
	pub fn focus(&self) {
		let ta = self.inner.borrow().textarea.clone();
		let _ = ta.focus();
		self.set_focused(true);
	}

	/// Sets focused state.
	pub fn set_focused(&self, focused: bool) {
		{
			let mut st = self.inner.borrow_mut();
			st.focused = focused;
			st.caret_on = true;
		}
		self.render_now();
	}

	/// Forces the caret to show/blink (used during ghost typing before user focus).
	pub fn show_caret(&self, show: bool) {
		{
			let mut st = self.inner.borrow_mut();
			st.force_caret = show;
			st.caret_on = show;
		}
		self.render_now();
	}

	/// Moves the caret to the very end of the document.
	pub fn caret_to_end(&self) {
		let changed = {
			let mut st = self.inner.borrow_mut();
			let doc = st.doc.document();
			if let Some(last_point) = last_text_point(doc) {
				st.doc.select(Selection::caret(last_point)).is_ok()
			} else {
				false
			}
		};
		if changed {
			self.reset_blink_and_render(false);
		}
	}

	/// Places the caret immediately after the first occurrence of `phrase` in the document.
	pub fn caret_after_phrase(&self, phrase: &str) {
		let changed = {
			let mut st = self.inner.borrow_mut();
			let found = find_phrase_end(st.doc.document(), phrase);
			if let Some(pt) = found {
				st.doc.select(Selection::caret(pt)).is_ok()
			} else {
				false
			}
		};
		if changed {
			self.reset_blink_and_render(false);
		}
	}

	/// Inserts `text` at the current selection (running Markdown input rules).
	pub fn insert_text(&self, text: &str) {
		let changed = {
			let mut st = self.inner.borrow_mut();
			let ok = st.doc.insert_text(text).unwrap_or(false);
			if ok {
				apply_recorded_commits(&mut st);
			}
			ok
		};
		self.reset_blink_and_render(changed);
	}

	/// Executes a named Canvist command (e.g. `"toggleBold"`, `"toggleHeading"`).
	pub fn run_command(&self, name: &str, args: &serde_json::Value) -> bool {
		let changed = {
			let mut st = self.inner.borrow_mut();
			let ok = st.doc.run_named(name, args).unwrap_or(false);
			if ok {
				apply_recorded_commits(&mut st);
			}
			ok
		};
		self.reset_blink_and_render(changed);
		changed
	}

	/// Evaluates a boolean Canvist query (e.g. `"isBold"`).
	pub fn query_bool(&self, name: &str, args: &serde_json::Value) -> bool {
		let st = self.inner.borrow();
		st.doc
			.query(name, args)
			.ok()
			.and_then(|v| v.as_bool())
			.unwrap_or(false)
	}

	/// Exports the document as `Format::Html`, `Format::Markdown`, or `Format::Json`.
	pub fn export(&self, format: Format) -> String {
		self.inner.borrow().doc.export(format)
	}

	/// Loads new Markdown into this editor.
	pub fn load_markdown(&self, md: &str) {
		{
			let mut st = self.inner.borrow_mut();
			if let Ok(mut parsed) = st.engine.parse(Format::Markdown, md) {
				let () = parsed.record_commits();
				st.doc = parsed;
				let width = st.width;
				let theme = st.theme.clone();
				st.layout =
					DocumentLayout::new(st.doc.document(), theme, LayoutOptions::new(width));
			}
		}
		self.reset_blink_and_render(true);
	}

	/// Hot-swaps the light/dark theme JSON without losing document state or selection.
	pub fn set_theme_json(&self, theme_json: &str) {
		if let Ok(theme) = build_theme(theme_json) {
			{
				let mut st = self.inner.borrow_mut();
				st.theme = theme.clone();
				let width = st.width;
				st.layout =
					DocumentLayout::new(st.doc.document(), theme, LayoutOptions::new(width));
			}
			self.render_now();
		}
	}

	/// Takes pending CRDT updates since the last call (when collaboration is active).
	pub fn take_updates(&self) -> Vec<Vec<u8>> {
		self.inner
			.borrow_mut()
			.doc
			.take_updates()
			.unwrap_or_default()
	}

	/// Applies a remote CRDT update from another peer and repaints.
	pub fn apply_update(&self, update: &[u8]) -> bool {
		let changed = {
			let mut st = self.inner.borrow_mut();
			let ok = st.doc.apply_update(update).unwrap_or(false);
			if ok {
				let width = st.width;
				let theme = st.theme.clone();
				st.layout =
					DocumentLayout::new(st.doc.document(), theme, LayoutOptions::new(width));
			}
			ok
		};
		if changed {
			self.render_now();
		}
		changed
	}

	/// Encodes the full CRDT document state so a newly added peer can join seamlessly.
	pub fn encode_state(&self) -> Option<Vec<u8>> {
		self.inner.borrow().doc.encode_state().ok()
	}

	fn handle_key_press(&self, key: &str, modifiers: Modifiers) -> bool {
		let press = KeyPress::new(key, modifiers);
		let now_ms = dom::window()
			.and_then(|w| w.performance())
			.map_or(0.0, |p| p.now())
			.max(0.0);
		let now = Duration::from_secs_f64(now_ms / 1000.0);
		let changed = {
			let mut st = self.inner.borrow_mut();
			let handled = if let Some(redo) = st.doc.shared_history_key(press) {
				st.doc
					.history_step(redo)
					.ok()
					.flatten()
					.is_some_and(|u| u.doc_changed() || u.selection_changed())
			} else {
				let EditorInner {
					doc,
					layout,
					measurer,
					..
				} = &mut *st;
				let mut lines = HostLines { layout, measurer };
				doc.edit(now, &mut lines, |editor, env| editor.handle_key(press, env))
					.ok()
					.flatten()
					.is_some_and(|u| u.doc_changed() || u.selection_changed())
			};
			if handled {
				apply_recorded_commits(&mut st);
			}
			handled
		};
		if changed {
			self.reset_blink_and_render(true);
		}
		changed
	}

	fn handle_pointer_down(&self, x: f32, y: f32, extend: bool, clicks: u32) {
		let changed = {
			let mut st = self.inner.borrow_mut();
			let Some(caret) = st.layout.hit_test(x, y) else {
				return;
			};
			let pt = caret.point;
			if extend {
				let anchor = match st.doc.selection() {
					Selection::Text { anchor, .. } => anchor,
					Selection::Blocks { .. } => pt,
				};
				st.drag_anchor = Some(anchor);
				st.doc.select(Selection::text(anchor, pt)).is_ok()
			} else if clicks >= 3 {
				// Select whole block.
				let len = st
					.doc
					.document()
					.inline(pt.block)
					.map_or(0, |t| t.as_str().len() as u32);
				let start = Point::new(pt.block, 0);
				let end = Point::new(pt.block, len);
				st.drag_anchor = Some(start);
				st.doc.select(Selection::text(start, end)).is_ok()
			} else if clicks == 2 {
				// Select word around offset.
				let (start, end) = word_bounds(st.doc.document(), pt);
				st.drag_anchor = Some(start);
				st.doc.select(Selection::text(start, end)).is_ok()
			} else {
				st.drag_anchor = Some(pt);
				st.doc.select(Selection::caret(pt)).is_ok()
			}
		};
		if changed {
			self.reset_blink_and_render(false);
		}
	}

	fn handle_pointer_move(&self, x: f32, y: f32) {
		let changed = {
			let mut st = self.inner.borrow_mut();
			let Some(anchor) = st.drag_anchor else {
				return;
			};
			let Some(caret) = st.layout.hit_test(x, y) else {
				return;
			};
			st.doc.select(Selection::text(anchor, caret.point)).is_ok()
		};
		if changed {
			self.reset_blink_and_render(false);
		}
	}

	fn selected_plain_text(&self) -> String {
		let st = self.inner.borrow();
		let Selection::Text { anchor, head } = st.doc.selection() else {
			return String::new();
		};
		if anchor == head {
			return String::new();
		}
		if anchor.block == head.block
			&& let Some(inline) = st.doc.document().inline(anchor.block)
		{
			let s = inline.as_str();
			let a = (anchor.offset as usize).min(s.len());
			let b = (head.offset as usize).min(s.len());
			let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
			if s.is_char_boundary(lo) && s.is_char_boundary(hi) {
				return s[lo..hi].to_owned();
			}
		}
		st.doc.export(Format::Text)
	}

	fn sync_size(&self) {
		let changed = {
			let mut st = self.inner.borrow_mut();
			let next_w = st.container.get_bounding_client_rect().width().max(240.0) as f32;
			let next_dpr =
				dom::window().map_or(1.0, |w| w.device_pixel_ratio().clamp(1.0, 3.0)) as f32;
			if (next_w - st.width).abs() > 0.5 || (next_dpr - st.dpr).abs() > 0.01 {
				st.width = next_w;
				st.dpr = next_dpr;
				let EditorInner { doc, layout, .. } = &mut *st;
				layout.set_width(doc.document(), next_w);
				true
			} else {
				false
			}
		};
		if changed {
			self.render_now();
		}
	}

	fn reset_blink_and_render(&self, notify_change: bool) {
		let cb = {
			let mut st = self.inner.borrow_mut();
			st.caret_on = true;
			if notify_change {
				st.on_change.clone()
			} else {
				None
			}
		};
		self.render_now();
		if let Some(f) = cb {
			f();
		}
	}

	/// Lays out the document and paints the full Canvas2D frame.
	pub fn render_now(&self) {
		let mut st = self.inner.borrow_mut();
		let EditorInner {
			canvas,
			ctx,
			doc,
			theme,
			layout,
			measurer,
			width,
			min_height,
			dpr,
			focused,
			force_caret,
			caret_on,
			..
		} = &mut *st;

		let _ = layout.ensure(doc.document(), measurer, 0.0, 100_000.0);
		let doc_h = layout.height().max(*min_height);
		let css_w = width.max(1.0);
		let css_h = doc_h.max(1.0);
		let px_w = (css_w * *dpr).round().max(1.0) as u32;
		let px_h = (css_h * *dpr).round().max(1.0) as u32;

		if canvas.width() != px_w || canvas.height() != px_h {
			canvas.set_width(px_w);
			canvas.set_height(px_h);
		}
		let _ = canvas
			.style()
			.set_property("height", &format!("{css_h:.1}px"));

		let sel = doc.selection();
		let (selection_opt, caret_opt) = match sel {
			Selection::Text { anchor, head } if anchor == head => {
				let caret = ((*focused || *force_caret) && *caret_on).then(|| Caret::new(head));
				(None, caret)
			}
			Selection::Text { .. } | Selection::Blocks { .. } => (Some(sel), None),
		};

		let opts = DisplayOptions {
			top: 0.0,
			bottom: css_h + 64.0,
			selection: selection_opt,
			caret: caret_opt,
			highlights: Vec::new(),
			placeholders: Vec::new(),
			time: None,
			settling: Vec::new(),
		};
		let list = layout.display_list(&opts);
		let bg = theme.chrome().background;
		paint_display_list(ctx, &list, css_w, css_h, *dpr, bg);
	}
}

fn build_theme(theme_json: &str) -> Result<Arc<Theme>, String> {
	let val: serde_json::Value =
		serde_json::from_str(theme_json).map_err(|err| format!("invalid theme json: {err}"))?;
	let opts = StarterKitOptions::from_json(&val)?;
	Ok(Arc::new(Theme::starter_kit_with(&opts)))
}

fn apply_recorded_commits(st: &mut EditorInner) {
	let commits = st.doc.take_commits();
	if commits.is_empty() {
		let width = st.width;
		let theme = st.theme.clone();
		st.layout = DocumentLayout::new(st.doc.document(), theme, LayoutOptions::new(width));
		return;
	}
	for commit in &commits {
		let _ = st.layout.apply(st.doc.document(), commit);
	}
}

fn paint_display_list(
	ctx: &CanvasRenderingContext2d,
	list: &DisplayList,
	css_w: f32,
	css_h: f32,
	dpr: f32,
	background: Color,
) {
	let scale = f64::from(dpr);
	let _ = ctx.set_transform(scale, 0.0, 0.0, scale, 0.0, 0.0);
	ctx.set_text_align("left");
	ctx.set_text_baseline("alphabetic");

	ctx.set_fill_style_str(&background.to_string());
	ctx.fill_rect(0.0, 0.0, f64::from(css_w) + 2.0, f64::from(css_h) + 2.0);

	for item in &list.items {
		match item {
			DisplayItem::Rect {
				rect,
				color,
				radius,
				..
			} => {
				ctx.set_fill_style_str(&color.to_string());
				fill_rounded_rect(ctx, *rect, *radius);
			}
			DisplayItem::Text(run) => {
				if let Some(spec) = list.fonts.get(run.font.index()) {
					ctx.set_font(&spec.css());
				}
				ctx.set_fill_style_str(&run.color.to_string());
				let start = run.range.start as usize;
				let end = run.range.end as usize;
				if start <= end && end <= run.source.len() {
					let slice = &run.source[start..end];
					let _ = ctx.fill_text(slice, f64::from(run.x), f64::from(run.baseline));
				}
			}
			DisplayItem::Decoration {
				kind,
				x,
				y,
				width,
				thickness,
				color,
				..
			} => {
				ctx.set_fill_style_str(&color.to_string());
				if matches!(kind, DecorationKind::Squiggle) {
					ctx.set_stroke_style_str(&color.to_string());
					ctx.set_line_width(f64::from(*thickness));
					ctx.begin_path();
					let amp = f64::from(*thickness) * 1.5;
					let step = (amp * 2.0).max(2.0);
					let mut cx = f64::from(*x);
					let end_x = f64::from(*x + *width);
					let cy = f64::from(*y);
					ctx.move_to(cx, cy);
					let mut dir = 1.0_f64;
					while cx < end_x {
						let nx = (cx + step).min(end_x);
						ctx.line_to(nx, cy + dir * amp);
						dir = -dir;
						cx = nx;
					}
					ctx.stroke();
				} else {
					ctx.fill_rect(
						f64::from(*x),
						f64::from(*y - *thickness / 2.0),
						f64::from(*width),
						f64::from(*thickness),
					);
				}
			}
			DisplayItem::Stroke {
				points,
				width,
				color,
				..
			} => {
				let pts = list.stroke_points(points);
				if pts.len() >= 4 {
					ctx.set_stroke_style_str(&color.to_string());
					ctx.set_line_width(f64::from(*width));
					ctx.set_line_cap("round");
					ctx.set_line_join("round");
					ctx.begin_path();
					ctx.move_to(f64::from(pts[0]), f64::from(pts[1]));
					for pair in pts[2..].chunks_exact(2) {
						ctx.line_to(f64::from(pair[0]), f64::from(pair[1]));
					}
					ctx.stroke();
				}
			}
			DisplayItem::Slot { kind, rect, .. } => {
				if let SlotKind::Checkbox { checked } = kind {
					if *checked {
						ctx.set_fill_style_str("#2e2b29");
						fill_rounded_rect(ctx, *rect, 3.0);
						ctx.set_stroke_style_str("#ffffff");
						ctx.set_line_width(1.6);
						ctx.begin_path();
						ctx.move_to(
							f64::from(rect.x + rect.width * 0.24),
							f64::from(rect.y + rect.height * 0.52),
						);
						ctx.line_to(
							f64::from(rect.x + rect.width * 0.44),
							f64::from(rect.y + rect.height * 0.72),
						);
						ctx.line_to(
							f64::from(rect.x + rect.width * 0.78),
							f64::from(rect.y + rect.height * 0.30),
						);
						ctx.stroke();
					} else {
						ctx.set_stroke_style_str("#8a8580");
						ctx.set_line_width(1.4);
						ctx.stroke_rect(
							f64::from(rect.x) + 0.7,
							f64::from(rect.y) + 0.7,
							f64::from(rect.width) - 1.4,
							f64::from(rect.height) - 1.4,
						);
					}
				} else {
					ctx.set_stroke_style_str("#8a8580");
					ctx.set_line_width(1.0);
					ctx.stroke_rect(
						f64::from(rect.x),
						f64::from(rect.y),
						f64::from(rect.width),
						f64::from(rect.height),
					);
				}
			}
		}
	}
}

fn fill_rounded_rect(ctx: &CanvasRenderingContext2d, rect: Rect, radius: f32) {
	let left = f64::from(rect.x);
	let top = f64::from(rect.y);
	let width = f64::from(rect.width);
	let height = f64::from(rect.height);
	if radius <= 0.1 || width <= 0.0 || height <= 0.0 {
		ctx.fill_rect(left, top, width, height);
		return;
	}
	let rad = f64::from(radius).min(width / 2.0).min(height / 2.0);
	ctx.begin_path();
	ctx.move_to(left + rad, top);
	ctx.line_to(left + width - rad, top);
	let _ = ctx.arc_to(left + width, top, left + width, top + rad, rad);
	ctx.line_to(left + width, top + height - rad);
	let _ = ctx.arc_to(
		left + width,
		top + height,
		left + width - rad,
		top + height,
		rad,
	);
	ctx.line_to(left + rad, top + height);
	let _ = ctx.arc_to(left, top + height, left, top + height - rad, rad);
	ctx.line_to(left, top + rad);
	let _ = ctx.arc_to(left, top, left + rad, top, rad);
	ctx.close_path();
	ctx.fill();
}

fn detect_platform() -> Platform {
	let is_mac = dom::window()
		.and_then(|w| w.navigator().platform().ok())
		.is_some_and(|p| p.to_ascii_lowercase().contains("mac"));
	if is_mac {
		Platform::Apple
	} else {
		Platform::Other
	}
}

fn last_text_point(doc: &Document) -> Option<Point> {
	fn walk(
		doc: &Document,
		parent: Option<canvist_headless::canvist_model::BlockId>,
	) -> Option<Point> {
		let mut last = None;
		for &block in doc.children(parent) {
			if let Some(inline) = doc.inline(block) {
				last = Some(Point::new(block, inline.as_str().len() as u32));
			}
			if let Some(nested) = walk(doc, Some(block)) {
				last = Some(nested);
			}
		}
		last
	}
	walk(doc, None)
}

fn find_phrase_end(doc: &Document, phrase: &str) -> Option<Point> {
	fn walk(
		doc: &Document,
		parent: Option<canvist_headless::canvist_model::BlockId>,
		phrase: &str,
	) -> Option<Point> {
		for &block in doc.children(parent) {
			if let Some(inline) = doc.inline(block)
				&& let Some(pos) = inline.as_str().find(phrase)
			{
				return Some(Point::new(block, (pos + phrase.len()) as u32));
			}
			if let Some(nested) = walk(doc, Some(block), phrase) {
				return Some(nested);
			}
		}
		None
	}
	walk(doc, None, phrase)
}

fn word_bounds(doc: &Document, point: Point) -> (Point, Point) {
	let Some(inline) = doc.inline(point.block) else {
		return (point, point);
	};
	let text = inline.as_str();
	let pos = (point.offset as usize).min(text.len());
	let mut start = pos;
	for (idx, ch) in text[..pos].char_indices().rev() {
		if ch.is_alphanumeric() || ch == '_' {
			start = idx;
		} else {
			break;
		}
	}
	let mut end = pos;
	for (rel, ch) in text[pos..].char_indices() {
		if ch.is_alphanumeric() || ch == '_' {
			end = pos + rel + ch.len_utf8();
		} else {
			break;
		}
	}
	(
		Point::new(point.block, start as u32),
		Point::new(point.block, end as u32),
	)
}
