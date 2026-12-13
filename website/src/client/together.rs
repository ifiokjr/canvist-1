//! `Together` island ("Write together" on `/`):
//! Four carets (`You`, `Ada`, `Mei`, `Kofi`) typing concurrently into one
//! sentence on Canvas2D with OT/CRDT caret-mapping, collision-avoiding name
//! flags, resting fade (WCAG 2.2.2), theme color refresh, and Replay button.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::CanvasRenderingContext2d;
use web_sys::HtmlButtonElement;
use web_sys::HtmlCanvasElement;
use web_sys::HtmlElement;
use web_sys::ResizeObserver;

use crate::client::dom;

#[derive(Clone)]
struct Actor {
	name: &'static str,
	color: String,
	anchor: usize,
	insert: &'static str,
	delay_ms: f64,
	ms_per_char: f64,
	label: String,
}

const BASE: &str = "Meet at the canvas.";
const FINAL: &str = "Meet me at the big blue canvas tonight.";
const FILLER_BEFORE: [&str; 2] = [
	"Saturday at the studio",
	"Bring brushes, rollers and the big sheets.",
];
const FILLER_AFTER: [&str; 1] = ["Nobody leaves until the drips are dry."];
const APPROACH_MS: f64 = 420.0;
const FLAG_FADE_MS: f64 = 220.0;
const REST_DELAY_MS: f64 = 1500.0;
const REST_MS: f64 = 520.0;

fn default_actors() -> Vec<Actor> {
	vec![
		Actor {
			name: "You",
			color: "#3B2CF5".to_owned(),
			anchor: 5,
			insert: "me ",
			delay_ms: 200.0,
			ms_per_char: 130.0,
			label: "#FFFFFF".to_owned(),
		},
		Actor {
			name: "Ada",
			color: "#E5484D".to_owned(),
			anchor: 12,
			insert: "big ",
			delay_ms: 500.0,
			ms_per_char: 150.0,
			label: "#17141F".to_owned(),
		},
		Actor {
			name: "Mei",
			color: "#0E9384".to_owned(),
			anchor: 12,
			insert: "blue ",
			delay_ms: 900.0,
			ms_per_char: 120.0,
			label: "#17141F".to_owned(),
		},
		Actor {
			name: "Kofi",
			color: "#C07A00".to_owned(),
			anchor: 18,
			insert: " tonight",
			delay_ms: 1400.0,
			ms_per_char: 110.0,
			label: "#17141F".to_owned(),
		},
	]
}

struct Caret {
	actor_idx: usize,
	offset: usize,
	typed: usize,
}

struct Room {
	text: String,
	carets: Vec<Caret>,
}

fn fresh_room(actors: &[Actor]) -> Room {
	Room {
		text: BASE.to_owned(),
		carets: actors
			.iter()
			.enumerate()
			.map(|(idx, actor)| {
				Caret {
					actor_idx: idx,
					offset: actor.anchor,
					typed: 0,
				}
			})
			.collect(),
	}
}

fn type_one(room: &mut Room, caret_idx: usize, actors: &[Actor]) {
	let actor_idx = room.carets[caret_idx].actor_idx;
	let typed = room.carets[caret_idx].typed;
	let Some(ch) = actors[actor_idx].insert.chars().nth(typed) else {
		return;
	};
	let at = room.carets[caret_idx].offset;
	let byte_at = room
		.text
		.char_indices()
		.nth(at)
		.map_or(room.text.len(), |(b, _)| b);
	room.text.insert(byte_at, ch);

	for (idx, other) in room.carets.iter_mut().enumerate() {
		if idx == caret_idx {
			continue;
		}
		if other.offset > at || (other.offset == at && idx > caret_idx) {
			other.offset += 1;
		}
	}
	room.carets[caret_idx].offset += 1;
	room.carets[caret_idx].typed += 1;
}

