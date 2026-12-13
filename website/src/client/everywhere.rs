//! `Everywhere` island: 7-platform ARIA tablist, device morph animation,
//! auto-tour once around while visible, and WCAG 2.2.2 pause/play toggle.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::HtmlButtonElement;
use web_sys::HtmlElement;
use web_sys::KeyboardEvent;

use crate::client::dom;

const AUTO_ADVANCE_MS: i32 = 2800;

struct EverywhereState {
	tabs: Vec<HtmlButtonElement>,
	frame: HtmlElement,
	label: Option<HtmlElement>,
	toggle: Option<HtmlButtonElement>,
	toggle_label: Option<HtmlElement>,
	current: Cell<usize>,
	user_chose: Cell<bool>,
	on_screen: Cell<bool>,
	held: Cell<bool>,
	stopped: Cell<bool>,
	steps: Cell<usize>,
	timer: Cell<i32>,
	kickoff: Cell<i32>,
}

impl EverywhereState {
	fn select(&self, index: usize, focus: bool) {
		let Some(tab) = self.tabs.get(index) else {
			return;
		};
		let changed = index != self.current.get();
		self.current.set(index);
		for (i, other) in self.tabs.iter().enumerate() {
			let selected = i == index;
			let _ = other.set_attribute("aria-selected", if selected { "true" } else { "false" });
			other.set_tab_index(if selected { 0 } else { -1 });
		}
		let host = tab
			.get_attribute("data-host")
			.unwrap_or_else(|| "web".to_owned());
		let name = tab
			.get_attribute("data-host-name")
			.unwrap_or_else(|| host.clone());
		let _ = self.frame.set_attribute("data-device", &host);
		if tab.has_attribute("data-phone") {
			let _ = self.frame.set_attribute("data-phone", "");
		} else {
			let _ = self.frame.remove_attribute("data-phone");
		}
		let _ = self.frame.set_attribute("aria-labelledby", &tab.id());
		if let Some(ref lbl) = self.label {
			lbl.set_text_content(Some(&format!(
				"The same note, painted by canvist on {name}."
			)));
		}
		if changed && !dom::prefers_reduced_motion() {
			let _ = self.frame.style().set_property("transition", "none");
			let _ = self.frame.style().set_property("opacity", "0");
			let _ = self
				.frame
				.style()
				.set_property("transform", "translateY(0.75rem) scale(0.97)");
			let frame = self.frame.clone();
			dom::request_animation_frame(move |_| {
				let _ = frame.style().set_property(
					"transition",
					"opacity 280ms cubic-bezier(0.22, 1, 0.36, 1), transform 280ms \
					 cubic-bezier(0.22, 1, 0.36, 1)",
				);
				let _ = frame.style().set_property("opacity", "1");
				let _ = frame.style().set_property("transform", "none");
			});
		}
		if focus {
			let _ = tab.focus();
		}
	}

	fn show_running(&self, running: bool) {
		if let (Some(toggle), Some(lbl)) = (&self.toggle, &self.toggle_label) {
			if running {
				let _ = toggle.set_attribute("data-running", "");
				lbl.set_text_content(Some("Pause the tour"));
			} else {
				let _ = toggle.remove_attribute("data-running");
				lbl.set_text_content(Some("Play the tour"));
			}
		}
	}

	fn clear_timers(&self) {
		let k = self.kickoff.replace(0);
		dom::clear_timeout(k);
		let t = self.timer.replace(0);
		if t != 0
			&& let Some(win) = dom::window()
		{
			win.clear_interval_with_handle(t);
		}
	}

	fn choose(&self, index: usize, focus: bool) {
		self.user_chose.set(true);
		self.clear_timers();
		self.show_running(false);
		self.select(index, focus);
	}
}

fn run_tour(state: &Rc<EverywhereState>, prompt: bool) {
	state.clear_timers();
	let active = !state.stopped.get() && !state.user_chose.get();
	state.show_running(active);
	if !state.on_screen.get() || state.held.get() || !active {
		return;
	}

	let start_interval = |st: Rc<EverywhereState>| {
		let Some(win) = dom::window() else {
			return;
		};
		let st_cb = st.clone();
		let cb = Closure::<dyn FnMut()>::new(move || {
			advance(&st_cb);
		});
		let id = win
			.set_interval_with_callback_and_timeout_and_arguments_0(
				cb.as_ref().unchecked_ref(),
				AUTO_ADVANCE_MS,
			)
			.unwrap_or(0);
		cb.forget();
		st.timer.set(id);
	};

	if prompt {
		let st = state.clone();
		let id = dom::set_timeout(250, move || {
			st.kickoff.set(0);
			if !st.on_screen.get() || st.held.get() || st.stopped.get() || st.user_chose.get() {
				return;
			}
			advance(&st);
			if !st.stopped.get() && !st.user_chose.get() {
				start_interval(st);
			}
		});
		state.kickoff.set(id);
	} else {
		start_interval(state.clone());
	}
}

