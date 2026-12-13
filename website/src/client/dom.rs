//! Shared `web_sys` DOM, theme, motion, observer, timer, and clipboard helpers.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use web_sys::AddEventListenerOptions;
use web_sys::Document;
use web_sys::Element;
use web_sys::Event;
use web_sys::EventTarget;
use web_sys::HtmlElement;
use web_sys::IntersectionObserver;
use web_sys::IntersectionObserverEntry;
use web_sys::IntersectionObserverInit;
use web_sys::Window;

/// Browser `window`.
pub fn window() -> Option<Window> {
	web_sys::window()
}

/// Browser `document`.
pub fn document() -> Option<Document> {
	window().and_then(|w| w.document())
}

/// Queries a single element and casts it to `T`.
pub fn query<T: JsCast>(root: &Document, selector: &str) -> Option<T> {
	root.query_selector(selector)
		.ok()
		.flatten()
		.and_then(|el| el.dyn_into::<T>().ok())
}

/// Queries a single descendant of `root` and casts it to `T`.
pub fn query_in<T: JsCast>(root: &Element, selector: &str) -> Option<T> {
	root.query_selector(selector)
		.ok()
		.flatten()
		.and_then(|el| el.dyn_into::<T>().ok())
}

/// Queries all descendants of `root` matching `selector` cast to `T`.
pub fn query_all_in<T: JsCast>(root: &Element, selector: &str) -> Vec<T> {
	let Ok(list) = root.query_selector_all(selector) else {
		return Vec::new();
	};
	let mut out = Vec::with_capacity(list.length() as usize);
	for i in 0..list.length() {
		if let Some(node) = list.get(i)
			&& let Ok(el) = node.dyn_into::<T>()
		{
			out.push(el);
		}
	}
	out
}

/// Queries all matching elements in `doc` cast to `T`.
pub fn query_all<T: JsCast>(doc: &Document, selector: &str) -> Vec<T> {
	let Ok(list) = doc.query_selector_all(selector) else {
		return Vec::new();
	};
	let mut out = Vec::with_capacity(list.length() as usize);
	for i in 0..list.length() {
		if let Some(node) = list.get(i)
			&& let Ok(el) = node.dyn_into::<T>()
		{
			out.push(el);
		}
	}
	out
}

/// Current active colour scheme (`"dark"` or `"light"`), respecting pinned `data-theme`.
pub fn color_scheme() -> &'static str {
	if let Some(doc) = document()
		&& let Some(root) = doc.document_element()
		&& let Some(pinned) = root.get_attribute("data-theme")
	{
		if pinned == "dark" {
			return "dark";
		}
		if pinned == "light" {
			return "light";
		}
	}
	if let Some(win) = window()
		&& let Ok(Some(mql)) = win.match_media("(prefers-color-scheme: dark)")
		&& mql.matches()
	{
		return "dark";
	}
	"light"
}

/// Returns true when the user prefers reduced motion.
pub fn prefers_reduced_motion() -> bool {
	window()
		.and_then(|w| {
			w.match_media("(prefers-reduced-motion: reduce)")
				.ok()
				.flatten()
		})
		.is_some_and(|mql| mql.matches())
}

/// Calls `cb` whenever either the site's theme toggle (`canvist:theme`) or the
/// OS `prefers-color-scheme` changes.
pub fn on_color_scheme_change(cb: impl Fn() + 'static) {
	let shared: Rc<dyn Fn()> = Rc::new(cb);
	if let Some(doc) = document() {
		let f = shared.clone();
		listen(&doc, "canvist:theme", move |_| f());
	}
	if let Some(win) = window()
		&& let Ok(Some(mql)) = win.match_media("(prefers-color-scheme: dark)")
	{
		let f = shared;
		listen(&mql, "change", move |_| f());
	}
}

/// Resolves a CSS colour expression (including `light-dark(...)` tokens) to its
/// computed RGB colour string for Canvas2D painting.
pub fn resolve_color(scope: &Element, expression: &str) -> String {
	let Some(doc) = document() else {
		return String::new();
	};
	let Some(win) = window() else {
		return String::new();
	};
	let Ok(el) = doc.create_element("span") else {
		return String::new();
	};
	let Ok(probe) = el.dyn_into::<HtmlElement>() else {
		return String::new();
	};
	let _ = probe.style().set_property("color", expression);
	let _ = probe.style().set_property("display", "none");
	let _ = scope.append_child(&probe);
	let computed = win
		.get_computed_style(&probe)
		.ok()
		.flatten()
		.and_then(|style| style.get_property_value("color").ok())
		.unwrap_or_default();
	probe.remove();
	computed
}