fn finished_room(actors: &[Actor]) -> Room {
	let mut room = fresh_room(actors);
	loop {
		let mut progressed = false;
		for i in 0..room.carets.len() {
			let actor_idx = room.carets[i].actor_idx;
			if room.carets[i].typed < actors[actor_idx].insert.chars().count() {
				type_one(&mut room, i, actors);
				progressed = true;
			}
		}
		if !progressed {
			break;
		}
	}
	room
}

fn ease(t: f64) -> f64 {
	1.0 - (1.0 - t).powi(3)
}

struct TogetherState {
	canvas: HtmlCanvasElement,
	ctx: CanvasRenderingContext2d,
	log: HtmlElement,
	replay: Option<HtmlButtonElement>,
	replay_label: Option<HtmlElement>,
	actors: Vec<Actor>,
	width: f64,
	height: f64,
	ink: String,
	muted: String,
	sheet: String,
	cached_size: f64,
	cached_pad: f64,
	cached_flag_widths: HashMap<&'static str, f64>,
	room: Room,
	rest: f64,
	merged_at: Option<f64>,
	approach: f64,
	approach_started_at: Option<f64>,
	typing_started_at: Option<f64>,
	landed_at: Option<f64>,
	last_now: Option<f64>,
	painted: String,
	visible: bool,
	frame_pending: bool,
	last_log: String,
	resting: bool,
}

impl TogetherState {
	fn refresh_colors(&mut self) {
		let scope = self
			.canvas
			.parent_element()
			.unwrap_or_else(|| self.canvas.clone().into());
		self.ink = dom::resolve_color(&scope, "var(--text)");
		self.muted = dom::resolve_color(&scope, "var(--text-muted)");
		self.sheet = dom::resolve_color(&scope, "var(--raised)");
		if let Some(you) = self.actors.first_mut() {
			let accent = dom::resolve_color(&scope, "var(--accent)");
			if !accent.is_empty() {
				you.color = accent;
			}
			let label = dom::resolve_color(&scope, "var(--accent-text)");
			if !label.is_empty() {
				you.label = label;
			}
		}
	}

	fn compute_metrics(&mut self) {
		self.cached_pad = (self.width * 0.06).max(18.0);
		if self.width <= 0.0 {
			return;
		}
		self.ctx
			.set_font("560 100px Bricolage, system-ui, sans-serif");
		let mut widest = self.ctx.measure_text(FINAL).map_or(600.0, |m| m.width());
		for line in FILLER_AFTER.iter().chain(FILLER_BEFORE.iter().skip(1)) {
			widest = widest.max(self.ctx.measure_text(line).map_or(0.0, |m| m.width()));
		}
		let title_w = self
			.ctx
			.measure_text(FILLER_BEFORE[0])
			.map_or(0.0, |m| m.width())
			* 1.25;
		widest = widest.max(title_w).max(1.0);

		let fit = ((self.width - 2.0 * self.cached_pad) / widest) * 100.0;
		self.cached_size = fit.clamp(10.0, 26.0);

		let flag_px = (self.cached_size * 0.52).max(10.0);
		self.ctx.set_font(&format!(
			"650 {flag_px:.2}px Bricolage, system-ui, sans-serif"
		));
		self.cached_flag_widths.clear();
		for actor in &self.actors {
			let w = self
				.ctx
				.measure_text(actor.name)
				.map_or(28.0, |m| m.width())
				+ 10.0;
			self.cached_flag_widths.insert(actor.name, w);
		}
	}

	fn resize(&mut self) {
		let rect = self.canvas.get_bounding_client_rect();
		let dpr = dom::window().map_or(1.0, |w| w.device_pixel_ratio().min(2.0));
		self.width = rect.width();
		self.height = rect.height();
		self.canvas
			.set_width((self.width * dpr).round().max(1.0) as u32);
		self.canvas
			.set_height((self.height * dpr).round().max(1.0) as u32);
		let _ = self.ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
		self.compute_metrics();
		self.draw();
	}