fn advance(state: &Rc<EverywhereState>) {
	let len = state.tabs.len();
	if len == 0 {
		return;
	}
	let steps = state.steps.get() + 1;
	state.steps.set(steps);
	state.select((state.current.get() + 1) % len, false);
	if steps >= len {
		state.stopped.set(true);
		run_tour(state, false);
	}
}

/// Hydrates `[data-everywhere]` on the landing page.
pub fn mount_everywhere() {
	let Some(doc) = dom::document() else {
		return;
	};
	let Some(root) = dom::query::<HtmlElement>(&doc, "[data-everywhere]") else {
		return;
	};
	let tabs = dom::query_all_in::<HtmlButtonElement>(&root, "[data-host]");
	let Some(frame) = dom::query_in::<HtmlElement>(&root, "[data-device]") else {
		return;
	};
	if tabs.is_empty() {
		return;
	}
	let label = dom::query_in::<HtmlElement>(&root, "[data-device-label]");
	let toggle = dom::query_in::<HtmlButtonElement>(&root, "[data-tour-toggle]");
	let toggle_label = toggle
		.as_ref()
		.and_then(|t| dom::query_in::<HtmlElement>(t, "[data-tour-label]"));

	let state = Rc::new(EverywhereState {
		tabs,
		frame,
		label,
		toggle,
		toggle_label,
		current: Cell::new(0),
		user_chose: Cell::new(false),
		on_screen: Cell::new(false),
		held: Cell::new(false),
		stopped: Cell::new(false),
		steps: Cell::new(0),
		timer: Cell::new(0),
		kickoff: Cell::new(0),
	});

	for (index, tab) in state.tabs.iter().enumerate() {
		let st_click = state.clone();
		dom::listen(tab, "click", move |_| st_click.choose(index, false));

		let st_key = state.clone();
		dom::listen(tab, "keydown", move |event| {
			let Ok(key_ev) = event.dyn_into::<KeyboardEvent>() else {
				return;
			};
			let last = st_key.tabs.len().saturating_sub(1);
			let cur = st_key.current.get();
			let next = match key_ev.key().as_str() {
				"ArrowRight" | "ArrowDown" => Some(if cur == last { 0 } else { cur + 1 }),
				"ArrowLeft" | "ArrowUp" => Some(if cur == 0 { last } else { cur - 1 }),
				"Home" => Some(0),
				"End" => Some(last),
				_ => None,
			};
			if let Some(target) = next {
				key_ev.prevent_default();
				st_key.choose(target, true);
			}
		});
	}

	if dom::prefers_reduced_motion() {
		return;
	}

	if let Some(ref toggle) = state.toggle {
		toggle.set_hidden(false);
		let st = state.clone();
		dom::listen(toggle, "click", move |_| {
			if st.stopped.get() || st.user_chose.get() {
				st.stopped.set(false);
				st.user_chose.set(false);
				st.steps.set(0);
				run_tour(&st, true);
			} else {
				st.stopped.set(true);
				run_tour(&st, false);
			}
		});
	}

	let stage_el = dom::query_in::<HtmlElement>(&root, ".stage").unwrap_or_else(|| root.clone());
	let list =
		dom::query_in::<HtmlElement>(&root, "[role=tablist]").unwrap_or_else(|| root.clone());

	let update_held = {
		let st = state.clone();
		let stage_ref = stage_el.clone();
		let list = list.clone();
		Rc::new(move || {
			let hovering = stage_ref.matches(":hover").unwrap_or(false);
			let active_in_list = dom::document()
				.and_then(|d| d.active_element())
				.is_some_and(|el| list.contains(Some(&el)));
			st.held.set(hovering || active_in_list);
			run_tour(&st, false);
		})
	};

	{
		let f = update_held.clone();
		dom::listen(&stage_el, "pointerenter", move |_| f());
	}
	{
		let f = update_held.clone();
		dom::listen(&stage_el, "pointerleave", move |_| f());
	}
	{
		let f = update_held.clone();
		dom::listen(&list, "focusin", move |_| f());
	}
	{
		let f = update_held.clone();
		dom::listen(&list, "focusout", move |_| {
			let inner = f.clone();
			dom::request_animation_frame(move |_| inner());
		});
	}

	let st_vis = state.clone();
	dom::track_visibility(&stage_el, move |visible| {
		st_vis.on_screen.set(visible);
		run_tour(&st_vis, false);
	});
}
