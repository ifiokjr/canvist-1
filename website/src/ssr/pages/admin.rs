//! SSR renderer for `/admin` (noindex, nofollow, analytics disabled).

use leptoskit_web::html::*;

use crate::data::admin::PRESETS;
use crate::ssr::assets::BrandAssets;
use crate::ssr::assets::CSS_ADMIN;
use crate::ssr::layout::PageMeta;
use crate::ssr::layout::render_base_page;

/// Renders `/admin`.
pub fn render_admin_page(origin: &str, brand: &BrandAssets) -> String {
	let mut presets_group = div()
		.class("presets")
		.attr("role", "group")
		.attr("aria-label", "Start from");
	for (index, preset) in PRESETS.iter().enumerate() {
		presets_group = presets_group.child(
			button()
				.attr("type", "button")
				.class("preset")
				.attr("data-preset", index.to_string())
				.text(preset.label),
		);
	}

	let coupon_form = form()
		.class("panel coupon-form")
		.attr("data-coupon-form", "")
		.attr("novalidate", "")
		.child(h3().class("panel-title").text("New coupon"))
		.child(presets_group)
		.child(
			label()
				.class("field")
				.child(span().text("Name, shown on invoices"))
				.child(
					input()
						.id("coupon-name")
						.attr("name", "name")
						.attr("maxlength", "40")
						.bool_attr("required", true),
				),
		)
		.child(
			fieldset()
				.class("field")
				.child(legend().text("Discount"))
				.child(
					div()
						.class("segmented")
						.child(
							label()
								.child(
									input()
										.attr("type", "radio")
										.class("admin-radio")
										.attr("name", "kind")
										.attr("value", "percent")
										.bool_attr("checked", true),
								)
								.text(" Percent"),
						)
						.child(
							label()
								.child(
									input()
										.attr("type", "radio")
										.class("admin-radio")
										.attr("name", "kind")
										.attr("value", "amount"),
								)
								.text(" Amount"),
						),
				)
				.child(
					div()
						.class("field__row field__row--discount")
						.child(
							label()
								.class("field field--inline")
								.child(
									span()
										.attr("data-when", "kind=amount")
										.attr("hidden", "")
										.text("Amount (dollars)"),
								)
								.child(
									span()
										.class("field__row")
										.child(
											input()
												.id("coupon-amount")
												.attr("name", "amount")
												.attr("type", "number")
												.attr("min", "0")
												.attr("step", "any")
												.attr("inputmode", "decimal")
												.bool_attr("required", true),
										)
										.child(
											span()
												.attr("data-when", "kind=percent")
												.class("field__unit")
												.child(
													span()
														.class("visually-hidden")
														.text("Discount "),
												)
												.text("% off"),
										),
								),
						)
						.child(
							label()
								.class("field field--inline")
								.attr("data-when", "kind=amount")
								.attr("hidden", "")
								.child(span().text("Currency"))
								.child(
									input()
										.id("coupon-currency")
										.attr("name", "currency")
										.attr("value", "usd")
										.attr("maxlength", "3"),
								),
						),
				),
		)
		.child(
			fieldset()
				.class("field")
				.child(legend().text("How long"))
				.child(
					div()
						.class("segmented")
						.child(
							label()
								.child(
									input()
										.attr("type", "radio")
										.class("admin-radio")
										.attr("name", "duration")
										.attr("value", "once")
										.bool_attr("checked", true),
								)
								.text(" First invoice"),
						)
						.child(
							label()
								.child(
									input()
										.attr("type", "radio")
										.class("admin-radio")
										.attr("name", "duration")
										.attr("value", "repeating"),
								)
								.text(" Some months"),
						)
						.child(
							label()
								.child(
									input()
										.attr("type", "radio")
										.class("admin-radio")
										.attr("name", "duration")
										.attr("value", "forever"),
								)
								.text(" Forever"),
						),
				)
				.child(
					label()
						.class("field__row")
						.attr("data-when", "duration=repeating")
						.attr("hidden", "")
						.child(
							input()
								.id("coupon-months")
								.attr("name", "months")
								.attr("type", "number")
								.attr("min", "1")
								.attr("max", "36")
								.attr("value", "3"),
						)
						.child(span().class("field__unit").text("months")),
				),
		)
		.child(
			fieldset()
				.class("field")
				.child(legend().text("Who can use it"))
				.child(
					div()
						.class("segmented")
						.child(
							label()
								.child(
									input()
										.attr("type", "radio")
										.class("admin-radio")
										.attr("name", "visibility")
										.attr("value", "public")
										.bool_attr("checked", true),
								)
								.text(" Public code"),
						)
						.child(
							label()
								.child(
									input()
										.attr("type", "radio")
										.class("admin-radio")
										.attr("name", "visibility")
										.attr("value", "private"),
								)
								.text(" One project"),
						),
				)
				.child(
					label()
						.class("field")
						.attr("data-when", "visibility=public")
						.child(span().text("Code (Stripe makes one up if blank)"))
						.child(
							input()
								.id("coupon-code")
								.attr("name", "code")
								.attr("pattern", "[A-Za-z0-9-]{3,40}")
								.attr("autocapitalize", "characters")
								.attr("placeholder", "LAUNCH20"),
						),
				)
				.child(
					label()
						.class("field")
						.attr("data-when", "visibility=private")
						.attr("hidden", "")
						.child(span().text("Project"))
						.child(
							select()
								.id("coupon-project")
								.attr("name", "project")
								.child(option().attr("value", "").text("Pick a project")),
						),
				),
		)
		.child(
			details()
				.class("limits")
				.child(summary().text("Limits"))
				.child(
					label()
						.class("field")
						.child(span().text("Redemptions allowed"))
						.child(
							input()
								.id("coupon-max")
								.attr("name", "max")
								.attr("type", "number")
								.attr("min", "1"),
						),
				)
				.child(
					label()
						.class("field")
						.child(span().text("Last day it works (UTC)"))
						.child(
							input()
								.id("coupon-expires")
								.attr("name", "expires")
								.attr("type", "date"),
						),
				),
		)
		.child(
			button()
				.attr("type", "submit")
				.class("btn")
				.text("Create coupon"),
		)
		.child(
			p().id("coupon-status")
				.class("message")
				.attr("role", "status")
				.attr("data-coupon-status", ""),
		);

	let deck = div()
		.class("deck admin")
		.attr("data-admin", "")
		.child(
			header()
				.class("admin-head chip")
				.attr("data-chip", "0")
				.child(
					div()
						.class("admin-head__inner")
						.child(h1().class("page-title admin-head__title").text("Admin"))
						.child(
							p().class("admin-head__note")
								.attr("data-signed-out", "")
								.attr("hidden", "")
								.text("Operator console for canvist Cloud"),
						)
						.child(
							div()
								.class("admin-head__who")
								.attr("data-signed-in", "")
								.attr("hidden", "")
								.child(
									p().text("Signed in as ")
										.child(strong().attr("data-admin-who", "")),
								)
								.child(
									button()
										.attr("type", "button")
										.class("btn btn--ghost")
										.attr("data-sign-out", "")
										.text("Sign out"),
								),
						),
				),
		)
		.child(
			div()
				.class("admin-status")
				.attr("role", "status")
				.attr("data-admin-status", "")
				.text("Checking your session…"),
		)
		.child(
			section()
				.class("chip gate split")
				.attr("data-chip", "1")
				.attr("data-view", "sign-in")
				.attr("aria-labelledby", "gate-title")
				.attr("hidden", "")
				.child(
					div()
						.class("gate__intro")
						.child(h2().id("gate-title").class("gate__title").text("Sign in"))
						.child(
							p().class("gate__lede chip-muted")
								.raw_html(RawHtml::trusted(
									"Enter your admin email address. canvist sends a sign-in link \
									 that works for 15&nbsp;minutes.",
								)),
						),
				)
				.child(
					div()
						.class("gate__panel")
						.child(
							form()
								.class("gate__form")
								.attr("data-sign-in", "")
								.attr("novalidate", "")
								.child(label().attr("for", "admin-email").text("Email"))
								.child(
									div()
										.class("gate__row")
										.child(
											input()
												.id("admin-email")
												.attr("name", "email")
												.attr("type", "email")
												.attr("autocomplete", "email")
												.attr("placeholder", "owner@canvist.dev")
												.bool_attr("required", true),
										)
										.child(
											button()
												.attr("type", "submit")
												.class("btn")
												.text("Email me a link"),
										),
								),
						)
						.child(
							p().id("admin-sign-in-result")
								.class("message")
								.attr("role", "status")
								.attr("data-sign-in-result", ""),
						),
				),
		)
		.child(
			section()
				.class("dashboard")
				.attr("data-view", "dashboard")
				.attr("aria-label", "Dashboard")
				.attr("hidden", "")
				.child(
					div()
						.class("tabs")
						.attr("role", "tablist")
						.attr("aria-label", "Admin sections")
						.child(
							button()
								.attr("type", "button")
								.attr("role", "tab")
								.id("tab-analytics")
								.attr("aria-controls", "panel-analytics")
								.attr("aria-selected", "true")
								.attr("data-tab", "analytics")
								.text("Analytics"),
						)
						.child(
							button()
								.attr("type", "button")
								.attr("role", "tab")
								.id("tab-coupons")
								.attr("aria-controls", "panel-coupons")
								.attr("aria-selected", "false")
								.attr("tabindex", "-1")
								.attr("data-tab", "coupons")
								.text("Coupons"),
						)
						.child(
							button()
								.attr("type", "button")
								.attr("role", "tab")
								.id("tab-projects")
								.attr("aria-controls", "panel-projects")
								.attr("aria-selected", "false")
								.attr("tabindex", "-1")
								.attr("data-tab", "projects")
								.text("Projects"),
						),
				)
				.child(
					section()
						.id("panel-analytics")
						.attr("role", "tabpanel")
						.attr("aria-labelledby", "tab-analytics")
						.class("tab-panel")
						.child(
							div()
								.class("tab-panel__head")
								.child(h2().class("tab-panel__title").text("Website and Cloud"))
								.child(
									div()
										.class("range")
										.attr("role", "group")
										.attr("aria-label", "Period")
										.child(
											button()
												.attr("type", "button")
												.attr("aria-pressed", "false")
												.attr("data-days", "7")
												.text("7 days"),
										)
										.child(
											button()
												.attr("type", "button")
												.attr("aria-pressed", "true")
												.attr("data-days", "30")
												.text("30 days"),
										)
										.child(
											button()
												.attr("type", "button")
												.attr("aria-pressed", "false")
												.attr("data-days", "90")
												.text("90 days"),
										),
								),
						)
						.child(p().class("tab-panel__lede").text(
							"Counted on canvist’s own server: no stored IP addresses, no query \
							 strings, no bots, and nothing from browsers that ask not to be \
							 tracked. A visitor is a random ID in their browser’s storage.",
						))
						.child(
							div()
								.class("report")
								.attr("data-report", "")
								.text("Loading analytics…"),
						),
				)
				.child(
					section()
						.id("panel-coupons")
						.attr("role", "tabpanel")
						.attr("aria-labelledby", "tab-coupons")
						.class("tab-panel")
						.attr("hidden", "")
						.child(
							div()
								.class("tab-panel__head")
								.child(h2().class("tab-panel__title").text("Coupons")),
						)
						.child(p().class("tab-panel__lede").text(
							"Coupons live in Stripe. Anyone can use a public code at checkout. A \
							 private code only works for one project, and a project that already \
							 pays gets the discount straight away.",
						))
						.child(
							div().class("coupons-layout").child(coupon_form).child(
								section()
									.class("panel")
									.attr("aria-labelledby", "coupon-list-title")
									.child(
										h3().id("coupon-list-title")
											.class("panel-title")
											.attr("tabindex", "-1")
											.text("In Stripe"),
									)
									.child(
										p().id("coupon-list-status")
											.class("message")
											.attr("role", "status")
											.attr("data-coupon-list-status", ""),
									)
									.child(
										span()
											.id("coupon-copy-live")
											.class("visually-hidden")
											.attr("role", "status")
											.attr("data-coupon-copy-live", ""),
									)
									.child(
										ul().class("coupon-list")
											.attr("data-coupon-list", "")
											.child(li().class("empty").text("Loading coupons…")),
									),
							),
						),
				)
				.child(
					section()
						.id("panel-projects")
						.attr("role", "tabpanel")
						.attr("aria-labelledby", "tab-projects")
						.class("tab-panel")
						.attr("hidden", "")
						.child(
							div()
								.class("tab-panel__head")
								.child(h2().class("tab-panel__title").text("Projects")),
						)
						.child(
							p().class("tab-panel__lede")
								.text("The newest 500, with this month’s active documents."),
						)
						.child(
							div()
								.class("panel table-scroll")
								.attr("role", "region")
								.attr("aria-label", "Projects")
								.attr("data-projects", "")
								.text("Loading projects…"),
						),
				),
		)
		.child(
			HtmlElement::new("lk-island")
				.attr("data-lk-island", "AdminConsole")
				.attr("data-lk-props", "{}")
				.attr("hidden", ""),
		);

	let mut meta = PageMeta::new(
		"Admin",
		"The canvist admin dashboard: analytics, coupons and projects.",
		"/admin",
		origin,
	);
	meta.preload_mono = true;
	meta.robots = Some("noindex, nofollow");
	meta.analytics = false;
	meta.needs_wasm = true;
	meta.page_css = CSS_ADMIN;
	render_base_page(&meta, brand, HtmlNode::from(deck))
}