	fn flag_opacity(&self) -> f64 {
		if self.approach < 1.0 {
			return 0.0;
		}
		let (Some(landed), Some(now)) = (self.landed_at, self.last_now) else {
			return 1.0;
		};
		((now - landed) / FLAG_FADE_MS).clamp(0.0, 1.0)
	}

	fn write_log(&mut self, text: &str) {
		if text == self.last_log {
			return;
		}
		text.clone_into(&mut self.last_log);
		self.log.set_text_content(Some(text));
	}

	fn set_replay_state(&self, playing: bool) {
		let Some(ref replay) = self.replay else {
			return;
		};
		if playing {
			let _ = replay.set_attribute("aria-disabled", "true");
			let _ = replay.set_attribute("data-playing", "");
			if let Some(ref lbl) = self.replay_label {
				lbl.set_text_content(Some("Replaying…"));
			}
		} else {
			let _ = replay.remove_attribute("aria-disabled");
			let _ = replay.remove_attribute("data-playing");
			if let Some(ref lbl) = self.replay_label {
				lbl.set_text_content(Some("Replay"));
			}
		}
	}

	fn draw(&mut self) {
		if self.width <= 0.0 {
			return;
		}
		if self.ink.is_empty() {
			self.refresh_colors();
		}

		let size = self.cached_size;
		let line_height = size * 1.9;
		let left = self.cached_pad;
		let flag_height = (size * 0.78).max(14.0);
		let full_flag_room = 2.0 * flag_height + 7.0;
		let flag_room = full_flag_room * (1.0 - ease(self.rest));

		let total_lines = FILLER_BEFORE.len() + 1 + FILLER_AFTER.len();
		let shared_index = FILLER_BEFORE.len();
		let span = ((total_lines - 1) as f64) * line_height;
		let rest_top = (self.height - span - 1.12 * size) / 2.0 - 0.1 * size;
		let open_top = self.height - 0.4 * size - 1.22 * size - span - full_flag_room;
		let top = rest_top.min(open_top).max(0.0) + size;
		let line_y = |idx: usize| -> f64 {
			top + (idx as f64) * line_height + if idx >= shared_index { flag_room } else { 0.0 }
		};

		self.ctx.clear_rect(0.0, 0.0, self.width, self.height);
		self.ctx.set_text_baseline("alphabetic");

		for (idx, line) in FILLER_BEFORE.iter().enumerate() {
			let is_title = idx == 0;
			let px = if is_title { size * 1.25 } else { size };
			let weight = if is_title { 750 } else { 400 };
			self.ctx.set_font(&format!(
				"{weight} {px:.2}px Bricolage, system-ui, sans-serif"
			));
			self.ctx
				.set_fill_style_str(if is_title { &self.ink } else { &self.muted });
			let _ = self.ctx.fill_text(line, left, line_y(idx));
		}
		for (offset, line) in FILLER_AFTER.iter().enumerate() {
			let idx = shared_index + 1 + offset;
			self.ctx
				.set_font(&format!("400 {size:.2}px Bricolage, system-ui, sans-serif"));
			self.ctx.set_fill_style_str(&self.muted);
			let _ = self.ctx.fill_text(line, left, line_y(idx));
		}

		let baseline = line_y(shared_index);
		self.ctx
			.set_font(&format!("560 {size:.2}px Bricolage, system-ui, sans-serif"));
		self.ctx.set_fill_style_str(&self.ink);
		let _ = self.ctx.fill_text(&self.room.text, left, baseline);

		let t = ease(self.approach.clamp(0.0, 1.0));
		let caret_alpha = t * (1.0 - ease(self.rest));
		let target_xs: Vec<f64> = self
			.room
			.carets
			.iter()
			.map(|caret| {
				let prefix: String = self.room.text.chars().take(caret.offset).collect();
				left + self.ctx.measure_text(&prefix).map_or(0.0, |m| m.width())
			})
			.collect();

		let flag_px = (size * 0.52).max(10.0);
		self.ctx.set_font(&format!(
			"650 {flag_px:.2}px Bricolage, system-ui, sans-serif"
		));
		let flag_alpha = self.flag_opacity() * (1.0 - ease(self.rest));

		struct Placed {
			left: f64,
			right: f64,
			level: usize,
			y: f64,
		}
		struct Mark {
			actor_idx: usize,
			x: f64,
			y: f64,
			lift: f64,
			flag_left: f64,
			flipped: bool,
		}

		let mut order: Vec<(usize, f64, f64)> = self
			.room
			.carets
			.iter()
			.enumerate()
			.map(|(i, caret)| (caret.actor_idx, target_xs[i], baseline + (1.0 - t) * 4.0))
			.collect();
		order.sort_by(|a, b| a.1.total_cmp(&b.1));

		let mut placed: Vec<Placed> = Vec::new();
		let mut marks: Vec<Mark> = Vec::new();
		for (actor_idx, x, y) in order {
			let name = self.actors[actor_idx].name;
			let flag_w = self.cached_flag_widths.get(name).copied().unwrap_or(34.0);
			let right = (x.round() - 1.0).min(self.width - flag_w - 2.0);
			let left_side = (x.round() + 1.0 - flag_w).max(2.0);
			let fits_right = x.round() - 1.0 + flag_w <= self.width - left;
			let sides = if fits_right {
				[(right, false), (left_side, true)]
			} else {
				[(left_side, true), (right, false)]
			};

			let mut level = 0usize;
			let (flag_left, flipped) = 'search: loop {
				for (at, flip) in sides {
					let from = at;
					let to = at + flag_w;
					let hits = placed.iter().any(|other| {
						other.level == level
							&& (other.y - y).abs() < flag_height * 2.0
							&& from < other.right + 3.0
							&& to > other.left - 3.0
					});
					if !hits {
						break 'search (at, flip);
					}
				}
				level += 1;
				if level > 6 {
					break 'search (right, false);
				}
			};
			placed.push(Placed {
				left: flag_left,
				right: flag_left + flag_w,
				level,
				y,
			});
			marks.push(Mark {
				actor_idx,
				x,
				y,
				lift: (level as f64) * (flag_height + 3.0),
				flag_left,
				flipped,
			});
		}

