//! SSR renderer for `/pricing`: plans grid, initial 25,000 MAD calculator,
//! bar comparison chart, FAQ, and `<lk-island data-lk-island="Pricing">`.

use leptoskit_web::html::*;

use crate::data::plans::Billing;
use crate::data::plans::Discounts;
use crate::data::plans::INITIAL_MADS;
use crate::data::plans::PLANS;
use crate::data::plans::PlanId;
use crate::data::plans::SMALL_TEAM_MAX_PEOPLE;
use crate::data::plans::estimate;
use crate::data::plans::format_estimate_detail;
use crate::data::plans::format_int;
use crate::data::plans::format_usd;
use crate::data::plans::format_usd_each;
use crate::data::plans::mads_to_slider;
use crate::data::plans::max_annual_saving_percent;
use crate::ssr::assets::BrandAssets;
use crate::ssr::assets::CSS_PRICING;
use crate::ssr::assets::GITHUB_URL;
use crate::ssr::layout::PageMeta;
use crate::ssr::layout::render_base_page;

struct NextStep {
	href: String,
	label: &'static str,
	ghost: bool,
	github: bool,
	name: &'static str,
}

fn next_step(id: PlanId) -> NextStep {
	match id {
		PlanId::Hobby => {
			NextStep {
				href: format!("{GITHUB_URL}/issues/new?title=Early%20access%3A%20Hobby"),
				label: "Early access",
				ghost: true,
				github: true,
				name: "Ask for early access to Hobby on GitHub",
			}
		}
		PlanId::Builder => {
			NextStep {
				href: format!("{GITHUB_URL}/issues/new?title=Early%20access%3A%20Builder"),
				label: "Early access",
				ghost: false,
				github: true,
				name: "Ask for early access to Builder on GitHub",
			}
		}
		PlanId::Scale => {
			NextStep {
				href: format!("{GITHUB_URL}/issues/new?title=Early%20access%3A%20Scale"),
				label: "Early access",
				ghost: true,
				github: true,
				name: "Ask for early access to Scale on GitHub",
			}
		}
		PlanId::Enterprise => {
			NextStep {
				href: "mailto:support@canvist.dev".to_owned(),
				label: "Talk to us",
				ghost: true,
				github: false,
				name: "Talk to us about Enterprise",
			}
		}
	}
}

fn nowrap_compounds(text: &str) -> String {
	let mut out = String::with_capacity(text.len() + 32);
	for (idx, word) in text.split(' ').enumerate() {
		if idx > 0 {
			out.push(' ');
		}
		if word.contains('-') && !word.starts_with('-') && !word.ends_with('-') {
			out.push_str("<span class=\"nowrap\">");
			out.push_str(word);
			out.push_str("</span>");
		} else {
			out.push_str(word);
		}
	}
	out
}

struct FaqItem {
	q: &'static str,
	a: &'static str,
	balance: bool,
}

