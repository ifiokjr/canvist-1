//! `AdminConsole` island (`/admin`):
//! Operator console communicating with `/v1/admin/*` proxied by `canvist-website`:
//! - Magic-link `#token=` hash trade & URL wipe + cookie session resume
//! - Sign-in / sign-out
//! - ARIA tabs (`Analytics`, `Coupons`, `Projects`)
//! - Analytics 7/30/90d delta tiles, interactive SVG bar chart + daily table + 6 top lists
//! - Coupons 5 presets, conditional form validation, Stripe list, copy pills, two-step delete
//! - Projects table + `"Give a coupon"` handoff

use std::cell::Cell;
use std::cell::RefCell;
use std::fmt::Write as _;
use std::rc::Rc;

use serde_json::Value;
use serde_json::json;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::Element;
use web_sys::Headers;
use web_sys::HtmlButtonElement;
use web_sys::HtmlDetailsElement;
use web_sys::HtmlElement;
use web_sys::HtmlFormElement;
use web_sys::HtmlInputElement;
use web_sys::HtmlSelectElement;
use web_sys::KeyboardEvent;
use web_sys::PointerEvent;
use web_sys::RequestCredentials;
use web_sys::RequestInit;
use web_sys::Response;
use web_sys::UrlSearchParams;

use crate::client::dom;
use crate::data::admin::Count;
use crate::data::admin::Coupon;
use crate::data::admin::Day;
use crate::data::admin::NewCoupon;
use crate::data::admin::PRESETS;
use crate::data::admin::Project;
use crate::data::admin::Report;
use crate::data::admin::column_path;
use crate::data::admin::columns;
use crate::data::admin::describe_discount;
use crate::data::admin::end_of_day;
use crate::data::admin::format_change;
use crate::data::admin::format_count;
use crate::data::admin::format_day;
use crate::data::admin::format_long_date;
use crate::data::admin::format_seconds;
use crate::data::admin::format_share;
use crate::data::admin::nice_ceiling;

#[derive(Clone, Debug)]
struct ApiError {
	status: u16,
	message: String,
}

async fn api_call(
	method: &str,
	path: &str,
	body: Option<&Value>,
) -> Result<Option<Value>, ApiError> {
	let win = dom::window().ok_or_else(|| {
		ApiError {
			status: 0,
			message: "Browser window unavailable.".to_owned(),
		}
	})?;
	let init = RequestInit::new();
	init.set_method(method);
	init.set_credentials(RequestCredentials::SameOrigin);
	if let Some(payload) = body {
		let json_str = serde_json::to_string(payload).unwrap_or_default();
		init.set_body(&JsValue::from_str(&json_str));
		if let Ok(headers) = Headers::new() {
			let _ = headers.set("Content-Type", "application/json");
			init.set_headers(&headers);
		}
	}

	let resp_val = JsFuture::from(win.fetch_with_str_and_init(path, &init))
		.await
		.map_err(|_| {
			ApiError {
				status: 0,
				message: "Could not reach canvist Cloud.".to_owned(),
			}
		})?;
	let resp: Response = resp_val.dyn_into().map_err(|_| {
		ApiError {
			status: 502,
			message: "Invalid response from server.".to_owned(),
		}
	})?;
	let status = resp.status();
	let text = match resp.text() {
		Ok(promise) => {
			JsFuture::from(promise)
				.await
				.ok()
				.and_then(|v| v.as_string())
				.unwrap_or_default()
		}
		Err(_) => String::new(),
	};
	let parsed: Option<Value> = if text.is_empty() {
		None
	} else {
		serde_json::from_str(&text).ok()
	};

	if !resp.ok() {
		let msg = parsed
			.as_ref()
			.and_then(|v| v.get("error"))
			.and_then(|e| e.get("message"))
			.and_then(Value::as_str)
			.map_or_else(|| format!("canvist Cloud answered {status}"), str::to_owned);
		return Err(ApiError {
			status,
			message: msg,
		});
	}

	Ok(parsed)
}

async fn api_current_admin() -> Result<Option<String>, ApiError> {
	let body = api_call("GET", "/v1/admin/session", None).await?;
	let Some(val) = body else {
		return Ok(None);
	};
	match val.get("admin") {
		Some(Value::Null) | None => Ok(None),
		Some(Value::String(email)) => Ok(Some(email.clone())),
		_ => {
			Err(ApiError {
				status: 502,
				message: "canvist Cloud sent no admin".to_owned(),
			})
		}
	}
}

async fn api_request_link(email: &str) -> Result<(), ApiError> {
	let _ = api_call(
		"POST",
		"/v1/admin/sign-in",
		Some(&json!({ "email": email })),
	)
	.await?;
	Ok(())
}

async fn api_start_session(token: &str) -> Result<String, ApiError> {
	let body = api_call(
		"POST",
		"/v1/admin/session",
		Some(&json!({ "token": token })),
	)
	.await?;
	body.and_then(|v| v.get("admin").and_then(Value::as_str).map(str::to_owned))
		.ok_or_else(|| {
			ApiError {
				status: 502,
				message: "canvist Cloud sent no admin".to_owned(),
			}
		})
}

async fn api_sign_out() -> Result<(), ApiError> {
	let _ = api_call("DELETE", "/v1/admin/session", None).await?;
	Ok(())
}

async fn api_report(days: u32) -> Result<Report, ApiError> {
	let body = api_call("GET", &format!("/v1/admin/analytics?days={days}"), None).await?;
	let val = body.ok_or_else(|| {
		ApiError {
			status: 502,
			message: "canvist Cloud sent no analytics report".to_owned(),
		}
	})?;
	serde_json::from_value(val).map_err(|_| {
		ApiError {
			status: 502,
			message: "Malformed analytics report".to_owned(),
		}
	})
}

async fn api_projects() -> Result<Vec<Project>, ApiError> {
	let body = api_call("GET", "/v1/admin/projects", None).await?;
	let arr = body
		.and_then(|mut v| v.get_mut("projects").map(Value::take))
		.ok_or_else(|| {
			ApiError {
				status: 502,
				message: "canvist Cloud sent no projects".to_owned(),
			}
		})?;
	serde_json::from_value(arr).map_err(|_| {
		ApiError {
			status: 502,
			message: "Malformed projects response".to_owned(),
		}
	})
}

async fn api_coupons() -> Result<Vec<Coupon>, ApiError> {
	let body = api_call("GET", "/v1/admin/coupons", None).await?;
	let arr = body
		.and_then(|mut v| v.get_mut("coupons").map(Value::take))
		.ok_or_else(|| {
			ApiError {
				status: 502,
				message: "canvist Cloud sent no coupons".to_owned(),
			}
		})?;
	serde_json::from_value(arr).map_err(|_| {
		ApiError {
			status: 502,
			message: "Malformed coupons response".to_owned(),
		}
	})
}

