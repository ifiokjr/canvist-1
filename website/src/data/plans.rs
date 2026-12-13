//! Provisional canvist Cloud plans and cost estimator matching
//! `docs/src/cloud/billing.md`.

use serde::Deserialize;
use serde::Serialize;

/// Identifier for each canvist Cloud plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlanId {
	Hobby,
	Builder,
	Scale,
	Enterprise,
}

impl PlanId {
	/// Stable lowercase identifier used in URLs, attributes, and API responses.
	pub const fn as_str(self) -> &'static str {
		match self {
			Self::Hobby => "hobby",
			Self::Builder => "builder",
			Self::Scale => "scale",
			Self::Enterprise => "enterprise",
		}
	}

	/// Parse a lowercase plan identifier.
	pub fn parse(value: &str) -> Option<Self> {
		match value {
			"hobby" => Some(Self::Hobby),
			"builder" => Some(Self::Builder),
			"scale" => Some(Self::Scale),
			"enterprise" => Some(Self::Enterprise),
			_ => None,
		}
	}
}

/// One provisional plan shown on `/pricing` and referenced by `/services/*`.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
	pub id: PlanId,
	pub name: &'static str,
	/// USD per month, billed monthly. `None` for custom pricing.
	pub monthly: Option<f64>,
	/// USD per month, billed annually.
	pub annual: Option<f64>,
	/// Monthly active documents included. `None` means custom.
	pub included_mads: Option<u64>,
	/// USD per 1,000 MADs over `included_mads`; `None` is a hard cap.
	pub overage_per_1000: Option<f64>,
	/// USD per Convert call; `None` when conversions are unbilled or custom.
	pub conversion_each: Option<f64>,
	pub pitch: &'static str,
	pub features: &'static [&'static str],
}

/// Discounts from the business doc.
pub const SMALL_TEAM_DISCOUNT: f64 = 0.5;
pub const SMALL_TEAM_MAX_PEOPLE: u32 = 5;

/// Starting MADs rendered on `/pricing` during SSR so hydration never flashes.
pub const INITIAL_MADS: u64 = 25_000;

/// Slider resolution: `0..=1000` maps logarithmically to `0..=1_000_000` MADs.
pub const SLIDER_MAX: u32 = 1_000;
const MADS_AT_MAX: f64 = 1_000_000.0;
/// Maximum accepted in the numeric MAD input field.
pub const MADS_LIMIT: u64 = 10_000_000;

/// All four provisional plans, in display order.
pub const PLANS: &[Plan] = &[
	Plan {
		id: PlanId::Hobby,
		name: "Hobby",
		monthly: Some(0.0),
		annual: Some(0.0),
		included_mads: Some(1_000),
		overage_per_1000: None,
		conversion_each: None,
		pitch: "Side projects and prototypes.",
		features: &[
			"Hard cap: past 1,000, new documents wait for next month or an upgrade",
			"Documents already active keep syncing; the editor never goes read-only",
			"Conversions aren\u{2019}t billed",
		],
	},
	Plan {
		id: PlanId::Builder,
		name: "Builder",
		monthly: Some(29.0),
		annual: Some(24.0),
		included_mads: Some(10_000),
		overage_per_1000: Some(2.0),
		conversion_each: Some(0.01),
		pitch: "A product with real users.",
		features: &[
			"$2 per 1,000 MADs over",
			"Conversions at $0.01 each",
			"Warnings, never automatic upgrades",
			"Free for OSI-licensed projects, overage included",
		],
	},
	Plan {
		id: PlanId::Scale,
		name: "Scale",
		monthly: Some(349.0),
		annual: Some(299.0),
		included_mads: Some(150_000),
		overage_per_1000: Some(1.5),
		conversion_each: Some(0.005),
		pitch: "Collaboration at the centre of your app.",
		features: &[
			"$1.50 per 1,000 MADs over",
			"Conversions at $0.005 each",
			"Warnings, never automatic upgrades",
		],
	},
	Plan {
		id: PlanId::Enterprise,
		name: "Enterprise",
		monthly: Some(2_000.0),
		annual: None,
		included_mads: None,
		overage_per_1000: None,
		conversion_each: None,
		pitch: "Custom limits, contracts and support.",
		features: &[
			"Billed annually, under a contract",
			"Custom MADs and negotiated overage",
		],
	},
];