		let grow = ease(self.flag_opacity()) * (1.0 - ease(self.rest));
		for mark in &marks {
			let actor = &self.actors[mark.actor_idx];
			let stem_lift = mark.lift * grow;
			let caret_top = mark.y - size * 0.95 - stem_lift;
			let caret_h = size * 1.25 + stem_lift;
			self.ctx.set_fill_style_str(&actor.color);
			self.ctx.set_global_alpha(caret_alpha);
			self.ctx
				.fill_rect(mark.x.round() - 1.0, caret_top, 2.0, caret_h);
			self.ctx.set_global_alpha(1.0);
		}

		if flag_alpha > 0.001 {
			for mark in &marks {
				let actor = &self.actors[mark.actor_idx];
				let label_w = self
					.cached_flag_widths
					.get(actor.name)
					.copied()
					.unwrap_or(34.0);
				let caret_top = mark.y - size * 0.95 - mark.lift;
				self.ctx.set_global_alpha(flag_alpha);
				if !self.sheet.is_empty() {
					self.ctx.set_fill_style_str(&self.sheet);
					draw_flag_rect(
						&self.ctx,
						mark.flag_left - 1.0,
						caret_top - flag_height - 1.0,
						label_w + 2.0,
						flag_height + 2.0,
						mark.flipped,
						5.0,
					);
				}
				self.ctx.set_fill_style_str(&actor.color);
				draw_flag_rect(
					&self.ctx,
					mark.flag_left,
					caret_top - flag_height,
					label_w,
					flag_height,
					mark.flipped,
					4.0,
				);
				self.ctx.set_fill_style_str(&actor.label);
				let _ = self.ctx.fill_text(
					actor.name,
					mark.flag_left + 5.0,
					caret_top - flag_height * 0.28,
				);
				self.ctx.set_global_alpha(1.0);
			}
		}
	}
}