async fn api_create_coupon(payload: &NewCoupon) -> Result<(Coupon, bool), ApiError> {
	let val = serde_json::to_value(payload).unwrap_or(Value::Null);
	let body = api_call("POST", "/v1/admin/coupons", Some(&val)).await?;
	let Some(mut obj) = body else {
		return Err(ApiError {
			status: 502,
			message: "canvist Cloud sent no coupon".to_owned(),
		});
	};
	let applied = obj
		.get("applied_to_subscription")
		.and_then(Value::as_bool)
		.unwrap_or(false);
	let coupon_val = obj.get_mut("coupon").map(Value::take).ok_or_else(|| {
		ApiError {
			status: 502,
			message: "canvist Cloud sent no coupon".to_owned(),
		}
	})?;
	let coupon: Coupon = serde_json::from_value(coupon_val).map_err(|_| {
		ApiError {
			status: 502,
			message: "Malformed coupon".to_owned(),
		}
	})?;
	Ok((coupon, applied))
}

async fn api_delete_coupon(id: &str) -> Result<(), ApiError> {
	let encoded = js_sys::encode_uri_component(id)
		.as_string()
		.unwrap_or_else(|| id.to_owned());
	let _ = api_call("DELETE", &format!("/v1/admin/coupons/{encoded}"), None).await?;
	Ok(())
}

struct AdminState {
	root: HtmlElement,
	status: HtmlElement,
	sign_in_view: HtmlElement,
	dashboard_view: HtmlElement,
	signed_in: HtmlElement,
	signed_out_note: Option<HtmlElement>,
	days: Cell<u32>,
	report_token: Cell<u32>,
	projects: RefCell<Vec<Project>>,
}

fn announce(el: &Element, message: &str, tone: Option<&str>) {
	el.set_text_content(Some(message));
	match tone {
		Some(t) => {
			let _ = el.set_attribute("data-tone", t);
		}
		None => {
			let _ = el.remove_attribute("data-tone");
		}
	}
}

fn clear_announcement(el: &Element) {
	el.set_text_content(Some(""));
	let _ = el.remove_attribute("data-tone");
}

fn show_retry_error(target: &Element, message: &str, on_retry: impl Fn() + 'static) {
	let Some(doc) = dom::document() else {
		return;
	};
	target.set_inner_html("");
	let _ = target.set_attribute("data-tone", "error");
	if let Ok(p) = doc.create_element("p") {
		p.set_class_name("message");
		let _ = p.set_attribute("data-tone", "error");
		p.set_text_content(Some(message));
		let _ = target.append_child(&p);
	}
	if let Ok(el) = doc.create_element("button")
		&& let Ok(btn) = el.dyn_into::<HtmlButtonElement>()
	{
		btn.set_type("button");
		btn.set_class_name("btn btn--ghost");
		btn.set_text_content(Some("Try again"));
		dom::listen(&btn, "click", move |_| on_retry());
		let _ = target.append_child(&btn);
	}
}

impl AdminState {
	fn show_sign_in(&self, message: Option<&str>, move_focus: bool) {
		self.status.set_hidden(true);
		self.dashboard_view.set_hidden(true);
		self.signed_in.set_hidden(true);
		if let Some(ref note) = self.signed_out_note {
			note.set_hidden(false);
		}
		self.sign_in_view.set_hidden(false);
		if let Some(result) =
			dom::query_in::<HtmlElement>(&self.sign_in_view, "[data-sign-in-result]")
		{
			if let Some(msg) = message {
				announce(&result, msg, Some("error"));
			} else {
				clear_announcement(&result);
			}
		}
		if move_focus
			&& let Some(input) =
				dom::query_in::<HtmlInputElement>(&self.sign_in_view, "#admin-email")
		{
			let _ = input.focus();
		}
	}

	fn select_tab(&self, name: &str, focus: bool) {
		for tab in dom::query_all_in::<HtmlButtonElement>(&self.root, r#"[role="tab"]"#) {
			let selected = tab.get_attribute("data-tab").as_deref() == Some(name);
			let _ = tab.set_attribute("aria-selected", if selected { "true" } else { "false" });
			tab.set_tab_index(if selected { 0 } else { -1 });
			if let Some(panel_id) = tab.get_attribute("aria-controls")
				&& let Some(panel) =
					dom::query_in::<HtmlElement>(&self.root, &format!("#{panel_id}"))
			{
				panel.set_hidden(!selected);
			}
			if selected && focus {
				let _ = tab.focus();
			}
		}
	}

	fn show_dashboard(self: &Rc<Self>, admin_email: &str) {
		let from_sign_in = !self.sign_in_view.hidden();
		self.status.set_hidden(true);
		self.sign_in_view.set_hidden(true);
		self.dashboard_view.set_hidden(false);
		self.signed_in.set_hidden(false);
		if let Some(ref note) = self.signed_out_note {
			note.set_hidden(true);
		}
		if let Some(who) = dom::query_in::<HtmlElement>(&self.root, "[data-admin-who]") {
			who.set_text_content(Some(admin_email));
		}
		if from_sign_in
			&& let Some(tab) = dom::query_in::<HtmlElement>(&self.root, "#tab-analytics")
		{
			let _ = tab.focus();
		}
		self.load_report();
		self.load_projects_and_coupons();
	}

	fn load_report(self: &Rc<Self>) {
		let Some(panel) = dom::query_in::<HtmlElement>(&self.root, "#panel-analytics") else {
			return;
		};
		let Some(report_target) = dom::query_in::<HtmlElement>(&panel, "[data-report]") else {
			return;
		};
		let req_id = self.report_token.get() + 1;
		self.report_token.set(req_id);
		let days = self.days.get();
		let _ = panel.set_attribute("aria-busy", "true");

		let st = self.clone();
		wasm_bindgen_futures::spawn_local(async move {
			let res = api_report(days).await;
			if st.report_token.get() != req_id {
				return;
			}
			let _ = panel.remove_attribute("aria-busy");
			match res {
				Ok(report) => render_report(&report_target, &report, days),
				Err(err) => {
					let st_retry = st.clone();
					show_retry_error(&report_target, &err.message, move || st_retry.load_report());
				}
			}
		});
	}