/// Billing cadence selected on `/pricing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Billing {
	Monthly,
	Annual,
}

/// Active discount flags on `/pricing`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Discounts {
	/// OSI-licensed open-source projects get Builder free, overage included.
	pub open_source: bool,
	/// Companies under five people get 50% off for the first year.
	pub small_team: bool,
}

/// Monthly cost breakdown for one plan at a given usage level.
#[derive(Clone, Copy, Debug)]
pub struct Quote {
	pub plan: &'static Plan,
	/// USD per month for the plan itself, after the open-source waiver.
	pub base: f64,
	/// USD per month for MADs over the included amount.
	pub overage: f64,
	/// USD per month, after the applicable discount.
	pub total: f64,
	/// True when the open-source coupon waives this plan completely.
	pub waived: bool,
}

/// Comparison across all four plans at a given usage level.
#[derive(Clone, Debug)]
pub struct Estimate {
	pub quotes: [Option<Quote>; 4],
	pub best: Option<Quote>,
	pub contract: bool,
}

impl Estimate {
	/// Look up the quote for a specific plan.
	pub fn quote_for(&self, id: PlanId) -> Option<Quote> {
		self.quotes[plan_index(id)]
	}

	/// The recommended plan identifier for this estimate.
	pub fn recommended_id(&self) -> PlanId {
		if self.contract {
			return PlanId::Enterprise;
		}
		self.best.map_or(PlanId::Enterprise, |quote| quote.plan.id)
	}
}

const fn plan_index(id: PlanId) -> usize {
	match id {
		PlanId::Hobby => 0,
		PlanId::Builder => 1,
		PlanId::Scale => 2,
		PlanId::Enterprise => 3,
	}
}

/// Find a plan by id.
pub fn plan_by_id(id: PlanId) -> &'static Plan {
	&PLANS[plan_index(id)]
}

/// Open-source projects get Builder free; the coupon covers the whole invoice.
pub const fn open_source_waives(plan: &Plan, discounts: Discounts) -> bool {
	discounts.open_source && matches!(plan.id, PlanId::Builder)
}

/// Compute the monthly cost of one plan at `mads`, or `None` when capped or contract-only.
pub fn quote(
	plan: &'static Plan,
	mads: u64,
	billing: Billing,
	discounts: Discounts,
) -> Option<Quote> {
	let included = plan.included_mads?;
	let listed = match billing {
		Billing::Monthly => plan.monthly?,
		Billing::Annual => plan.annual?,
	};
	let over = mads.saturating_sub(included);
	if over > 0 && plan.overage_per_1000.is_none() {
		return None;
	}
	let overage_blocks = over.div_ceil(1_000) as f64;
	let overage = overage_blocks * plan.overage_per_1000.unwrap_or(0.0);
	if open_source_waives(plan, discounts) {
		return Some(Quote {
			plan,
			base: 0.0,
			overage,
			total: 0.0,
			waived: true,
		});
	}
	let subtotal = listed + overage;
	let total = if discounts.small_team {
		subtotal * (1.0 - SMALL_TEAM_DISCOUNT)
	} else {
		subtotal
	};
	Some(Quote {
		plan,
		base: listed,
		overage,
		total,
		waived: false,
	})
}

/// Estimate every plan at `mads`, picking the cheapest self-serve plan unless
/// its monthly cost reaches the Enterprise floor.
pub fn estimate(mads: u64, billing: Billing, discounts: Discounts) -> Estimate {
	let quotes = [
		quote(&PLANS[0], mads, billing, discounts),
		quote(&PLANS[1], mads, billing, discounts),
		quote(&PLANS[2], mads, billing, discounts),
		quote(&PLANS[3], mads, billing, discounts),
	];
	let mut self_serve: Vec<Quote> = quotes.into_iter().flatten().collect();
	self_serve.sort_by(|left, right| left.total.total_cmp(&right.total));
	let best = self_serve.first().copied();
	let floor = plan_by_id(PlanId::Enterprise)
		.monthly
		.unwrap_or(f64::INFINITY);
	let contract = best.is_none_or(|entry| entry.total >= floor);
	Estimate {
		quotes,
		best: if contract { None } else { best },
		contract,
	}
}

