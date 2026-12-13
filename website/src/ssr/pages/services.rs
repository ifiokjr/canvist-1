//! SSR renderers for `/services` and `/services/{sync,convert,history}`.

use leptoskit_web::html::*;

use crate::data::plans::PlanId;
use crate::data::plans::format_int;
use crate::data::plans::format_usd;
use crate::data::plans::format_usd_each;
use crate::data::plans::plan_by_id;
use crate::data::services::SERVICES;
use crate::data::services::Service;
use crate::data::services::ServiceStatus;
use crate::ssr::assets::BrandAssets;
use crate::ssr::assets::CSS_CODE_HIGHLIGHT;
use crate::ssr::assets::CSS_SERVICES;
use crate::ssr::assets::GITHUB_URL;
use crate::ssr::docs::DocsSite;
use crate::ssr::docs::highlight_code_block;
use crate::ssr::layout::PageMeta;
use crate::ssr::layout::render_base_page;

/// Renders `/services`.
pub fn render_services_index(origin: &str, brand: &BrandAssets) -> String {
	let early_access = format!("{GITHUB_URL}/issues/new?title=Early%20access%3A%20canvist%20Cloud");

	let mut list = ol().class("list");
	for (index, service) in SERVICES.iter().enumerate() {
		let data_status = match service.status {
			ServiceStatus::Next => "planned",
			ServiceStatus::Building => "building",
		};
		list = list.child(
			li().child(
				a().class("chip split")
					.attr("data-chip", (index + 1).to_string())
					.attr("href", format!("/services/{}", service.id))
					.child(
						h2().class("list__name")
							.text(service.name)
							.child(span().class("visually-hidden").text(".")),
					)
					.child(
						span()
							.class("list__body")
							.child(
								span().class("list__tag").child(
									span()
										.class("status")
										.attr("data-status", data_status)
										.child(span().class("visually-hidden").text("Status:"))
										.text(service.status_text)
										.child(span().class("visually-hidden").text(".")),
								),
							)
							.child(span().class("list__tagline").text(service.tagline))
							.raw_html(RawHtml::trusted(
								"<svg class=\"list__arrow\" viewBox=\"0 0 20 20\" width=\"20\" \
								 height=\"20\" aria-hidden=\"true\"><path d=\"M4 \
								 10h11m-4.5-4.5L15 10l-4.5 4.5\" fill=\"none\" \
								 stroke=\"currentColor\" stroke-width=\"2\" \
								 stroke-linecap=\"round\" stroke-linejoin=\"round\" /></svg>",
							)),
					),
			),
		);
	}

	let deck = div()
		.class("deck services-page")
		.child(
			section()
				.class("chip intro split split--rev")
				.attr("data-chip", "0")
				.attr("aria-labelledby", "services-title")
				.child(
					h1().id("services-title")
						.class("page-title intro__title")
						.text("The servers, run for you."),
				)
				.child(
					div()
						.class("intro__text")
						.child(p().class("intro__body").raw_html(RawHtml::trusted(
							"The editor is free and runs anywhere. When it needs a server \
							 (to&nbsp;sync, to convert, to remember), canvist Cloud can run it \
							 for you, or you can build that server from its public source and \
							 run&nbsp;it&nbsp;yourself.",
						)))
						.child(
							dl().class("legend")
								.attr("aria-label", "What the status tags mean")
								.child(
									div()
										.child(
											dt().child(
												span()
													.class("status")
													.attr("data-status", "building")
													.text("Early access"),
											),
										)
										.child(dd().text(
											"Live now. Projects are set up by hand, and billing \
											 runs in Stripe’s test mode, so nothing is charged \
											 yet.",
										)),
								)
								.child(
									div()
										.child(
											dt().child(
												span()
													.class("status")
													.attr("data-status", "planned")
													.text("Next"),
											),
										)
										.child(dd().text("Designed, and next to be built.")),
								),
						),
				),
		)
		.child(list)
		.child(
			section()
				.class("chip next")
				.attr("data-chip", "4")
				.attr("aria-labelledby", "next-title")
				.child(
					h2().id("next-title")
						.class("next__title")
						.text("Try it, price it, or run it yourself."),
				)
				.child(
					div()
						.class("next__actions")
						.child(
							a().class("btn next__primary")
								.attr("href", &early_access)
								.attr("aria-label", "Ask for early access on GitHub")
								.attr("data-capture", "services: early access")
								.text("Ask for early access")
								.raw_html(RawHtml::trusted(
									"<svg viewBox=\"0 0 16 16\" width=\"16\" height=\"16\" \
									 aria-hidden=\"true\" fill=\"currentColor\"><use \
									 href=\"#icon-github\" /></svg>",
								)),
						)
						.child(
							a().class("btn btn--ghost")
								.attr("href", "/pricing")
								.text("See preview pricing"),
						)
						.child(
							a().class("next__link")
								.attr("href", "/docs/cloud/self-hosting")
								.text("Read the self-hosting guide"),
						),
				),
		);

	let mut meta = PageMeta::new(
		"Services",
		"canvist Cloud runs Sync, Convert and History for you, billed per monthly active \
		 document. Every service is open source and self-hostable from the same source canvist \
		 deploys.",
		"/services",
		origin,
	);
	meta.page_css = CSS_SERVICES;
	render_base_page(&meta, brand, HtmlNode::from(deck))
}