	fn load_projects_and_coupons(self: &Rc<Self>) {
		let Some(panel) = dom::query_in::<HtmlElement>(&self.root, "#panel-projects") else {
			return;
		};
		let Some(target) = dom::query_in::<HtmlElement>(&panel, "[data-projects]") else {
			return;
		};
		let _ = panel.set_attribute("aria-busy", "true");

		let st = self.clone();
		wasm_bindgen_futures::spawn_local(async move {
			let res = api_projects().await;
			let _ = panel.remove_attribute("aria-busy");
			match res {
				Ok(list) => {
					st.projects.borrow_mut().clone_from(&list);
					populate_project_select(&st.root, &list);
					render_projects(&st, &target, &list);
				}
				Err(err) => {
					let st_retry = st.clone();
					show_retry_error(&target, &err.message, move || {
						st_retry.load_projects_and_coupons();
					});
				}
			}
			st.load_coupons();
		});
	}

	fn load_coupons(self: &Rc<Self>) {
		let Some(list_el) = dom::query_in::<HtmlElement>(&self.root, "[data-coupon-list]") else {
			return;
		};
		let st = self.clone();
		wasm_bindgen_futures::spawn_local(async move {
			match api_coupons().await {
				Ok(coupons) => render_coupons(&st, &list_el, &coupons),
				Err(err) => {
					let st_retry = st.clone();
					show_retry_error(&list_el, &err.message, move || st_retry.load_coupons());
				}
			}
		});
	}

	fn give_coupon_to(&self, project: &Project) {
		self.select_tab("coupons", false);
		if let Some(form) = dom::query_in::<HtmlFormElement>(&self.root, "[data-coupon-form]") {
			set_radio(&form, "visibility", "private");
			if let Some(sel) = dom::query_in::<HtmlSelectElement>(&form, "#coupon-project") {
				sel.set_value(&project.id);
			}
			sync_coupon_form(&form);
			if let Some(name_in) = dom::query_in::<HtmlInputElement>(&form, "#coupon-name") {
				let _ = name_in.focus();
			}
		}
	}

	fn sign_in_with_link(self: &Rc<Self>, token: String) {
		if let Some(win) = dom::window()
			&& let Ok(hist) = win.history()
			&& let Ok(pathname) = win.location().pathname()
		{
			let _ = hist.replace_state_with_url(&JsValue::NULL, "", Some(&pathname));
		}
		let st = self.clone();
		wasm_bindgen_futures::spawn_local(async move {
			match api_start_session(&token).await {
				Ok(admin) => st.show_dashboard(&admin),
				Err(err) if err.status == 404 => {
					st.status.set_hidden(false);
					announce(
						&st.status,
						"Admin is not set up on this server: set CANVIST_ADMIN_EMAILS and \
						 CANVIST_ADMIN_URL.",
						Some("error"),
					);
				}
				Err(err) if err.status == 400 || err.status == 401 => {
					st.show_sign_in(Some("That link has expired. Ask for a new one."), true);
				}
				Err(err) => {
					st.show_sign_in(
						Some(&format!(
							"{} Ask for a new link or try again in a moment.",
							err.message
						)),
						true,
					);
				}
			}
		});
	}

	fn resume_session(self: &Rc<Self>) {
		let st = self.clone();
		wasm_bindgen_futures::spawn_local(async move {
			match api_current_admin().await {
				Ok(Some(admin)) => st.show_dashboard(&admin),
				Ok(None) => st.show_sign_in(None, false),
				Err(err) if err.status == 401 => st.show_sign_in(None, false),
				Err(err) if err.status == 404 => {
					st.status.set_hidden(false);
					announce(
						&st.status,
						"Admin is not set up on this server: set CANVIST_ADMIN_EMAILS and \
						 CANVIST_ADMIN_URL.",
						Some("error"),
					);
				}
				Err(err) => {
					st.status.set_hidden(false);
					let st_retry = st.clone();
					show_retry_error(&st.status, &err.message, move || st_retry.resume_session());
				}
			}
		});
	}
}

fn link_token() -> Option<String> {
	let hash = dom::window()?.location().hash().ok()?;
	let stripped = hash.strip_prefix('#').unwrap_or(&hash);
	let params = UrlSearchParams::new_with_str(stripped).ok()?;
	params.get("token").filter(|s| !s.is_empty())
}

fn escape_html(s: &str) -> String {
	s.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
		.replace('"', "&quot;")
}

fn format_delta_html(change: &str, days: u32) -> String {
	let span = format!("{days}\u{00a0}days");
	if change == "new" {
		format!("None in the {span} before")
	} else if change == "no change" {
		format!("No change on the {span} before")
	} else if let Some(rest) = change.strip_prefix('−') {
		format!(
			"<span class=\"admin-minus\">−</span>{} on the {span} before",
			escape_html(rest)
		)
	} else {
		format!("{} on the {span} before", escape_html(change))
	}
}

fn render_report(target: &HtmlElement, report: &Report, days_count: u32) {
	let Some(doc) = dom::document() else {
		return;
	};
	let _ = target.remove_attribute("data-tone");
	target.set_inner_html("");

	// 1. Headline KPI tiles.
	let tiles_data = [
		(
			"Visitors",
			format_count(report.summary.visitors),
			format_change(
				report.summary.visitors as f64,
				report.previous.visitors as f64,
			),
		),
		(
			"Sessions",
			format_count(report.summary.sessions),
			format_change(
				report.summary.sessions as f64,
				report.previous.sessions as f64,
			),
		),
		(
			"Page views",
			format_count(report.summary.pageviews),
			format_change(
				report.summary.pageviews as f64,
				report.previous.pageviews as f64,
			),
		),
		(
			"Bounce rate",
			format_share(report.summary.bounce_rate),
			format_change(report.summary.bounce_rate, report.previous.bounce_rate),
		),
		(
			"Time per session",
			format_seconds(report.summary.average_session_seconds),
			format_change(
				report.summary.average_session_seconds,
				report.previous.average_session_seconds,
			),
		),
	];
	let mut tiles_html = String::from("<dl class=\"tiles\">");
	for (label, value, change) in tiles_data {
		tiles_html.push_str("<div class=\"tile\"><dt class=\"tile__label\">");
		tiles_html.push_str(label);
		tiles_html.push_str("</dt><dd class=\"tile__value\">");
		tiles_html.push_str(&escape_html(&value));
		tiles_html.push_str("</dd><dd class=\"tile__change\">");
		tiles_html.push_str(&format_delta_html(&change, days_count));
		tiles_html.push_str("</dd></div>");
	}
	tiles_html.push_str("</dl>");
	if let Ok(wrap) = doc.create_element("div") {
		wrap.set_inner_html(&tiles_html);
		if let Some(dl) = wrap.first_element_child() {
			let _ = target.append_child(&dl);
		}
	}

	// 2. Daily visitors interactive SVG chart + accessible table.
	if let Some(chart_el) = build_chart(&doc, &report.days) {
		let _ = target.append_child(&chart_el);
	}

	// 3. Six proportional top lists.
	let lists: &[(&str, &str, &[Count])] = &[
		("Pages", "No page views yet.", &report.pages),
		("Sources", "No sessions yet.", &report.sources),
		("Devices", "No page views yet.", &report.devices),
		("Browsers", "No page views yet.", &report.browsers),
		(
			"Clicks on the site",
			"No tracked clicks yet.",
			&report.site_events,
		),
		(
			"Product events",
			"No projects or checkouts yet.",
			&report.server_events,
		),
	];
	let mut grid_html = String::from("<div class=\"lists\">");
	for &(title, empty, rows) in lists {
		grid_html.push_str("<section class=\"panel\">");
		grid_html.push_str("<h3 class=\"panel-title\">");
		grid_html.push_str(title);
		grid_html.push_str("</h3>");
		if rows.is_empty() {
			grid_html.push_str("<p class=\"empty\">");
			grid_html.push_str(empty);
			grid_html.push_str("</p>");
		} else {
			let top = rows.iter().map(|r| r.count).max().unwrap_or(1).max(1) as f64;
			grid_html.push_str("<ol class=\"top-list\">");
			for item in rows {
				let share = (item.count as f64) / top;
				let _ = write!(
					grid_html,
					"<li class=\"top-list__row\" style=\"--share:{share:.4}\"><span \
					 class=\"top-list__name\">{}</span><span class=\"top-list__count \
					 code-label\">{}</span></li>",
					escape_html(&item.key),
					format_count(item.count)
				);
			}
			grid_html.push_str("</ol>");
		}
		grid_html.push_str("</section>");
	}
	grid_html.push_str("</div>");
	if let Ok(wrap) = doc.create_element("div") {
		wrap.set_inner_html(&grid_html);
		if let Some(grid) = wrap.first_element_child() {
			let _ = target.append_child(&grid);
		}
	}
}