/// Maximum annual percentage saving across all self-serve plans, rounded down.
pub fn max_annual_saving_percent() -> u32 {
	let mut best = 0.0_f64;
	for plan in PLANS {
		if let (Some(monthly), Some(annual)) = (plan.monthly, plan.annual)
			&& monthly > 0.0
		{
			best = best.max((1.0 - annual / monthly) * 100.0);
		}
	}
	best.floor() as u32
}

/// Convert logarithmic slider position `0..=1000` into two-sig-fig MADs.
pub fn slider_to_mads(position: u32) -> u64 {
	if position == 0 {
		return 0;
	}
	let raw = 10.0_f64.powf((f64::from(position) / f64::from(SLIDER_MAX)) * MADS_AT_MAX.log10());
	let exp = (raw.log10().floor() - 1.0).max(0.0);
	let magnitude = 10.0_f64.powf(exp);
	((raw / magnitude).round() * magnitude) as u64
}

/// Nearest slider position after `position` in `direction` (`1` or `-1`) whose
/// rounded MAD count differs from `position`'s count.
pub fn next_distinct_position(position: u32, direction: i32) -> Option<u32> {
	let current = slider_to_mads(position);
	let mut next = i64::from(position) + i64::from(direction);
	while (0..=i64::from(SLIDER_MAX)).contains(&next) {
		let candidate = next as u32;
		if slider_to_mads(candidate) != current {
			return Some(candidate);
		}
		next += i64::from(direction);
	}
	None
}

/// Convert a MAD count into the nearest logarithmic slider position.
pub fn mads_to_slider(mads: u64) -> u32 {
	if mads <= 1 {
		return 0;
	}
	let pos = ((mads as f64).log10() / MADS_AT_MAX.log10()) * f64::from(SLIDER_MAX);
	(pos.round() as u32).min(SLIDER_MAX)
}

/// Parse `"25,000"`, `"25000"`, or `"25 000"` as `25_000`, capped at [`MADS_LIMIT`].
pub fn parse_mads(text: &str) -> Option<u64> {
	let digits: String = text.chars().filter(char::is_ascii_digit).collect();
	if digits.is_empty() {
		return None;
	}
	let parsed = digits.parse::<u64>().unwrap_or(MADS_LIMIT);
	Some(parsed.min(MADS_LIMIT))
}

/// Format an integer with US comma grouping (`25000` -> `"25,000"`).
pub fn format_int(value: u64) -> String {
	let digits = value.to_string();
	let mut out = String::with_capacity(digits.len() + digits.len() / 3);
	let len = digits.len();
	for (index, ch) in digits.chars().enumerate() {
		if index > 0 && (len - index).is_multiple_of(3) {
			out.push(',');
		}
		out.push(ch);
	}
	out
}

/// Whole dollars as `"$29"`; values with cents always show two places (`"$300.50"`).
pub fn format_usd(value: f64) -> String {
	let rounded_cents = (value * 100.0).round() as i64;
	let sign = if rounded_cents < 0 { "-" } else { "" };
	let abs_cents = rounded_cents.unsigned_abs();
	let dollars = abs_cents / 100;
	let cents = abs_cents % 100;
	if cents == 0 {
		format!("{sign}${}", format_int(dollars))
	} else {
		format!("{sign}${}.{cents:02}", format_int(dollars))
	}
}

/// Format per-conversion USD prices with up to 3 decimal places (`"$0.01"`, `"$0.005"`).
pub fn format_usd_each(value: f64) -> String {
	let formatted = format!("{value:.3}");
	let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
	format!("${trimmed}")
}

