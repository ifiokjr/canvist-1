//! `Pricing` island: monthly/annual billing radiogroup, logarithmic MAD slider
//! with distinct-step arrow navigation, numeric input, OSI & small-team
//! discounts, bar comparison chart, card highlighting, and debounced live announcer.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::Event;
use web_sys::HtmlAnchorElement;
use web_sys::HtmlButtonElement;
use web_sys::HtmlElement;
use web_sys::HtmlInputElement;
use web_sys::KeyboardEvent;

use crate::client::dom;
use crate::data::plans::Billing;
use crate::data::plans::Discounts;
use crate::data::plans::PLANS;
use crate::data::plans::PlanId;
use crate::data::plans::estimate;
use crate::data::plans::format_estimate_detail;
use crate::data::plans::format_int;
use crate::data::plans::format_usd;
use crate::data::plans::mads_to_slider;
use crate::data::plans::next_distinct_position;
use crate::data::plans::parse_mads;
use crate::data::plans::slider_to_mads;

struct PricingState {
	range: HtmlInputElement,
	number: HtmlInputElement,
	osi: HtmlInputElement,
	small: HtmlInputElement,
	plan_out: HtmlElement,
	total_out: HtmlElement,
	detail_out: HtmlElement,
	cta: Option<HtmlAnchorElement>,
	cta_label: Option<HtmlElement>,
	cta_github: Option<web_sys::Element>,
	announcer: Option<HtmlElement>,
	billing_buttons: Vec<HtmlButtonElement>,
	billing: Cell<Billing>,
	mads: Cell<u64>,
	announce_timer: Cell<i32>,
}

impl PricingState {
	fn announce(&self) {
		dom::clear_timeout(self.announce_timer.replace(0));
		let Some(announcer) = self.announcer.clone() else {
			return;
		};
		let plan_out = self.plan_out.clone();
		let total_out = self.total_out.clone();
		let detail_out = self.detail_out.clone();
		let id = dom::set_timeout(400, move || {
			let parts: Vec<String> = [plan_out, total_out, detail_out]
				.into_iter()
				.filter_map(|el| el.text_content())
				.map(|s| s.trim().to_owned())
				.filter(|s| !s.is_empty())
				.collect();
			announcer.set_text_content(Some(&parts.join(", ")));
		});
		self.announce_timer.set(id);
	}

	fn describe_range(&self) {
		let _ = self.range.set_attribute(
			"aria-valuetext",
			&format!("{} documents", format_int(self.mads.get())),
		);
		let min = self.range.min().parse::<f64>().unwrap_or(0.0);
		let max = self.range.max().parse::<f64>().unwrap_or(1000.0);
		let val = self.range.value().parse::<f64>().unwrap_or(0.0);
		let share = if max > min {
			(val - min) / (max - min)
		} else {
			0.0
		};
		let _ = self
			.range
			.style()
			.set_property("--range-fill", &format!("{:.2}%", share * 100.0));
	}

	fn sync_cta(&self, plan_id: PlanId) {
		let Some(doc) = dom::document() else {
			return;
		};
		let (Some(cta), Some(cta_label)) = (&self.cta, &self.cta_label) else {
			return;
		};
		let selector = format!("[data-plan=\"{}\"] .plan__cta", plan_id.as_str());
		let Some(source) = dom::query::<HtmlAnchorElement>(&doc, &selector) else {
			return;
		};
		cta.set_href(&source.href());
		let _ = cta.set_attribute(
			"aria-label",
			&source.get_attribute("aria-label").unwrap_or_default(),
		);
		let on_github = source.query_selector("svg").ok().flatten().is_some();
		let name = source
			.closest("[data-plan]")
			.ok()
			.flatten()
			.and_then(|card| {
				card.query_selector("[data-plan-name], .plan__name")
					.ok()
					.flatten()
			})
			.and_then(|el| el.text_content())
			.map(|s| s.trim().to_owned())
			.unwrap_or_default();
		let label = source
			.text_content()
			.map(|s| s.trim().to_owned())
			.unwrap_or_default();
		if on_github && !name.is_empty() {
			cta_label.set_text_content(Some(&format!("{label} to {name}")));
		} else {
			cta_label.set_text_content(Some(&label));
		}
		if let Some(ref gh) = self.cta_github {
			if on_github {
				let _ = gh.remove_attribute("hidden");
			} else {
				let _ = gh.set_attribute("hidden", "");
			}
		}
	}