fn build_chart(doc: &web_sys::Document, days: &[Day]) -> Option<Element> {
	let width = 720.0_f64;
	let height = 184.0_f64;
	let max_v = days.iter().map(|d| d.visitors).max().unwrap_or(0);
	let raw = nice_ceiling(max_v);
	let ceiling = if raw < 2 {
		2
	} else if raw.is_multiple_of(2) {
		raw
	} else {
		raw + 1
	};
	let placed = columns(days, width, height, ceiling);
	let total: u64 = days.iter().map(|d| d.visitors).sum();

	let section = doc.create_element("section").ok()?;
	section.set_class_name("panel chart");

	let mut paths_svg = String::new();
	for tick in [0u64, ceiling / 2, ceiling] {
		let y = height - (tick as f64 / ceiling as f64) * height;
		let _ = write!(
			paths_svg,
			"<line x1=\"0\" x2=\"{width}\" y1=\"{y:.2}\" y2=\"{y:.2}\"></line>"
		);
	}
	let mut cols_svg = String::new();
	for (i, col) in placed.iter().enumerate() {
		let _ = write!(
			cols_svg,
			"<path class=\"chart__column\" data-col=\"{i}\" d=\"{}\"></path>",
			column_path(col)
		);
	}

	let first_label = days.first().map(|d| format_day(d.day)).unwrap_or_default();
	let last_label = days.last().map(|d| format_day(d.day)).unwrap_or_default();

	let mut table_rows = String::new();
	for day in days {
		let _ = write!(
			table_rows,
			"<tr><td>{}</td><td class=\"code-label\">{}</td><td class=\"code-label\">{}</td></tr>",
			escape_html(&format_day(day.day)),
			format_count(day.visitors),
			format_count(day.pageviews)
		);
	}

	section.set_inner_html(&format!(
		r#"<h3 class="panel-title">Visitors per day</h3>
		<div class="chart__frame">
			<div class="chart__y code-label" aria-hidden="true"><span>{}</span><span>{}</span><span>0</span></div>
			<div class="chart__plot">
				<svg viewBox="0 0 {width} {height}" preserveAspectRatio="none" role="img" aria-label="Visitors per day: {} in all.">
					<g class="chart__axis" aria-hidden="true">{paths_svg}</g>
					{cols_svg}
				</svg>
				<div class="chart__tooltip" role="presentation" hidden></div>
				<div class="chart__overlay" role="slider" tabindex="0" aria-label="Inspect daily visitors" aria-valuemin="1" aria-valuemax="{}" aria-valuenow="{}"></div>
			</div>
			<div class="chart__x code-label" aria-hidden="true"><span>{}</span><span>{}</span></div>
		</div>
		<p class="visually-hidden" aria-live="polite" data-chart-live></p>
		<details class="chart__table-fold"><summary>Daily numbers</summary><table><thead><tr><th>Day</th><th>Visitors</th><th>Page views</th></tr></thead><tbody>{table_rows}</tbody></table></details>"#,
		format_count(ceiling),
		format_count(ceiling / 2),
		format_count(total),
		placed.len().max(1),
		placed.len().max(1),
		escape_html(&first_label),
		escape_html(&last_label),
	));

	// Wire pointer & keyboard inspection over `.chart__overlay`.
	if !placed.is_empty()
		&& let (Some(overlay), Some(tooltip)) = (
			dom::query_in::<HtmlElement>(&section, ".chart__overlay"),
			dom::query_in::<HtmlElement>(&section, ".chart__tooltip"),
		) {
		let days_vec: Rc<Vec<Day>> = Rc::new(days.to_vec());
		let active = Rc::new(Cell::new(-1isize));
		let live = dom::query_in::<HtmlElement>(&section, "[data-chart-live]");
		let sec_ref = section.clone();

		let show_idx = {
			let days_vec = days_vec.clone();
			let active = active.clone();
			let tooltip = tooltip.clone();
			let overlay = overlay.clone();
			let live = live.clone();
			let sec_ref = sec_ref.clone();
			Rc::new(move |idx: usize, announce_sr: bool| {
				let Some(day) = days_vec.get(idx) else {
					return;
				};
				let prev = active.get();
				if prev >= 0
					&& let Some(old) = sec_ref
						.query_selector(&format!("[data-col=\"{prev}\"]"))
						.ok()
						.flatten()
				{
					let _ = old.remove_attribute("data-active");
				}
				active.set(idx as isize);
				if let Some(bar) = sec_ref
					.query_selector(&format!("[data-col=\"{idx}\"]"))
					.ok()
					.flatten()
				{
					let _ = bar.set_attribute("data-active", "");
				}
				let summary = format!(
					"{}: {} {}, {} {}",
					format_day(day.day),
					format_count(day.visitors),
					if day.visitors == 1 {
						"visitor"
					} else {
						"visitors"
					},
					format_count(day.pageviews),
					if day.pageviews == 1 {
						"page view"
					} else {
						"page views"
					}
				);
				tooltip.set_text_content(Some(&summary));
				tooltip.set_hidden(false);
				let pct = ((idx as f64 + 0.5) / (days_vec.len() as f64) * 100.0).clamp(8.0, 92.0);
				let _ = tooltip.style().set_property("left", &format!("{pct:.1}%"));
				let _ = overlay.set_attribute("aria-valuenow", &(idx + 1).to_string());
				let _ = overlay.set_attribute("aria-valuetext", &summary);
				if announce_sr && let Some(ref l) = live {
					l.set_text_content(Some(&summary));
				}
			})
		};

		let show_ptr = show_idx.clone();
		let ov_ptr = overlay.clone();
		let count = days_vec.len();
		dom::listen(&overlay, "pointermove", move |event| {
			let Ok(pe) = event.dyn_into::<PointerEvent>() else {
				return;
			};
			let rect = ov_ptr.get_bounding_client_rect();
			if rect.width() <= 0.0 {
				return;
			}
			let frac = ((f64::from(pe.client_x()) - rect.left()) / rect.width()).clamp(0.0, 0.9999);
			show_ptr((frac * count as f64) as usize, false);
		});

		let tt_leave = tooltip.clone();
		let act_leave = active.clone();
		let sec_leave = section.clone();
		dom::listen(&overlay, "pointerleave", move |_| {
			let prev = act_leave.replace(-1);
			if prev >= 0
				&& let Some(old) = sec_leave
					.query_selector(&format!("[data-col=\"{prev}\"]"))
					.ok()
					.flatten()
			{
				let _ = old.remove_attribute("data-active");
			}
			tt_leave.set_hidden(true);
		});

		let show_key = show_idx.clone();
		let act_key = active.clone();
		dom::listen(&overlay, "keydown", move |event| {
			let Ok(ke) = event.dyn_into::<KeyboardEvent>() else {
				return;
			};
			let cur = if act_key.get() < 0 {
				count.saturating_sub(1)
			} else {
				act_key.get() as usize
			};
			let next = match ke.key().as_str() {
				"ArrowLeft" => Some(cur.saturating_sub(1)),
				"ArrowRight" => Some((cur + 1).min(count.saturating_sub(1))),
				"Home" => Some(0),
				"End" => Some(count.saturating_sub(1)),
				_ => None,
			};
			if let Some(n) = next {
				ke.prevent_default();
				show_key(n, true);
			}
		});
	}

	Some(section)
}