fn draw_flag_rect(
	ctx: &CanvasRenderingContext2d,
	left: f64,
	top: f64,
	width: f64,
	height: f64,
	flipped: bool,
	radius: f64,
) {
	let (tl, tr, br, bl) = if flipped {
		(radius, radius, 0.0, radius)
	} else {
		(radius, radius, radius, 0.0)
	};
	ctx.begin_path();
	ctx.move_to(left + tl, top);
	ctx.line_to(left + width - tr, top);
	if tr > 0.0 {
		let _ = ctx.arc_to(left + width, top, left + width, top + tr, tr);
	}
	ctx.line_to(left + width, top + height - br);
	if br > 0.0 {
		let _ = ctx.arc_to(
			left + width,
			top + height,
			left + width - br,
			top + height,
			br,
		);
	}
	ctx.line_to(left + bl, top + height);
	if bl > 0.0 {
		let _ = ctx.arc_to(left, top + height, left, top + height - bl, bl);
	}
	ctx.line_to(left, top + tl);
	if tl > 0.0 {
		let _ = ctx.arc_to(left, top, left + tl, top, tl);
	}
	ctx.close_path();
	ctx.fill();
}

fn schedule(state: &Rc<RefCell<TogetherState>>) {
	{
		let mut st = state.borrow_mut();
		if st.frame_pending || st.resting {
			return;
		}
		st.frame_pending = true;
	}
	let st_rc = state.clone();
	dom::request_animation_frame(move |now| tick(&st_rc, now));
}

fn tick(state: &Rc<RefCell<TogetherState>>, now: f64) {
	let keep_going = {
		let mut st = state.borrow_mut();
		st.frame_pending = false;
		st.last_now = Some(now);
		let approach_start = *st.approach_started_at.get_or_insert(now);
		st.approach = ((now - approach_start) / APPROACH_MS).min(1.0);

		if st.approach >= 1.0 {
			st.landed_at.get_or_insert(now);
			let typing_start = *st.typing_started_at.get_or_insert(now);
			let elapsed = now - typing_start;
			let mut typing: Vec<&'static str> = Vec::new();
			let actors = st.actors.clone();
			for i in 0..st.room.carets.len() {
				let actor_idx = st.room.carets[i].actor_idx;
				let actor = &actors[actor_idx];
				let target_len = actor.insert.chars().count();
				let due = ((elapsed - actor.delay_ms) / actor.ms_per_char).floor();
				let due_usize = if due < 0.0 {
					0
				} else {
					(due as usize).min(target_len)
				};
				while st.room.carets[i].typed < due_usize {
					type_one(&mut st.room, i, &actors);
				}
				if due >= 0.0 && st.room.carets[i].typed < target_len {
					typing.push(actor.name);
				}
			}
			let done = st
				.room
				.carets
				.iter()
				.all(|c| c.typed == st.actors[c.actor_idx].insert.chars().count());
			if !typing.is_empty() {
				st.write_log(&format!("{} typing…", typing.join(", ")));
			} else if done {
				st.write_log("All four edits merged. Same text for everyone.");
			} else {
				st.write_log("4 people in this document");
			}
			if done {
				let merged = *st.merged_at.get_or_insert(now);
				st.rest = ((now - merged - REST_DELAY_MS) / REST_MS).clamp(0.0, 1.0);
				if st.rest >= 1.0 {
					st.resting = true;
					st.set_replay_state(false);
				}
			}
		} else if st.approach > 0.0 {
			st.write_log("Ada, Mei and Kofi joined");
		} else {
			st.write_log("4 people in this document");
		}

		let offsets: String = st
			.room
			.carets
			.iter()
			.map(|c| c.offset.to_string())
			.collect::<Vec<_>>()
			.join(",");
		let key = format!(
			"{:.3}|{:.3}|{:.3}|{}|{offsets}",
			st.approach,
			st.flag_opacity(),
			st.rest,
			st.room.text
		);
		if key != st.painted {
			st.painted = key;
			st.draw();
		}
		st.visible && !st.resting
	};
	if keep_going {
		schedule(state);
	}
}