/// Build the calculator's detail line matching `website/src/scripts/pricing.ts`.
pub fn format_estimate_detail(
	mads: u64,
	billing: Billing,
	discounts: Discounts,
	result: &Estimate,
) -> String {
	let Some(best) = result.best else {
		return format!(
			"At {} MADs a contract with custom limits costs less than self-serve overage.",
			format_int(mads)
		);
	};
	let free = best.total == 0.0;
	let factor = if discounts.small_team && !best.waived {
		1.0 - SMALL_TEAM_DISCOUNT
	} else {
		1.0
	};
	let mut parts = Vec::new();
	if !free {
		match billing {
			Billing::Annual if best.overage > 0.0 => {
				let base = best.base * factor;
				let overage = format_usd(best.overage * factor);
				if base > 0.0 {
					parts.push(format!(
						"per month: {}/mo ({} billed yearly) + {overage} overage billed monthly",
						format_usd(base),
						format_usd(base * 12.0),
					));
				} else {
					parts.push(format!("per month: {overage} overage, billed monthly"));
				}
			}
			Billing::Annual => {
				parts.push(format!(
					"per month: {} billed yearly",
					format_usd(best.base * factor * 12.0)
				));
				if best.overage > 0.0 {
					parts.push(format!(
						"includes {} of overage",
						format_usd(best.overage * factor)
					));
				}
			}
			Billing::Monthly => {
				parts.push("per month, billed monthly".to_owned());
				if best.overage > 0.0 {
					parts.push(format!(
						"includes {} of overage",
						format_usd(best.overage * factor)
					));
				}
			}
		}
	}
	if free && matches!(best.plan.id, PlanId::Hobby) {
		parts.push(format!(
			"up to {} MADs, no card",
			format_int(best.plan.included_mads.unwrap_or(0))
		));
	}
	if best.waived {
		parts.push(if best.overage > 0.0 {
			"Builder is free for open source, usage included".to_owned()
		} else {
			"Builder is free for open source".to_owned()
		});
		if discounts.small_team {
			parts.push("the open-source waiver applies instead of 50% off".to_owned());
		}
	} else if discounts.small_team && !free {
		parts.push("50% off for the first year".to_owned());
	}
	parts.join(" · ")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn estimate_defaults_to_builder_at_25k_mads() {
		let result = estimate(INITIAL_MADS, Billing::Monthly, Discounts::default());
		assert!(!result.contract);
		let best = result.best.expect("builder quote");
		assert_eq!(best.plan.id, PlanId::Builder);
		assert!((best.base - 29.0).abs() < f64::EPSILON);
		assert!((best.overage - 30.0).abs() < f64::EPSILON);
		assert!((best.total - 59.0).abs() < f64::EPSILON);
	}

	#[test]
	fn open_source_waives_builder_including_overage() {
		let discounts = Discounts {
			open_source: true,
			small_team: true,
		};
		let result = estimate(50_000, Billing::Monthly, discounts);
		let best = result.best.expect("waived builder");
		assert_eq!(best.plan.id, PlanId::Builder);
		assert!(best.waived);
		assert!((best.total - 0.0).abs() < f64::EPSILON);
	}

	#[test]
	fn small_team_halves_subtotal() {
		let discounts = Discounts {
			open_source: false,
			small_team: true,
		};
		let result = estimate(25_000, Billing::Monthly, discounts);
		let best = result.best.expect("builder with small team discount");
		assert!((best.total - 29.5).abs() < f64::EPSILON);
	}

	#[test]
	fn huge_usage_recommends_enterprise_contract() {
		let result = estimate(2_000_000, Billing::Monthly, Discounts::default());
		assert!(result.contract);
		assert_eq!(result.recommended_id(), PlanId::Enterprise);
	}

	#[test]
	fn slider_round_trip_and_stepping() {
		let pos = mads_to_slider(25_000);
		assert_eq!(slider_to_mads(pos), 25_000);
		let next = next_distinct_position(pos, 1).expect("next position");
		assert!(slider_to_mads(next) > 25_000);
		assert_eq!(parse_mads("25,000"), Some(25_000));
		assert_eq!(parse_mads("abc"), None);
		assert_eq!(format_usd(29.0), "$29");
		assert_eq!(format_usd(29.5), "$29.50");
		assert_eq!(format_usd_each(0.005), "$0.005");
	}
}