fn populate_project_select(root: &HtmlElement, projects: &[Project]) {
	let Some(sel) = dom::query_in::<HtmlSelectElement>(root, "#coupon-project") else {
		return;
	};
	let prev = sel.value();
	let mut html = String::from("<option value=\"\">Pick a project</option>");
	for p in projects {
		let _ = write!(
			html,
			"<option value=\"{}\">{} ({})</option>",
			escape_html(&p.id),
			escape_html(&p.name),
			escape_html(&p.plan)
		);
	}
	sel.set_inner_html(&html);
	if !prev.is_empty() {
		sel.set_value(&prev);
	}
}

fn render_projects(state: &Rc<AdminState>, target: &HtmlElement, projects: &[Project]) {
	let Some(doc) = dom::document() else {
		return;
	};
	let _ = target.remove_attribute("data-tone");
	if projects.is_empty() {
		target.set_inner_html("<p class=\"empty\">No projects yet.</p>");
		return;
	}

	let Ok(table) = doc.create_element("table") else {
		return;
	};
	table.set_class_name("projects");
	let _ = table.set_attribute("role", "table");
	table.set_inner_html(
		r#"<thead role="rowgroup"><tr role="row"><th scope="col" role="columnheader">Project</th><th scope="col" role="columnheader">Plan</th><th scope="col" role="columnheader">Documents this month</th><th scope="col" role="columnheader">Subscription</th><th scope="col" role="columnheader"><span class="visually-hidden">Actions</span></th></tr></thead><tbody role="rowgroup"></tbody>"#,
	);
	let Some(tbody) = dom::query_in::<Element>(&table, "tbody") else {
		return;
	};

	for proj in projects {
		let Ok(tr) = doc.create_element("tr") else {
			continue;
		};
		let _ = tr.set_attribute("role", "row");
		let standing_label = match proj.standing.as_str() {
			"ok" => "Within plan",
			"approaching" => "Near the limit",
			"over" => "Over, billed",
			"capped" => "At the free cap",
			other => other,
		};
		let included = proj
			.included_documents
			.map_or_else(|| "custom".to_owned(), format_count);
		let usage = format!("{} of {included}", format_count(proj.active_documents));
		let sub_raw = proj.subscription_status.as_deref();
		let sub_alert = matches!(sub_raw, Some("past_due" | "unpaid"));
		let sub_text = match sub_raw {
			None => "None".to_owned(),
			Some(s) => {
				let clean = s.replace('_', " ");
				let mut chars = clean.chars();
				match chars.next() {
					Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
					None => "None".to_owned(),
				}
			}
		};
		let name_id = format!("project-name-{}", proj.id);

		tr.set_inner_html(&format!(
			r#"<th scope="row" role="rowheader"><span id="{}" class="projects__name">{}</span><span class="projects__id code-label">{}</span></th>
			<td role="cell" class="projects__plan" data-label="Plan">{}</td>
			<td role="cell" data-label="Documents this month"><span class="code-label">{}</span><span class="projects__standing" data-standing="{}">{}</span></td>
			<td role="cell" class="projects__sub" data-label="Subscription"{}>{}</td>
			<td role="cell" class="projects__action" data-label="Action"><button type="button" class="link-button" aria-describedby="{}">Give a coupon</button></td>"#,
			escape_html(&name_id),
			escape_html(&proj.name),
			escape_html(&proj.id),
			escape_html(&proj.plan),
			escape_html(&usage),
			escape_html(&proj.standing),
			escape_html(standing_label),
			if sub_alert { " data-alert=\"true\"" } else { "" },
			escape_html(&sub_text),
			escape_html(&name_id),
		));

		if let Some(btn) = dom::query_in::<HtmlButtonElement>(&tr, "button") {
			let st = state.clone();
			let p_clone = proj.clone();
			dom::listen(&btn, "click", move |_| st.give_coupon_to(&p_clone));
		}
		let _ = tbody.append_child(&tr);
	}

	target.set_inner_html("");
	let _ = target.append_child(&table);
}