/// Registers an event listener that lives for the page lifetime.
pub fn listen(target: &EventTarget, event: &str, mut handler: impl FnMut(Event) + 'static) {
	let cb = Closure::<dyn FnMut(Event)>::new(move |e: Event| handler(e));
	let _ = target.add_event_listener_with_callback(event, cb.as_ref().unchecked_ref());
	cb.forget();
}

/// Registers a listener with explicit capture/passive options.
pub fn listen_opts(
	target: &EventTarget,
	event: &str,
	capture: bool,
	passive: bool,
	mut handler: impl FnMut(Event) + 'static,
) {
	let cb = Closure::<dyn FnMut(Event)>::new(move |e: Event| handler(e));
	let opts = AddEventListenerOptions::new();
	opts.set_capture(capture);
	opts.set_passive(passive);
	let _ = target.add_event_listener_with_callback_and_add_event_listener_options(
		event,
		cb.as_ref().unchecked_ref(),
		&opts,
	);
	cb.forget();
}

/// Schedules a one-shot `setTimeout` and returns its timer ID.
pub fn set_timeout(ms: i32, callback: impl FnOnce() + 'static) -> i32 {
	let Some(win) = window() else {
		return 0;
	};
	let cb = Closure::once(callback);
	let id = win
		.set_timeout_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), ms)
		.unwrap_or(0);
	cb.forget();
	id
}

/// Cancels a `setTimeout` timer.
pub fn clear_timeout(id: i32) {
	if id != 0
		&& let Some(win) = window()
	{
		win.clear_timeout_with_handle(id);
	}
}

/// Schedules a `requestAnimationFrame` callback.
pub fn request_animation_frame(callback: impl FnOnce(f64) + 'static) -> i32 {
	let Some(win) = window() else {
		return 0;
	};
	let cb = Closure::once(callback);
	let id = win
		.request_animation_frame(cb.as_ref().unchecked_ref())
		.unwrap_or(0);
	cb.forget();
	id
}

/// Runs `callback` with the timestamp immediately after the next painted frame.
pub fn after_next_paint(callback: impl FnOnce(f64) + 'static) {
	request_animation_frame(move |_| {
		let _ = set_timeout(0, move || {
			let now = window()
				.and_then(|w| w.performance())
				.map_or(0.0, |p| p.now());
			callback(now);
		});
	});
}

/// Tracks intersection visibility of `target`.
pub fn track_visibility(target: &Element, mut on_change: impl FnMut(bool) + 'static) {
	let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
		for item in entries.iter() {
			if let Ok(entry) = item.dyn_into::<IntersectionObserverEntry>() {
				on_change(entry.is_intersecting());
			}
		}
	});
	if let Ok(observer) = IntersectionObserver::new(cb.as_ref().unchecked_ref()) {
		observer.observe(target);
		std::mem::forget(observer);
	}
	cb.forget();
}

/// Invokes `callback` once the window has not scrolled for `quiet_ms`.
pub fn when_scroll_settles(quiet_ms: i32, callback: impl FnOnce() + 'static) {
	let Some(win) = window() else {
		callback();
		return;
	};
	let done = Rc::new(Cell::new(false));
	let timer = Rc::new(Cell::new(0i32));
	let cb_slot = Rc::new(std::cell::RefCell::new(Some(
		Box::new(callback) as Box<dyn FnOnce()>
	)));

	let schedule = {
		let done = done.clone();
		let timer = timer.clone();
		let cb_slot = cb_slot.clone();
		Rc::new(move || {
			clear_timeout(timer.get());
			let done_inner = done.clone();
			let cb_inner = cb_slot.clone();
			let id = set_timeout(quiet_ms, move || {
				if done_inner.replace(true) {
					return;
				}
				if let Some(f) = cb_inner.borrow_mut().take() {
					f();
				}
			});
			timer.set(id);
		})
	};

	schedule();

	let done_scroll = done.clone();
	let schedule_scroll = schedule.clone();
	listen_opts(&win, "scroll", false, true, move |_| {
		if !done_scroll.get() {
			schedule_scroll();
		}
	});
}