/// Hydrates `[data-together]` on the landing page.
pub fn mount_together() {
	let Some(doc) = dom::document() else {
		return;
	};
	let Some(root) = dom::query::<HtmlElement>(&doc, "[data-together]") else {
		return;
	};
	let Some(canvas) = dom::query_in::<HtmlCanvasElement>(&root, "[data-together-canvas]") else {
		return;
	};
	let Some(log) = dom::query_in::<HtmlElement>(&root, "[data-together-log]") else {
		return;
	};
	let Ok(Some(ctx_val)) = canvas.get_context("2d") else {
		return;
	};
	let Ok(ctx) = ctx_val.dyn_into::<CanvasRenderingContext2d>() else {
		return;
	};

	let reduced = dom::prefers_reduced_motion();
	let actors = default_actors();
	let initial_room = if reduced {
		finished_room(&actors)
	} else {
		fresh_room(&actors)
	};

	let state = Rc::new(RefCell::new(TogetherState {
		canvas: canvas.clone(),
		ctx,
		log,
		replay: dom::query_in::<HtmlButtonElement>(&root, "[data-together-replay]"),
		replay_label: dom::query_in::<HtmlElement>(&root, "[data-together-replay-label]"),
		actors,
		width: 0.0,
		height: 0.0,
		ink: String::new(),
		muted: String::new(),
		sheet: String::new(),
		cached_size: 16.0,
		cached_pad: 18.0,
		cached_flag_widths: HashMap::new(),
		room: initial_room,
		rest: if reduced { 1.0 } else { 0.0 },
		merged_at: None,
		approach: if reduced { 1.0 } else { 0.0 },
		approach_started_at: None,
		typing_started_at: None,
		landed_at: None,
		last_now: None,
		painted: String::new(),
		visible: false,
		frame_pending: false,
		last_log: String::new(),
		resting: reduced,
	}));

	state.borrow_mut().refresh_colors();
	state.borrow_mut().resize();

	{
		let st = state.clone();
		let cb = Closure::<dyn FnMut(js_sys::Array)>::new(move |_: js_sys::Array| {
			st.borrow_mut().resize();
		});
		if let Ok(observer) = ResizeObserver::new(cb.as_ref().unchecked_ref()) {
			observer.observe(&canvas);
			std::mem::forget(observer);
		}
		cb.forget();
	}

	{
		let st = state.clone();
		dom::on_color_scheme_change(move || {
			st.borrow_mut().refresh_colors();
			let st_draw = st.clone();
			dom::request_animation_frame(move |_| st_draw.borrow_mut().draw());
		});
	}

	if reduced {
		state
			.borrow_mut()
			.write_log("All four edits merged. Same text for everyone.");
		return;
	}

	if let Some(replay) = state.borrow().replay.clone() {
		let st = state.clone();
		dom::listen(&replay, "click", move |_| {
			let should_start = {
				let mut s = st.borrow_mut();
				if s.resting {
					s.set_replay_state(true);
					s.room = fresh_room(&s.actors);
					s.rest = 0.0;
					s.merged_at = None;
					s.approach = 0.0;
					s.approach_started_at = None;
					s.typing_started_at = None;
					s.landed_at = None;
					s.resting = false;
					s.painted.clear();
					s.write_log("4 people in this document");
					s.draw();
					true
				} else {
					false
				}
			};
			if should_start {
				schedule(&st);
			}
		});
	}

	let st_vis = state.clone();
	dom::track_visibility(&canvas, move |is_visible| {
		st_vis.borrow_mut().visible = is_visible;
		if is_visible {
			schedule(&st_vis);
		}
	});
}