fn render_coupons(state: &Rc<AdminState>, list_el: &HtmlElement, coupons: &[Coupon]) {
	let Some(doc) = dom::document() else {
		return;
	};
	let _ = list_el.remove_attribute("data-tone");
	if coupons.is_empty() {
		list_el.set_inner_html("<li class=\"empty\">No coupons in Stripe yet.</li>");
		return;
	}
	list_el.set_inner_html("");
	let copy_live = dom::query_in::<HtmlElement>(&state.root, "[data-coupon-copy-live]");
	let list_status = dom::query_in::<HtmlElement>(&state.root, "[data-coupon-list-status]");

	for coupon in coupons {
		let Ok(li) = doc.create_element("li") else {
			continue;
		};
		li.set_class_name("coupon");
		let name = coupon
			.name
			.as_deref()
			.filter(|s| !s.is_empty())
			.unwrap_or(&coupon.id);
		let vis = if coupon.visibility.is_empty() {
			"public"
		} else {
			coupon.visibility.as_str()
		};
		let discount_desc = describe_discount(coupon);
		let mut meta_parts = vec![format!(
			"{} {}",
			format_count(coupon.times_redeemed),
			if coupon.times_redeemed == 1 {
				"redemption"
			} else {
				"redemptions"
			}
		)];
		if let Some(max) = coupon.codes.iter().find_map(|c| c.max_redemptions) {
			meta_parts.push(format!("limit {}", format_count(max)));
		}
		if let Some(exp) = coupon.codes.iter().find_map(|c| c.expires_at) {
			let iso = format_day(exp * 1000);
			meta_parts.push(format!("until {}", format_long_date(&iso)));
		}

		let mut codes_html = String::new();
		for code in &coupon.codes {
			let _ = write!(
				codes_html,
				r#"<button type="button" class="coupon__code code-label" data-copy-code="{}">{}</button>"#,
				escape_html(&code.code),
				escape_html(&code.code)
			);
		}

		li.set_inner_html(&format!(
			r#"<div class="coupon__head">
				<div>
					<h4 class="coupon__name">{}</h4>
					<p class="coupon__desc">{}</p>
				</div>
				<span class="status" data-status="{}">{}</span>
			</div>
			<div class="coupon__codes">{codes_html}</div>
			<div class="coupon__foot">
				<span class="coupon__meta">{}</span>
				<button type="button" class="link-button" data-delete-ask>Delete</button>
				<span class="coupon__confirm" hidden>
					<span>Delete in Stripe?</span>
					<button type="button" class="link-button" data-delete-yes>Yes, delete</button>
					<button type="button" class="link-button" data-delete-no>Cancel</button>
				</span>
			</div>"#,
			escape_html(name),
			escape_html(&discount_desc),
			if vis == "private" {
				"planned"
			} else {
				"building"
			},
			if vis == "private" {
				"Private"
			} else {
				"Public"
			},
			escape_html(&meta_parts.join(" · ")),
		));

		for code_btn in dom::query_all_in::<HtmlButtonElement>(&li, "[data-copy-code]") {
			let code_str = code_btn.get_attribute("data-copy-code").unwrap_or_default();
			let live_ref = copy_live.clone();
			let btn_ref = code_btn.clone();
			dom::listen(&code_btn, "click", move |_| {
				let c = code_str.clone();
				let l = live_ref.clone();
				let b = btn_ref.clone();
				let node: web_sys::Node = b.clone().into();
				dom::copy_with_fallback(&code_str, Some(node), move |copied| {
					if let Some(ref live_el) = l {
						live_el.set_text_content(Some(&format!(
							"Code {c} {}",
							if copied { "copied" } else { "selected" }
						)));
					}
					let orig = b.text_content().unwrap_or_else(|| c.clone());
					b.set_text_content(Some(if copied { "Copied" } else { "Selected" }));
					dom::set_timeout(1400, move || b.set_text_content(Some(&orig)));
				});
			});
		}

		if let (Some(ask), Some(confirm), Some(yes), Some(no)) = (
			dom::query_in::<HtmlButtonElement>(&li, "[data-delete-ask]"),
			dom::query_in::<HtmlElement>(&li, ".coupon__confirm"),
			dom::query_in::<HtmlButtonElement>(&li, "[data-delete-yes]"),
			dom::query_in::<HtmlButtonElement>(&li, "[data-delete-no]"),
		) {
			let ask_c = ask.clone();
			let conf_c = confirm.clone();
			dom::listen(&ask, "click", move |_| {
				ask_c.set_hidden(true);
				conf_c.set_hidden(false);
			});
			let ask_n = ask.clone();
			let conf_n = confirm.clone();
			dom::listen(&no, "click", move |_| {
				conf_n.set_hidden(true);
				ask_n.set_hidden(false);
			});

			let coupon_id = coupon.id.clone();
			let st = state.clone();
			let status_el = list_status.clone();
			let yes_btn = yes.clone();
			dom::listen(&yes, "click", move |_| {
				yes_btn.set_disabled(true);
				let id = coupon_id.clone();
				let st_inner = st.clone();
				let status_inner = status_el.clone();
				let yes_inner = yes_btn.clone();
				wasm_bindgen_futures::spawn_local(async move {
					match api_delete_coupon(&id).await {
						Ok(()) => {
							if let Some(ref s) = status_inner {
								announce(s, "Coupon deleted.", None);
							}
							st_inner.load_coupons();
						}
						Err(err) => {
							yes_inner.set_disabled(false);
							if let Some(ref s) = status_inner {
								announce(s, &err.message, Some("error"));
							}
						}
					}
				});
			});
		}

		let _ = list_el.append_child(&li);
	}
}