	fn render(&self, speak: bool) {
		let Some(doc) = dom::document() else {
			return;
		};
		if speak {
			self.announce();
		}
		let discounts = Discounts {
			open_source: self.osi.checked(),
			small_team: self.small.checked(),
		};
		let billing = self.billing.get();
		let mads = self.mads.get();
		let result = estimate(mads, billing, discounts);
		let best_id = if result.contract {
			PlanId::Enterprise
		} else {
			result
				.best
				.as_ref()
				.map_or(PlanId::Enterprise, |q| q.plan.id)
		};
		self.sync_cta(best_id);

		if result.contract || result.best.is_none() {
			self.plan_out.set_text_content(Some("Enterprise"));
			self.total_out.set_text_content(Some("Let’s talk"));
		} else if let Some(ref best) = result.best {
			self.plan_out.set_text_content(Some(best.plan.name));
			let total_text = if best.total == 0.0 {
				"Free".to_owned()
			} else {
				format_usd(best.total)
			};
			self.total_out.set_text_content(Some(&total_text));
		}
		let detail = format_estimate_detail(mads, billing, discounts, &result);
		self.detail_out.set_text_content(Some(&detail));

		let max_total = PLANS
			.iter()
			.filter_map(|p| result.quote_for(p.id).map(|q| q.total))
			.fold(1.0_f64, f64::max);

		for plan in PLANS {
			let sel = format!("[data-calc-bar=\"{}\"]", plan.id.as_str());
			let Some(row) = dom::query::<HtmlElement>(&doc, &sel) else {
				continue;
			};
			let Some(fill) = dom::query_in::<HtmlElement>(&row, ".calc__bar-fill") else {
				continue;
			};
			let Some(value) = dom::query_in::<HtmlElement>(&row, ".calc__bar-value") else {
				continue;
			};
			let q = result.quote_for(plan.id);
			let ratio = q.map_or(0.0, |quote| (quote.total / max_total).max(0.015));
			let _ = fill.style().set_property("--fill", &ratio.to_string());

			if let Some(quote) = q {
				value.set_text_content(Some(&format_usd(quote.total)));
			} else if plan.id == PlanId::Enterprise {
				value.set_text_content(Some("custom"));
			} else {
				value.set_inner_html(&format!(
					"over {}<span class=\"visually-hidden\"> monthly active documents, past this \
					 plan’s cap</span>",
					format_int(plan.included_mads.unwrap_or(0))
				));
			}

			let is_best = !result.contract && best_id == plan.id;
			if is_best {
				let _ = row.set_attribute("data-best", "");
			} else {
				let _ = row.remove_attribute("data-best");
			}
			if let Some(note) = dom::query_in::<HtmlElement>(&row, "[data-bar-best]") {
				note.set_text_content(Some(if is_best { " (lowest cost)" } else { "" }));
			}
		}

		for card in dom::query_all::<HtmlElement>(&doc, "[data-plan]") {
			let id = card.get_attribute("data-plan").unwrap_or_default();
			let highlighted = id == best_id.as_str();
			if highlighted {
				let _ = card.set_attribute("data-highlighted", "");
			} else {
				let _ = card.remove_attribute("data-highlighted");
			}
			if let Some(note) = dom::query_in::<HtmlElement>(&card, "[data-plan-picked]") {
				note.set_text_content(Some(if highlighted {
					" (recommended for your usage)"
				} else {
					""
				}));
			}
		}
	}

	fn set_billing(&self, next: Billing) {
		let Some(doc) = dom::document() else {
			return;
		};
		self.billing.set(next);
		let next_str = match next {
			Billing::Monthly => "monthly",
			Billing::Annual => "annual",
		};
		for btn in &self.billing_buttons {
			let is_active = btn.get_attribute("data-billing-option").as_deref() == Some(next_str);
			let _ = btn.set_attribute("aria-checked", if is_active { "true" } else { "false" });
			btn.set_tab_index(if is_active { 0 } else { -1 });
		}
		for amount in dom::query_all::<HtmlElement>(&doc, "[data-price-monthly]") {
			let attr = match next {
				Billing::Annual => "data-price-annual",
				Billing::Monthly => "data-price-monthly",
			};
			if let Some(raw) = amount.get_attribute(attr)
				&& let Ok(val) = raw.parse::<f64>()
			{
				amount.set_text_content(Some(&format_usd(val)));
			}
		}
		for yearly in dom::query_all::<HtmlElement>(&doc, "[data-plan-yearly]") {
			let attr = match next {
				Billing::Annual => "data-annual-text",
				Billing::Monthly => "data-monthly-text",
			};
			if let Some(text) = yearly.get_attribute(attr) {
				yearly.set_text_content(Some(&text));
			}
		}
		self.render(true);
	}
}