/// Renders `/services/{sync,convert,history}`.
pub fn render_service_detail(
	index: usize,
	service: &Service,
	docs: &DocsSite,
	origin: &str,
	brand: &BrandAssets,
) -> String {
	let service_docs_route = format!("/docs/cloud/{}", service.id);
	let (docs_href, docs_published) = if docs.pages_by_route.contains_key(&service_docs_route) {
		(service_docs_route, true)
	} else if docs.has_cloud_docs {
		("/docs/cloud".to_owned(), false)
	} else {
		("/docs/quick-start".to_owned(), false)
	};

	let early_access = (service.status == ServiceStatus::Building).then(|| {
		format!(
			"{GITHUB_URL}/issues/new?title=Early%20access%3A%20{}",
			service.name
		)
	});
	let interest = (service.status == ServiceStatus::Next).then(|| {
		format!(
			"{GITHUB_URL}/issues/new?title=Interest%3A%20{}",
			service.name
		)
	});
	let provisional = service
		.example
		.label
		.to_ascii_lowercase()
		.contains("provisional");
	let language = service.example.lang.label();
	let highlighted_code = highlight_code_block(service.example.lang.fence(), service.example.code);

	let hobby = plan_by_id(PlanId::Hobby);
	let builder = plan_by_id(PlanId::Builder);
	let scale = plan_by_id(PlanId::Scale);
	let price = if service.status == ServiceStatus::Next {
		None
	} else {
		match service.id {
			"sync" => {
				Some(format!(
					"Free up to {} monthly active documents, then Builder at \
					 {}\u{00a0}a\u{00a0}month.",
					format_int(hobby.included_mads.unwrap_or(1_000)),
					format_usd(builder.monthly.unwrap_or(29.0))
				))
			}
			"convert" => {
				Some(format!(
					"{} a conversion on Builder, {} on Scale. Hobby conversions aren’t billed.",
					format_usd_each(builder.conversion_each.unwrap_or(0.01)),
					format_usd_each(scale.conversion_each.unwrap_or(0.005))
				))
			}
			_ => None,
		}
	};

	let data_status = match service.status {
		ServiceStatus::Next => "planned",
		ServiceStatus::Building => "building",
	};

	let mut actions = div().class("service__actions");
	if let Some(ref href) = early_access {
		actions = actions.child(
			a().class("btn")
				.attr("href", href)
				.attr(
					"data-capture",
					format!("service: {} early access", service.id),
				)
				.text("Ask for early access")
				.child(
					span()
						.class("visually-hidden")
						.text(format!(" to {} on GitHub", service.name)),
				)
				.raw_html(RawHtml::trusted(
					"<svg viewBox=\"0 0 16 16\" width=\"16\" height=\"16\" aria-hidden=\"true\" \
					 fill=\"currentColor\"><use href=\"#icon-github\" /></svg>",
				)),
		);
	}
	if let Some(ref href) = interest {
		actions = actions.child(
			a().class("btn")
				.attr("href", href)
				.attr("data-capture", format!("service: {} interest", service.id))
				.text("Tell us you need it")
				.child(span().class("visually-hidden").text(" on GitHub"))
				.raw_html(RawHtml::trusted(
					"<svg viewBox=\"0 0 16 16\" width=\"16\" height=\"16\" aria-hidden=\"true\" \
					 fill=\"currentColor\"><use href=\"#icon-github\" /></svg>",
				)),
		);
	}
	let has_primary = early_access.is_some() || interest.is_some();
	actions = actions.child(
		a().class(if has_primary { "btn btn--ghost" } else { "btn" })
			.attr("href", &docs_href)
			.text(if docs_published {
				format!("Read the {} docs", service.name)
			} else {
				"See where it stands".to_owned()
			}),
	);
	if price.is_none() {
		actions = actions.child(
			a().class("service__pricing")
				.attr("href", "/services/sync")
				.text("Use Sync today"),
		);
	}

	let mut lead = div()
		.class("service__lead")
		.child(p().class("service__tagline").text(service.tagline))
		.child(p().class("service__summary").text(service.summary))
		.child(actions);

	if let Some(ref price_line) = price {
		lead = lead.child(
			p().class("service__price")
				.text(format!("{price_line} "))
				.child(a().attr("href", "/pricing").text("See preview pricing")),
		);
	}
	if !docs_published {
		lead = lead.child(
			p().class("service__note")
				.text(format!("{}’s own docs come when it ships.", service.name)),
		);
	}

	let mut example_fig = figure().class("service__example").child(
		figcaption()
			.child(
				span()
					.class("service__lang")
					.attr("aria-hidden", "true")
					.text(language),
			)
			.child(span().class("service__caption").text(service.example.label)),
	);
	if !provisional {
		example_fig = example_fig.child(
			span()
				.class("service__tools")
				.child(
					button()
						.attr("type", "button")
						.class("service__copy")
						.attr("data-service-copy", "")
						.attr("data-copy-button", "")
						.attr("data-copy-copied", "Code copied to clipboard")
						.attr("data-copy-selected", "Code selected, ready to copy")
						.child(
							span()
								.class("service__copy-words")
								.child(
									span()
										.class("service__copy-sizer")
										.attr("aria-hidden", "true")
										.text("Selected"),
								)
								.child(
									span()
										.class("service__copy-label")
										.attr("data-copy-label", "")
										.attr("data-copy-word", "")
										.text("Copy"),
								),
						)
						.child(
							span()
								.class("visually-hidden")
								.text(format!(" {language} code")),
						),
				)
				.child(
					span()
						.class("visually-hidden")
						.attr("role", "status")
						.attr("data-copy-status", ""),
				),
		);
	}
	example_fig = example_fig.raw_html(RawHtml::trusted(highlighted_code));

	let mut sample_div = div().class("service__sample").child(example_fig);
	if let Some(note_html) = service.example.note_html {
		sample_div = sample_div.child(
			p().class("service__sample-note")
				.raw_html(RawHtml::trusted(note_html)),
		);
	}

	let mut does_list = ul().class("service__does");
	for line in service.does {
		does_list = does_list.child(li().text(*line));
	}

	let mut others_nav = nav()
		.class("service__others")
		.attr("aria-label", "Other services");
	for (other_idx, other) in SERVICES.iter().enumerate() {
		if other.id == service.id {
			continue;
		}
		let other_status = match other.status {
			ServiceStatus::Next => "planned",
			ServiceStatus::Building => "building",
		};
		others_nav = others_nav.child(
			a().class("chip")
				.attr("data-chip", (other_idx + 1).to_string())
				.attr("href", format!("/services/{}", other.id))
				.child(
					span()
						.class("service__other-head")
						.child(span().class("service__other-name").text(other.name))
						.raw_html(RawHtml::trusted(
							"<svg class=\"service__other-arrow\" viewBox=\"0 0 20 20\" \
							 width=\"20\" height=\"20\" aria-hidden=\"true\"><path d=\"M4 \
							 10h11m-4.5-4.5L15 10l-4.5 4.5\" fill=\"none\" \
							 stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" \
							 stroke-linejoin=\"round\" /></svg>",
						)),
				)
				.child(
					span().class("service__other-status").child(
						span()
							.class("status")
							.attr("data-status", other_status)
							.child(span().class("visually-hidden").text("Status:"))
							.text(other.status_text),
					),
				)
				.child(
					span()
						.class("service__other-line chip-muted")
						.text(other.tagline),
				),
		);
	}

	let mut deck = div()
		.class("deck service")
		.child(
			section()
				.class("chip service__hero split")
				.attr("data-chip", (index + 1).to_string())
				.attr("aria-labelledby", "service-title")
				.child(
					header()
						.class("service__head")
						.child(
							nav()
								.class("service__crumb")
								.attr("aria-label", "Breadcrumb")
								.child(
									ol().child(
										li().child(a().attr("href", "/services").text("Services")),
									)
									.child(li().attr("aria-current", "page").text(service.name)),
								),
						)
						.child(
							h1().id("service-title")
								.class("page-title service__title")
								.text(service.name),
						)
						.child(
							span()
								.class("status service__status")
								.attr("data-status", data_status)
								.child(span().class("visually-hidden").text("Status:"))
								.text(service.status_text),
						),
				)
				.child(lead)
				.child(sample_div),
		)
		.child(
			section()
				.class("beat service__body split")
				.attr("aria-labelledby", "does-title")
				.child(
					h2().id("does-title")
						.class("service__h2")
						.text("What it does"),
				)
				.child(does_list),
		);

	if service.status != ServiceStatus::Next {
		deck = deck.child(
			section()
				.class("chip selfhost split")
				.attr("data-chip", "4")
				.attr("aria-labelledby", "selfhost-title")
				.child(
					h2().id("selfhost-title")
						.class("selfhost__title")
						.text("Self-host the server we run."),
				)
				.child(
					div()
						.class("selfhost__text")
						.child(p().class("selfhost__body").text(format!(
							"{} canvist charges for operating the service, never for the code: \
							 the server is public domain like the editor.",
							service.self_host
						)))
						.child(
							p().class("selfhost__links")
								.child(
									a().attr("href", "/docs/cloud/self-hosting")
										.text("Read the self-hosting guide"),
								)
								.child(
									a().attr(
										"href",
										format!("{GITHUB_URL}/tree/main/services/cloud"),
									)
									.text("Source on GitHub"),
								),
						),
				),
		);
	}

	deck = deck.child(others_nav);

	let page_css = format!("{CSS_SERVICES}\n{CSS_CODE_HIGHLIGHT}");
	let title = format!("canvist {}", service.name);
	let description = format!("canvist {}: {}", service.name, service.summary);
	let path = format!("/services/{}", service.id);

	let mut meta = PageMeta::new(&title, &description, &path, origin);
	meta.preload_mono = true;
	meta.page_css = &page_css;
	render_base_page(&meta, brand, HtmlNode::from(deck))
}