fn radio_value(form: &HtmlFormElement, name: &str) -> String {
	for input in dom::query_all_in::<HtmlInputElement>(form, &format!(r#"input[name="{name}"]"#)) {
		if input.checked() {
			return input.value();
		}
	}
	String::new()
}

fn set_radio(form: &HtmlFormElement, name: &str, value: &str) {
	for input in dom::query_all_in::<HtmlInputElement>(form, &format!(r#"input[name="{name}"]"#)) {
		input.set_checked(input.value() == value);
	}
}

fn sync_coupon_form(form: &HtmlFormElement) {
	let kind = radio_value(form, "kind");
	let duration = radio_value(form, "duration");
	let visibility = radio_value(form, "visibility");
	for group in dom::query_all_in::<HtmlElement>(form, "[data-when]") {
		if let Some(cond) = group.get_attribute("data-when")
			&& let Some((k, v)) = cond.split_once('=')
		{
			let cur = match k {
				"kind" => kind.as_str(),
				"duration" => duration.as_str(),
				"visibility" => visibility.as_str(),
				_ => "",
			};
			group.set_hidden(cur != v);
		}
	}
}

fn wire_coupon_form(state: &Rc<AdminState>) {
	let Some(form) = dom::query_in::<HtmlFormElement>(&state.root, "[data-coupon-form]") else {
		return;
	};
	sync_coupon_form(&form);

	for radio in dom::query_all_in::<HtmlInputElement>(&form, r#"input[type="radio"]"#) {
		let f = form.clone();
		dom::listen(&radio, "change", move |_| sync_coupon_form(&f));
	}

	for btn in dom::query_all_in::<HtmlButtonElement>(&form, "[data-preset]") {
		let idx = btn
			.get_attribute("data-preset")
			.and_then(|s| s.parse::<usize>().ok())
			.unwrap_or(0);
		let f = form.clone();
		dom::listen(&btn, "click", move |_| {
			let Some(preset) = PRESETS.get(idx) else {
				return;
			};
			if let Some(name) = dom::query_in::<HtmlInputElement>(&f, "#coupon-name") {
				name.set_value(preset.name);
			}
			set_radio(&f, "kind", "percent");
			if let Some(amt) = dom::query_in::<HtmlInputElement>(&f, "#coupon-amount") {
				amt.set_value(&format!("{}", preset.percent_off));
			}
			set_radio(&f, "duration", preset.duration);
			if let Some(m) = preset.duration_in_months
				&& let Some(months) = dom::query_in::<HtmlInputElement>(&f, "#coupon-months")
			{
				months.set_value(&m.to_string());
			}
			set_radio(&f, "visibility", preset.visibility);
			sync_coupon_form(&f);
		});
	}

	let st = state.clone();
	let form_ref = form.clone();
	dom::listen(&form, "submit", move |event| {
		event.prevent_default();
		let Some(status_el) = dom::query_in::<HtmlElement>(&form_ref, "[data-coupon-status]")
		else {
			return;
		};
		let name_in = dom::query_in::<HtmlInputElement>(&form_ref, "#coupon-name");
		let amt_in = dom::query_in::<HtmlInputElement>(&form_ref, "#coupon-amount");
		let cur_in = dom::query_in::<HtmlInputElement>(&form_ref, "#coupon-currency");
		let mon_in = dom::query_in::<HtmlInputElement>(&form_ref, "#coupon-months");
		let code_in = dom::query_in::<HtmlInputElement>(&form_ref, "#coupon-code");
		let proj_sel = dom::query_in::<HtmlSelectElement>(&form_ref, "#coupon-project");
		let max_in = dom::query_in::<HtmlInputElement>(&form_ref, "#coupon-max");
		let exp_in = dom::query_in::<HtmlInputElement>(&form_ref, "#coupon-expires");
		let limits = dom::query_in::<HtmlDetailsElement>(&form_ref, ".limits");

		let name = name_in
			.as_ref()
			.map(|i| i.value().trim().to_owned())
			.unwrap_or_default();
		if name.is_empty() {
			announce(&status_el, "Give the coupon a name.", Some("error"));
			if let Some(i) = name_in {
				let _ = i.focus();
			}
			return;
		}
		let amount = amt_in
			.as_ref()
			.and_then(|i| i.value().trim().parse::<f64>().ok())
			.unwrap_or(0.0);
		if amount.is_nan() || amount <= 0.0 {
			announce(&status_el, "Enter how much it takes off.", Some("error"));
			if let Some(i) = amt_in {
				let _ = i.focus();
			}
			return;
		}
		let kind = radio_value(&form_ref, "kind");
		let (percent_off, amount_off, currency) = if kind == "amount" {
			let cents = (amount * 100.0).round() as u64;
			if cents < 1 {
				announce(
					&status_el,
					"Enter an amount of at least 0.01.",
					Some("error"),
				);
				return;
			}
			let cur = cur_in
				.as_ref()
				.map(|i| i.value().trim().to_ascii_lowercase())
				.unwrap_or_default();
			if cur.len() != 3 || !cur.bytes().all(|b| b.is_ascii_lowercase()) {
				announce(
					&status_el,
					"Enter a three-letter currency code, like usd.",
					Some("error"),
				);
				return;
			}
			(None, Some(cents), Some(cur))
		} else {
			if amount > 100.0 {
				announce(
					&status_el,
					"A percentage discount must be 100% or less.",
					Some("error"),
				);
				return;
			}
			(Some(amount), None, None)
		};

		let duration = radio_value(&form_ref, "duration");
		let duration_in_months = if duration == "repeating" {
			let m = mon_in
				.as_ref()
				.and_then(|i| i.value().trim().parse::<u32>().ok())
				.unwrap_or(0);
			if !(1..=36).contains(&m) {
				announce(&status_el, "Enter between 1 and 36 months.", Some("error"));
				return;
			}
			Some(m)
		} else {
			None
		};

		let visibility = radio_value(&form_ref, "visibility");
		let (code, project) = if visibility == "private" {
			let pid = proj_sel
				.as_ref()
				.map(HtmlSelectElement::value)
				.unwrap_or_default();
			if pid.is_empty() {
				announce(
					&status_el,
					"Pick the project this coupon is for.",
					Some("error"),
				);
				return;
			}
			(None, Some(pid))
		} else {
			let raw_code = code_in
				.as_ref()
				.map(|i| i.value().trim().to_ascii_uppercase())
				.unwrap_or_default();
			if !raw_code.is_empty()
				&& (!(3..=40).contains(&raw_code.len())
					|| !raw_code
						.bytes()
						.all(|b| b.is_ascii_alphanumeric() || b == b'-'))
			{
				announce(
					&status_el,
					"Use 3 to 40 letters, numbers, or hyphens for the code.",
					Some("error"),
				);
				return;
			}
			(
				if raw_code.is_empty() {
					None
				} else {
					Some(raw_code)
				},
				None,
			)
		};

		let max_redemptions = if let Some(ref mi) = max_in
			&& !mi.value().trim().is_empty()
		{
			match mi.value().trim().parse::<u64>() {
				Ok(n) if n >= 1 => Some(n),
				_ => {
					if let Some(ref lim) = limits {
						lim.set_open(true);
					}
					announce(
						&status_el,
						"Redemptions allowed must be a whole number of at least 1.",
						Some("error"),
					);
					return;
				}
			}
		} else {
			None
		};

		let expires_at = exp_in.as_ref().and_then(|i| end_of_day(i.value().trim()));

		let payload = NewCoupon {
			name,
			percent_off,
			amount_off,
			currency,
			duration,
			duration_in_months,
			visibility,
			code,
			project,
			max_redemptions,
			expires_at,
		};

		let submit = dom::query_in::<HtmlButtonElement>(&form_ref, "button[type=submit]");
		if let Some(ref b) = submit {
			b.set_disabled(true);
			b.set_text_content(Some("Creating…"));
		}

		let st_async = st.clone();
		let status_async = status_el.clone();
		let form_async = form_ref.clone();
		wasm_bindgen_futures::spawn_local(async move {
			let res = api_create_coupon(&payload).await;
			if let Some(ref b) = submit {
				b.set_disabled(false);
				b.set_text_content(Some("Create coupon"));
			}
			match res {
				Ok((coupon, applied)) => {
					let msg = if applied {
						"Coupon created and applied to the project’s subscription.".to_owned()
					} else if let Some(first_code) = coupon.codes.first() {
						format!("Coupon created with code {}.", first_code.code)
					} else {
						"Coupon created.".to_owned()
					};
					announce(&status_async, &msg, None);
					form_async.reset();
					sync_coupon_form(&form_async);
					st_async.load_coupons();
				}
				Err(err) => {
					announce(&status_async, &err.message, Some("error"));
				}
			}
		});
	});
}

/// Hydrates `/admin`.
pub fn mount_admin_console() {
	let Some(doc) = dom::document() else {
		return;
	};
	let Some(root) = dom::query::<HtmlElement>(&doc, "[data-admin]") else {
		return;
	};
	let (Some(status), Some(sign_in_view), Some(dashboard_view), Some(signed_in)) = (
		dom::query_in::<HtmlElement>(&root, "[data-admin-status]"),
		dom::query_in::<HtmlElement>(&root, r#"[data-view="sign-in"]"#),
		dom::query_in::<HtmlElement>(&root, r#"[data-view="dashboard"]"#),
		dom::query_in::<HtmlElement>(&root, "[data-signed-in]"),
	) else {
		return;
	};

	let state = Rc::new(AdminState {
		root: root.clone(),
		status,
		sign_in_view: sign_in_view.clone(),
		dashboard_view,
		signed_in,
		signed_out_note: dom::query_in::<HtmlElement>(&root, "[data-signed-out]"),
		days: Cell::new(30),
		report_token: Cell::new(0),
		projects: RefCell::new(Vec::new()),
	});

	// Wire ARIA tabs.
	let tabs = dom::query_all_in::<HtmlButtonElement>(&root, r#"[role="tab"]"#);
	for (index, tab) in tabs.iter().enumerate() {
		let name = tab.get_attribute("data-tab").unwrap_or_default();
		let st = state.clone();
		dom::listen(tab, "click", move |_| st.select_tab(&name, false));

		let st_key = state.clone();
		let tabs_clone = tabs.clone();
		dom::listen(tab, "keydown", move |event| {
			let Ok(ke) = event.dyn_into::<KeyboardEvent>() else {
				return;
			};
			let len = tabs_clone.len();
			let next = match ke.key().as_str() {
				"ArrowRight" => Some((index + 1) % len),
				"ArrowLeft" => Some((index + len - 1) % len),
				"Home" => Some(0),
				"End" => Some(len.saturating_sub(1)),
				_ => None,
			};
			if let Some(target_idx) = next
				&& let Some(target_tab) = tabs_clone.get(target_idx)
			{
				ke.prevent_default();
				let target_name = target_tab.get_attribute("data-tab").unwrap_or_default();
				st_key.select_tab(&target_name, true);
			}
		});
	}

	// Wire 7 / 30 / 90 days range buttons.
	let range_buttons = dom::query_all_in::<HtmlButtonElement>(&root, "[data-days]");
	for btn in &range_buttons {
		let next_days = btn
			.get_attribute("data-days")
			.and_then(|d| d.parse::<u32>().ok())
			.unwrap_or(30);
		let st = state.clone();
		let all_btns = range_buttons.clone();
		let this_btn = btn.clone();
		dom::listen(btn, "click", move |_| {
			if st.days.get() == next_days {
				return;
			}
			st.days.set(next_days);
			for other in &all_btns {
				let _ = other.set_attribute(
					"aria-pressed",
					if *other == this_btn { "true" } else { "false" },
				);
			}
			st.load_report();
		});
	}

	// Wire sign-in form and sign-out button.
	if let (Some(form), Some(email_in), Some(result_el), Some(submit)) = (
		dom::query_in::<HtmlFormElement>(&sign_in_view, "[data-sign-in]"),
		dom::query_in::<HtmlInputElement>(&sign_in_view, "#admin-email"),
		dom::query_in::<HtmlElement>(&sign_in_view, "[data-sign-in-result]"),
		dom::query_in::<HtmlButtonElement>(&sign_in_view, "button[type=submit]"),
	) {
		let ei = email_in.clone();
		dom::listen(&email_in, "input", move |_| {
			let _ = ei.remove_attribute("aria-invalid");
			let _ = ei.remove_attribute("aria-describedby");
		});
		dom::listen(&form, "submit", move |event| {
			event.prevent_default();
			let email = email_in.value().trim().to_owned();
			if email.is_empty() || !email_in.validity().valid() {
				let _ = email_in.set_attribute("aria-invalid", "true");
				let _ = email_in.set_attribute("aria-describedby", &result_el.id());
				announce(
					&result_el,
					if email.is_empty() {
						"Enter your admin email address."
					} else {
						"Enter a valid email address."
					},
					Some("error"),
				);
				let _ = email_in.focus();
				return;
			}
			submit.set_disabled(true);
			submit.set_text_content(Some("Sending…"));
			let sub_c = submit.clone();
			let res_c = result_el.clone();
			wasm_bindgen_futures::spawn_local(async move {
				match api_request_link(&email).await {
					Ok(()) => {
						announce(
							&res_c,
							"If that address can sign in, a link is on its way. It works for 15 \
							 minutes.",
							None,
						);
					}
					Err(err) => announce(&res_c, &err.message, Some("error")),
				}
				sub_c.set_disabled(false);
				sub_c.set_text_content(Some("Email me a link"));
			});
		});
	}

	if let Some(sign_out_btn) = dom::query_in::<HtmlButtonElement>(&root, "[data-sign-out]") {
		let st = state.clone();
		let btn_c = sign_out_btn.clone();
		dom::listen(&sign_out_btn, "click", move |_| {
			btn_c.set_disabled(true);
			btn_c.set_text_content(Some("Signing out…"));
			let st_async = st.clone();
			let btn_async = btn_c.clone();
			wasm_bindgen_futures::spawn_local(async move {
				match api_sign_out().await {
					Ok(()) => st_async.show_sign_in(None, true),
					Err(err) => {
						st_async.status.set_hidden(false);
						announce(&st_async.status, &err.message, Some("error"));
					}
				}
				btn_async.set_disabled(false);
				btn_async.set_text_content(Some("Sign out"));
			});
		});
	}

	wire_coupon_form(&state);

	if let Some(win) = dom::window() {
		let st = state.clone();
		dom::listen(&win, "hashchange", move |_| {
			if let Some(token) = link_token() {
				st.sign_in_with_link(token);
			}
		});
	}

	if let Some(token) = link_token() {
		state.sign_in_with_link(token);
	} else {
		state.resume_session();
	}
}