/// Hydrates `/pricing`.
pub fn mount_pricing() {
	let Some(doc) = dom::document() else {
		return;
	};
	let (
		Some(range),
		Some(number),
		Some(osi),
		Some(small),
		Some(plan_out),
		Some(total_out),
		Some(detail_out),
	) = (
		dom::query::<HtmlInputElement>(&doc, "[data-mads-range]"),
		dom::query::<HtmlInputElement>(&doc, "[data-mads-number]"),
		dom::query::<HtmlInputElement>(&doc, "[data-opt-osi]"),
		dom::query::<HtmlInputElement>(&doc, "[data-opt-small]"),
		dom::query::<HtmlElement>(&doc, "[data-calc-plan]"),
		dom::query::<HtmlElement>(&doc, "[data-calc-total]"),
		dom::query::<HtmlElement>(&doc, "[data-calc-detail]"),
	)
	else {
		return;
	};

	let initial_mads = parse_mads(&number.value()).unwrap_or(0);
	let state = Rc::new(PricingState {
		range,
		number,
		osi,
		small,
		plan_out,
		total_out,
		detail_out,
		cta: dom::query::<HtmlAnchorElement>(&doc, "[data-calc-cta]"),
		cta_label: dom::query::<HtmlElement>(&doc, "[data-calc-cta-label]"),
		cta_github: doc.query_selector("[data-calc-cta-github]").ok().flatten(),
		announcer: dom::query::<HtmlElement>(&doc, "[data-calc-announce]"),
		billing_buttons: dom::query_all::<HtmlButtonElement>(&doc, "[data-billing-option]"),
		billing: Cell::new(Billing::Monthly),
		mads: Cell::new(initial_mads),
		announce_timer: Cell::new(0),
	});

	let calc = dom::query::<HtmlElement>(&doc, "[data-calculator]");
	let ssr_mads = calc
		.and_then(|c| c.get_attribute("data-ssr-mads"))
		.and_then(|v| v.parse::<u64>().ok());
	let initial_slider = mads_to_slider(initial_mads).to_string();
	let matches_ssr = ssr_mads == Some(initial_mads)
		&& state.range.value() == initial_slider
		&& !state.osi.checked()
		&& !state.small.checked();
	if !matches_ssr {
		state.range.set_value(&initial_slider);
		state.describe_range();
	}

	{
		let st = state.clone();
		dom::listen(&state.range, "keydown", move |event| {
			let Ok(key_ev) = event.dyn_into::<KeyboardEvent>() else {
				return;
			};
			let dir = match key_ev.key().as_str() {
				"ArrowRight" | "ArrowUp" => 1,
				"ArrowLeft" | "ArrowDown" => -1,
				_ => 0,
			};
			if dir == 0 {
				return;
			}
			let cur = st.range.value().parse::<u32>().unwrap_or(0);
			if let Some(next) = next_distinct_position(cur, dir) {
				key_ev.prevent_default();
				st.range.set_value(&next.to_string());
				if let Ok(ev) = Event::new("input") {
					let _ = st.range.dispatch_event(&ev);
				}
			}
		});
	}
	{
		let st = state.clone();
		dom::listen(&state.range, "input", move |_| {
			let pos = st.range.value().parse::<u32>().unwrap_or(0);
			let mads = slider_to_mads(pos);
			st.mads.set(mads);
			st.number.set_value(&format_int(mads));
			st.describe_range();
			st.render(true);
		});
	}
	{
		let st = state.clone();
		dom::listen(&state.number, "input", move |_| {
			if let Some(val) = parse_mads(&st.number.value()) {
				st.mads.set(val);
				st.range.set_value(&mads_to_slider(val).to_string());
				st.describe_range();
				st.render(true);
			}
		});
	}
	{
		let st = state.clone();
		dom::listen(&state.number, "change", move |_| {
			st.number.set_value(&format_int(st.mads.get()));
		});
	}
	{
		let st = state.clone();
		dom::listen(&state.osi, "change", move |_| st.render(true));
	}
	{
		let st = state.clone();
		dom::listen(&state.small, "change", move |_| st.render(true));
	}

	for btn in &state.billing_buttons {
		let is_annual = btn.get_attribute("data-billing-option").as_deref() == Some("annual");
		let st_click = state.clone();
		dom::listen(btn, "click", move |_| {
			st_click.set_billing(if is_annual {
				Billing::Annual
			} else {
				Billing::Monthly
			});
		});

		let st_key = state.clone();
		dom::listen(btn, "keydown", move |event| {
			let Ok(key_ev) = event.dyn_into::<KeyboardEvent>() else {
				return;
			};
			if !matches!(
				key_ev.key().as_str(),
				"ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown"
			) {
				return;
			}
			key_ev.prevent_default();
			let next = match st_key.billing.get() {
				Billing::Annual => Billing::Monthly,
				Billing::Monthly => Billing::Annual,
			};
			st_key.set_billing(next);
			let target_str = match next {
				Billing::Annual => "annual",
				Billing::Monthly => "monthly",
			};
			if let Some(other) = st_key
				.billing_buttons
				.iter()
				.find(|b| b.get_attribute("data-billing-option").as_deref() == Some(target_str))
			{
				let _ = other.focus();
			}
		});
	}

	if !matches_ssr {
		state.render(false);
	}
}