const FAQS: &[FaqItem] = &[
	FaqItem {
		q: "Do I need a plan to use the editor?",
		a: "No. Every line of canvist (the editor, its server, every binding) is public domain \
		    under the Unlicense: no&nbsp;licence keys, no&nbsp;watermarks, no&nbsp;<span \
		    class=\"nowrap\">per-seat</span> fees. Plans only pay for canvist running Sync, \
		    Convert and History&nbsp;for&nbsp;you.",
		balance: false,
	},
	FaqItem {
		q: "What is a monthly active document?",
		a: "A document with at least one sync session or API mutation in the billing month. It \
		    tracks what canvist Cloud actually spends (memory for each loaded document), and it \
		    counts the same on the web, desktop, mobile, Flutter, React Native and Lynx.",
		balance: false,
	},
	FaqItem {
		q: "What happens when I go over?",
		a: "Hobby has a hard cap. Past 1,000 documents in a month, sessions on new documents \
		    wait: people keep editing locally, and their work syncs once you upgrade or the month \
		    turns. Documents already active keep syncing, and the editor never goes <span \
		    class=\"nowrap\">read-only</span>. Paid plans warn you and bill the overage per \
		    started 1,000. Nobody is moved to a bigger plan automatically.",
		balance: false,
	},
	FaqItem {
		q: "How are conversions billed?",
		a: "Each call to Convert costs $0.01 on Builder and $0.005 on Scale, on the same monthly \
		    invoice as your documents. Hobby conversions aren’t billed. <a class=\"nowrap\" \
		    href=\"/docs/cloud/billing\">How billing works</a>.",
		balance: false,
	},
	FaqItem {
		q: "Can I run it all myself?",
		a: "Yes. canvist deploys from the same public source and Dockerfile you can build, with \
		    <a class=\"nowrap\" href=\"/docs/cloud/self-hosting\">a self-hosting guide</a>. <span \
		    class=\"nowrap\">Self-hosting</span> is a <span class=\"nowrap\">first-class</span> \
		    path, <span class=\"nowrap\">not a trial.</span>",
		balance: true,
	},
	FaqItem {
		q: "Why are these prices marked preview?",
		a: "They are provisional. They will be published as final only after canvist Cloud \
		    measures real memory per document and hosting cost per MAD.",
		balance: false,
	},
];