fn select_fallback_node(fallback: Option<web_sys::Node>) {
	if let Some(node) = fallback
		&& let Some(doc) = document()
		&& let Ok(range) = doc.create_range()
		&& range.select_node_contents(&node).is_ok()
		&& let Some(win) = window()
		&& let Ok(Some(sel)) = win.get_selection()
	{
		let _ = sel.remove_all_ranges();
		let _ = sel.add_range(&range);
	}
}

/// Copies `text` via `navigator.clipboard.writeText`, falling back to selecting
/// `fallback_node` contents if the Clipboard API is unavailable or denied.
/// Passes `true` when copied, `false` when selected.
pub fn copy_with_fallback(
	text: &str,
	fallback: Option<web_sys::Node>,
	on_done: impl FnOnce(bool) + 'static,
) {
	let Some(win) = window() else {
		select_fallback_node(fallback);
		on_done(false);
		return;
	};
	let clipboard = win.navigator().clipboard();
	let promise = clipboard.write_text(text);
	wasm_bindgen_futures::spawn_local(async move {
		if wasm_bindgen_futures::JsFuture::from(promise).await.is_ok() {
			on_done(true);
		} else {
			select_fallback_node(fallback);
			on_done(false);
		}
	});
}

/// Reveals below-the-fold `[data-settle]` chips as they scroll into view.
pub fn settle_chips() {
	if prefers_reduced_motion() {
		return;
	}
	let Some(doc) = document() else {
		return;
	};
	let Some(win) = window() else {
		return;
	};
	let vh = win
		.inner_height()
		.ok()
		.and_then(|v| v.as_f64())
		.unwrap_or(0.0);
	let chips: Vec<HtmlElement> = query_all::<HtmlElement>(&doc, "[data-settle]")
		.into_iter()
		.filter(|chip| chip.get_bounding_client_rect().top() > vh)
		.collect();
	if chips.is_empty() {
		return;
	}
	for chip in &chips {
		let _ = chip.class_list().add_1("is-waiting");
	}

	let opts = IntersectionObserverInit::new();
	opts.set_root_margin("0px 0px 10% 0px");

	let observer_cell: Rc<std::cell::RefCell<Option<IntersectionObserver>>> =
		Rc::new(std::cell::RefCell::new(None));
	let obs_ref = observer_cell.clone();

	let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
		for item in entries.iter() {
			let Ok(entry) = item.dyn_into::<IntersectionObserverEntry>() else {
				continue;
			};
			if !entry.is_intersecting() {
				continue;
			}
			let target = entry.target();
			if let Some(obs) = obs_ref.borrow().as_ref() {
				obs.unobserve(&target);
			}
			let _ = target.class_list().add_1("is-settling");
			let target_raf = target.clone();
			request_animation_frame(move |_| {
				let _ = target_raf.class_list().remove_1("is-waiting");
			});
			let target_end = target.clone();
			listen(&target, "transitionend", move |event| {
				if event.target().as_ref() == Some(target_end.as_ref()) {
					let _ = target_end.class_list().remove_1("is-settling");
				}
			});
		}
	});

	if let Ok(observer) = IntersectionObserver::new_with_options(cb.as_ref().unchecked_ref(), &opts)
	{
		for chip in &chips {
			observer.observe(chip);
		}
		*observer_cell.borrow_mut() = Some(observer);
	}
	cb.forget();
}

/// Generates a random UUID v4 string via `crypto.randomUUID()`, with a `Math.random` fallback.
pub fn random_uuid() -> String {
	if let Some(win) = window()
		&& let Ok(crypto) = js_sys::Reflect::get(&win, &JsValue::from_str("crypto"))
		&& let Ok(func) = js_sys::Reflect::get(&crypto, &JsValue::from_str("randomUUID"))
		&& let Ok(callable) = func.dyn_into::<js_sys::Function>()
		&& let Ok(val) = callable.call0(&crypto)
		&& let Some(s) = val.as_string()
	{
		return s;
	}
	let r = || (js_sys::Math::random() * f64::from(u32::MAX)) as u32;
	format!(
		"{:08x}-{:04x}-4{:03x}-a{:03x}-{:08x}{:04x}",
		r(),
		r() & 0xffff,
		r() & 0x0fff,
		r() & 0x0fff,
		r(),
		r() & 0xffff
	)
}