/// Renders `/pricing`.
pub fn render_pricing_page(origin: &str, brand: &BrandAssets) -> String {
	let initial_slider = mads_to_slider(INITIAL_MADS);
	let initial_discounts = Discounts::default();
	let initial_estimate = estimate(INITIAL_MADS, Billing::Monthly, initial_discounts);
	let initial_best = initial_estimate.best.as_ref();
	let initial_best_id = if initial_estimate.contract {
		PlanId::Enterprise
	} else {
		initial_best.map_or(PlanId::Enterprise, |q| q.plan.id)
	};
	let initial_max_bar = PLANS
		.iter()
		.filter_map(|p| initial_estimate.quote_for(p.id).map(|q| q.total))
		.fold(1.0_f64, f64::max);
	let initial_detail = format_estimate_detail(
		INITIAL_MADS,
		Billing::Monthly,
		initial_discounts,
		&initial_estimate,
	);
	let initial_cta = next_step(initial_best_id);
	let annual_saving = max_annual_saving_percent();

	let conversion_prices: Vec<String> = PLANS
		.iter()
		.filter_map(|plan| {
			plan.conversion_each
				.map(|each| format!("{} on {}", format_usd_each(each), plan.name))
		})
		.collect();

	let mut plans_list = ol().class("plans");
	for plan in PLANS {
		let is_best = plan.id == initial_best_id;
		let step = next_step(plan.id);

		let mut price_el = p().class("plan__price");
		if plan.id == PlanId::Enterprise {
			price_el = price_el
				.child(span().class("plan__from").text("From"))
				.child(
					span()
						.class("plan__amount")
						.text(format_usd(plan.monthly.unwrap_or(0.0))),
				);
		} else {
			price_el = price_el.child(
				span()
					.class("plan__amount")
					.attr(
						"data-price-monthly",
						plan.monthly.unwrap_or(0.0).to_string(),
					)
					.attr("data-price-annual", plan.annual.unwrap_or(0.0).to_string())
					.text(format_usd(plan.monthly.unwrap_or(0.0))),
			);
		}
		price_el = price_el.child(span().class("plan__per").text("/ month"));

		if plan.id != PlanId::Enterprise
			&& let Some(annual) = plan.annual
			&& annual > 0.0
		{
			price_el = price_el.child(
				span()
					.class("plan__yearly")
					.attr("data-plan-yearly", "")
					.attr("data-monthly-text", "Billed monthly")
					.attr(
						"data-annual-text",
						format!("{} billed yearly", format_usd(annual * 12.0)),
					)
					.text("Billed monthly"),
			);
		} else {
			price_el = price_el.child(span().class("plan__yearly").text(
				if plan.id == PlanId::Enterprise {
					"Priced per contract"
				} else {
					"No card needed"
				},
			));
		}

		let mut feat_list = ul().class("plan__features");
		for feat in plan.features {
			feat_list = feat_list.child(li().raw_html(RawHtml::trusted(nowrap_compounds(feat))));
		}

		let mut cta_link = a()
			.class(if step.ghost {
				"btn plan__cta btn--ghost"
			} else {
				"btn plan__cta"
			})
			.attr("href", &step.href)
			.attr("aria-label", step.name)
			.attr("data-capture", format!("pricing: {}", plan.id.as_str()))
			.text(step.label);
		if step.github {
			cta_link = cta_link.raw_html(RawHtml::trusted(
				"<svg viewBox=\"0 0 16 16\" width=\"16\" height=\"16\" aria-hidden=\"true\" \
				 fill=\"currentColor\"><use href=\"#icon-github\" /></svg>",
			));
		}

		plans_list = plans_list.child(
			li().class("plan")
				.attr("data-plan", plan.id.as_str())
				.bool_attr("data-highlighted", is_best)
				.child(
					h3().class("plan__name")
						.child(span().attr("data-plan-name", "").text(plan.name))
						.child(
							span()
								.class("visually-hidden")
								.attr("data-plan-picked", "")
								.text(if is_best {
									" (recommended for your usage)"
								} else {
									""
								}),
						),
				)
				.child(p().class("plan__pitch").text(plan.pitch))
				.child(price_el)
				.child(
					p().class("plan__mads code-label")
						.text(match plan.included_mads {
							None => "Custom MADs".to_owned(),
							Some(n) => format!("{} MADs included", format_int(n)),
						}),
				)
				.child(feat_list)
				.child(div().class("plan__next").child(cta_link)),
		);
	}

	let mut bars_list = ol()
		.class("calc__bars")
		.attr("aria-label", "Every plan at this usage")
		.attr("data-calc-bars", "");
	for plan in PLANS {
		let q = initial_estimate.quote_for(plan.id);
		let fill = q.map_or(0.0, |quote| (quote.total / initial_max_bar).max(0.015));
		let is_best = !initial_estimate.contract && plan.id == initial_best_id;

		let value_el = if let Some(quote) = q {
			span()
				.class("calc__bar-value code-label")
				.text(format_usd(quote.total))
		} else if plan.id == PlanId::Enterprise {
			span().class("calc__bar-value code-label").text("custom")
		} else {
			span()
				.class("calc__bar-value code-label")
				.text(format!(
					"over {}",
					format_int(plan.included_mads.unwrap_or(0))
				))
				.child(
					span()
						.class("visually-hidden")
						.text(" monthly active documents, past this plan’s cap"),
				)
		};

		bars_list = bars_list.child(
			li().attr("data-calc-bar", plan.id.as_str())
				.bool_attr("data-best", is_best)
				.child(
					span().class("calc__bar-name").text(plan.name).child(
						span()
							.class("visually-hidden")
							.attr("data-bar-best", "")
							.text(if is_best { " (lowest cost)" } else { "" }),
					),
				)
				.child(
					span().class("calc__bar-track").child(
						span()
							.class("calc__bar-fill")
							.attr("style", format!("--fill: {fill}")),
					),
				)
				.child(value_el),
		);
	}

	let mut faq_dl = dl();
	for faq in FAQS {
		let mut dd_el = dd().raw_html(RawHtml::trusted(faq.a));
		if faq.balance {
			dd_el = dd_el.class("faq__a--balance");
		}
		faq_dl = faq_dl.child(
			div()
				.class("faq__item")
				.child(dt().text(faq.q))
				.child(dd_el),
		);
	}

	let deck = div()
		.class("deck pricing")
		.child(
			section()
				.class("chip promise split split--rev")
				.attr("data-chip", "4")
				.attr("aria-labelledby", "promise-title")
				.child(
					h1().id("promise-title")
						.class("page-title promise__title")
						.text("The editor is free. Forever."),
				)
				.child(p().class("promise__body").raw_html(RawHtml::trusted(
					"<span class=\"promise__long\">Every line of canvist (the editor, its server, \
					 every binding) is public domain under the Unlicense. No&nbsp;licence keys, \
					 no&nbsp;watermarks, no&nbsp;<span class=\"nowrap\">per-seat</span> fees. \
					 </span><span class=\"promise__short\">Public domain. </span>You only pay if \
					 canvist runs the servers for you.",
				))),
		)
		.child(
			section()
				.class("chip plans-section")
				.attr("data-chip", "1")
				.attr("aria-labelledby", "plans-title")
				.child(
					header()
						.class("plans-head")
						.child(
							h2().id("plans-title")
								.class("plans-title")
								.text("canvist Cloud plans"),
						)
						.child(
							div()
								.class("billing")
								.attr("role", "radiogroup")
								.attr("aria-label", "Billing period")
								.attr("data-billing", "")
								.child(
									button()
										.attr("type", "button")
										.attr("role", "radio")
										.attr("aria-checked", "true")
										.attr("data-billing-option", "monthly")
										.text("Monthly"),
								)
								.child(
									button()
										.attr("type", "button")
										.attr("role", "radio")
										.attr("aria-checked", "false")
										.attr("tabindex", "-1")
										.attr("data-billing-option", "annual")
										.text("Annual ")
										.child(
											span()
												.class("billing__save")
												.text(format!("save up to {annual_saving}%")),
										),
								),
						),
				)
				.child(
					p().class("preview-flag")
						.attr("role", "note")
						.child(
							span()
								.class("status")
								.attr("data-status", "building")
								.text("Preview"),
						)
						.child(span().raw_html(RawHtml::trusted(
							"Billed per monthly active document (MAD). Nothing is charged during \
							 early&nbsp;access.",
						))),
				)
				.child(plans_list)
				.child(
					p().class("plans-footnote")
						.raw_html(RawHtml::trusted(format!(
							"<span class=\"nowrap\">OSI-licensed</span> <span \
							 class=\"nowrap\">open-source</span> projects get Builder free, \
							 overage included. Companies with fewer than {SMALL_TEAM_MAX_PEOPLE} \
							 people get 50% off for the first&nbsp;year. Annual prices are per \
							 month, billed yearly. Conversions are extra ({}). During early \
							 access, billing runs in Stripe’s test mode. Sync needs the next \
							 editor release (<a \
							 href=\"/docs/guides/collaboration#which-release-has-native-sync\">0.\
							 2.2 syncs through&nbsp;Yjs</a>). Early access is set up by hand: \
							 each plan’s button opens a GitHub issue to ask for&nbsp;it. <a \
							 class=\"nowrap\" href=\"/docs/cloud\">Read the Cloud docs</a>.",
							conversion_prices.join(", ")
						))),
				),
		)
		.child(
			section()
				.class("chip calc split")
				.attr("data-chip", "3")
				.attr("aria-labelledby", "calc-title")
				.attr("data-calculator", "")
				.attr("data-ssr-mads", INITIAL_MADS.to_string())
				.child(
					div()
						.class("calc__intro")
						.child(
							h2().id("calc-title")
								.class("calc__title")
								.text("What would you pay?"),
						)
						.child(p().text(
							"Drag to the number of documents people open or change in a month. A \
							 document edited by a hundred people still counts once.",
						)),
				)
				.child(
					div()
						.class("calc__panel")
						.child(
							label()
								.class("calc__label")
								.attr("for", "mads")
								.text("Monthly active documents"),
						)
						.child(
							div()
								.class("calc__inputs")
								.child(
									input()
										.id("mads-range")
										.class("calc__range")
										.attr("type", "range")
										.attr("min", "0")
										.attr("max", "1000")
										.attr("step", "1")
										.attr("value", initial_slider.to_string())
										.attr(
											"style",
											format!(
												"--range-fill: {}%",
												f64::from(initial_slider) / 10.0
											),
										)
										.attr("aria-label", "Monthly active documents")
										.attr(
											"aria-valuetext",
											format!("{} documents", format_int(INITIAL_MADS)),
										)
										.attr("data-mads-range", ""),
								)
								.child(
									input()
										.id("mads")
										.class("calc__number")
										.attr("type", "text")
										.attr("inputmode", "numeric")
										.attr("autocomplete", "off")
										.attr("spellcheck", "false")
										.attr("value", format_int(INITIAL_MADS))
										.attr("data-mads-number", ""),
								),
						)
						.child(
							div()
								.class("calc__options")
								.child(
									label()
										.child(
											input()
												.class("check")
												.attr("type", "checkbox")
												.attr("data-opt-osi", ""),
										)
										.text(" ")
										.child(span().raw_html(RawHtml::trusted(
											"<span class=\"nowrap\">OSI-licensed</span> <span \
											 class=\"nowrap\">open-source</span> project",
										))),
								)
								.child(
									label()
										.child(
											input()
												.class("check")
												.attr("type", "checkbox")
												.attr("data-opt-small", ""),
										)
										.text(format!(
											" Fewer than {SMALL_TEAM_MAX_PEOPLE} people"
										)),
								),
						)
						.child(
							HtmlElement::new("output")
								.class("calc__result")
								.attr("for", "mads mads-range")
								.attr("aria-live", "off")
								.attr("data-calc-result", "")
								.child(
									span()
										.class("calc__plan")
										.attr("data-calc-plan", "")
										.text(initial_best.map_or("Enterprise", |q| q.plan.name)),
								)
								.child(
									span()
										.class("calc__total")
										.attr("data-calc-total", "")
										.text(initial_best.map_or_else(
											|| "Let’s talk".to_owned(),
											|q| format_usd(q.total),
										)),
								)
								.child(
									span()
										.class("calc__detail")
										.attr("data-calc-detail", "")
										.text(initial_detail),
								),
						)
						.child(
							p().class("visually-hidden")
								.attr("aria-live", "polite")
								.attr("data-calc-announce", ""),
						),
				)
				.child(div().class("calc__compare").child(bars_list).child(
					p().class("calc__note").raw_html(RawHtml::trusted(
						"Preview prices. Overage is billed per started <span \
						 class=\"nowrap\">1,000 MADs</span>. <a class=\"nowrap\" \
						 href=\"/docs/cloud/billing\">How billing works</a>",
					)),
				))
				.child(
					a().class("btn btn--ghost calc__cta")
						.attr("href", &initial_cta.href)
						.attr("aria-label", initial_cta.name)
						.attr("data-calc-cta", "")
						.attr("data-capture", "pricing: calculator")
						.child(span().attr("data-calc-cta-label", "").text(format!(
							"{} to {}",
							initial_cta.label,
							initial_best.map_or("Enterprise", |q| q.plan.name)
						)))
						.raw_html(RawHtml::trusted(
							"<svg viewBox=\"0 0 16 16\" width=\"16\" height=\"16\" \
							 aria-hidden=\"true\" fill=\"currentColor\" data-calc-cta-github><use \
							 href=\"#icon-github\" /></svg>",
						)),
				),
		)
		.child(
			section()
				.class("beat faq split")
				.attr("aria-labelledby", "faq-title")
				.child(h2().id("faq-title").class("faq__title").text("Questions"))
				.child(faq_dl),
		)
		.child(
			HtmlElement::new("lk-island")
				.attr("data-lk-island", "Pricing")
				.attr("data-lk-props", "{}")
				.attr("hidden", ""),
		);

	let mut meta = PageMeta::new(
		"Pricing",
		"canvist is free forever. canvist Cloud charges for hosted Sync, Convert and History per \
		 monthly active document. Preview pricing: Hobby $0, Builder $29, Scale $349, Enterprise.",
		"/pricing",
		origin,
	);
	meta.preload_mono = true;
	meta.page_css = CSS_PRICING;
	render_base_page(&meta, brand, HtmlNode::from(deck))
}
