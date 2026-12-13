//! `SiteChrome` island:
//! - First-party privacy-respecting analytics beacon to `/v1/events`
//! - Delegated site-wide `[data-copy-button]` handler (install line, docs code blocks, service examples)
//! - Below-the-fold `[data-settle]` chip entrance transitions

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use js_sys::Date;
use serde::Deserialize;
use serde::Serialize;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::Blob;
use web_sys::BlobPropertyBag;
use web_sys::Element;
use web_sys::HtmlButtonElement;
use web_sys::HtmlElement;
use web_sys::RequestInit;
use web_sys::Url;
use web_sys::UrlSearchParams;

use crate::client::dom;

const ENDPOINT: &str = "/v1/events";
const VISITOR_KEY: &str = "canvist-visitor";
const SESSION_KEY: &str = "canvist-session";
const SESSION_IDLE_MS: f64 = 30.0 * 60_000.0;
const MAX_SOURCE: usize = 100;

#[derive(Serialize, Deserialize)]
struct StoredSession {
	id: String,
	last: f64,
}

#[derive(Serialize)]
struct EventItem {
	uuid: String,
	name: String,
	visitor: String,
	session: String,
	timestamp: u64,
	path: String,
	source: Option<String>,
	properties: BTreeMap<String, String>,
}

#[derive(Serialize)]
struct EventBatch {
	sent_at: u64,
	events: Vec<EventItem>,
}

/// Mounts analytics, delegated copy buttons, and scroll-settle chips.
pub fn mount_site_chrome() {
	dom::settle_chips();
	mount_copy_buttons();
	mount_analytics();
}

fn opted_out() -> bool {
	let Some(win) = dom::window() else {
		return true;
	};
	let nav = win.navigator();
	if let Ok(gpc) = js_sys::Reflect::get(&nav, &JsValue::from_str("globalPrivacyControl"))
		&& gpc.as_bool() == Some(true)
	{
		return true;
	}
	if let Ok(dnt) = js_sys::Reflect::get(&nav, &JsValue::from_str("doNotTrack"))
		&& dnt.as_string().as_deref() == Some("1")
	{
		return true;
	}
	false
}

fn read_storage(key: &str) -> Option<String> {
	dom::window()?
		.local_storage()
		.ok()
		.flatten()?
		.get_item(key)
		.ok()
		.flatten()
}

fn write_storage(key: &str, value: &str) {
	if let Some(storage) = dom::window().and_then(|w| w.local_storage().ok().flatten()) {
		let _ = storage.set_item(key, value);
	}
}

fn visitor_id(fallback: &RefCell<Option<String>>) -> String {
	if let Some(stored) = read_storage(VISITOR_KEY)
		&& !stored.is_empty()
	{
		return stored;
	}
	let mut guard = fallback.borrow_mut();
	let id = guard.get_or_insert_with(dom::random_uuid).clone();
	write_storage(VISITOR_KEY, &id);
	id
}

fn session_id(now: f64, fallback: &RefCell<Option<String>>) -> String {
	let existing =
		read_storage(SESSION_KEY).and_then(|raw| serde_json::from_str::<StoredSession>(&raw).ok());
	let id = match existing {
		Some(prev) if now - prev.last < SESSION_IDLE_MS => prev.id,
		_ => {
			let mut guard = fallback.borrow_mut();
			guard.get_or_insert_with(dom::random_uuid).clone()
		}
	};
	if let Ok(json) = serde_json::to_string(&StoredSession {
		id: id.clone(),
		last: now,
	}) {
		write_storage(SESSION_KEY, &json);
	}
	id
}

fn traffic_source() -> Option<String> {
	let win = dom::window()?;
	let loc = win.location();
	if let Ok(search) = loc.search()
		&& let Ok(params) = UrlSearchParams::new_with_str(&search)
		&& let Some(utm) = params.get("utm_source")
		&& !utm.is_empty()
	{
		return Some(utm.chars().take(MAX_SOURCE).collect());
	}
	let doc = dom::document()?;
	let referrer = doc.referrer();
	if referrer.is_empty() {
		return None;
	}
	let url = Url::new(&referrer).ok()?;
	let ref_host = url.hostname();
	let cur_host = loc.hostname().unwrap_or_default();
	if ref_host.is_empty() || ref_host == cur_host {
		None
	} else {
		Some(ref_host)
	}
}

fn send_event(
	name: String,
	properties: BTreeMap<String, String>,
	fallback_visitor: &RefCell<Option<String>>,
	fallback_session: &RefCell<Option<String>>,
) {
	let Some(win) = dom::window() else {
		return;
	};
	let now = Date::now();
	let now_u64 = now.max(0.0) as u64;
	let path = win.location().pathname().unwrap_or_else(|_| "/".to_owned());

	let batch = EventBatch {
		sent_at: now_u64,
		events: vec![EventItem {
			uuid: dom::random_uuid(),
			name,
			visitor: visitor_id(fallback_visitor),
			session: session_id(now, fallback_session),
			timestamp: now_u64,
			path,
			source: traffic_source(),
			properties,
		}],
	};

	let Ok(body) = serde_json::to_string(&batch) else {
		return;
	};

	let bag = BlobPropertyBag::new();
	bag.set_type("application/json");
	let parts = js_sys::Array::of1(&JsValue::from_str(&body));
	if let Ok(blob) = Blob::new_with_str_sequence_and_options(&parts, &bag)
		&& win
			.navigator()
			.send_beacon_with_opt_blob(ENDPOINT, Some(&blob))
			.unwrap_or(false)
	{
		return;
	}

	let init = RequestInit::new();
	init.set_method("POST");
	init.set_body(&JsValue::from_str(&body));
	if let Ok(headers) = web_sys::Headers::new() {
		let _ = headers.set("Content-Type", "application/json");
		init.set_headers(&headers);
	}
	let _ = win.fetch_with_str_and_init(ENDPOINT, &init);
}

fn capture_properties(el: &Element) -> BTreeMap<String, String> {
	let mut props = BTreeMap::new();
	let names = el.get_attribute_names();
	for item in names.iter() {
		let Some(attr) = item.as_string() else {
			continue;
		};
		if let Some(rest) = attr.strip_prefix("data-capture-")
			&& !rest.is_empty()
		{
			let mut key = String::with_capacity(rest.len());
			let mut upper_next = false;
			for ch in rest.chars() {
				if ch == '-' {
					upper_next = true;
				} else if upper_next {
					for uc in ch.to_uppercase() {
						key.push(uc);
					}
					upper_next = false;
				} else {
					key.push(ch);
				}
			}
			let val = el.get_attribute(&attr).unwrap_or_default();
			props.insert(key, val);
		}
	}
	props
}

fn mount_analytics() {
	if opted_out() {
		return;
	}
	let Some(win) = dom::window() else {
		return;
	};
	if win
		.location()
		.pathname()
		.is_ok_and(|p| p.starts_with("/admin"))
	{
		return;
	}

	let fallback_visitor = Rc::new(RefCell::new(None::<String>));
	let fallback_session = Rc::new(RefCell::new(None::<String>));

	{
		let fv = fallback_visitor.clone();
		let fs = fallback_session.clone();
		dom::set_timeout(0, move || {
			send_event("$pageview".to_owned(), BTreeMap::new(), &fv, &fs);
		});
	}

	if let Some(doc) = dom::document() {
		dom::listen_opts(&doc, "click", true, true, move |event| {
			let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
				return;
			};
			let Ok(Some(cap)) = target.closest("[data-capture]") else {
				return;
			};
			if let Some(name) = cap.get_attribute("data-capture")
				&& !name.is_empty()
			{
				let props = capture_properties(&cap);
				send_event(name, props, &fallback_visitor, &fallback_session);
			}
		});
	}
}

/// Delegated click handler for every `[data-copy-button]` across the site.
fn mount_copy_buttons() {
	let Some(doc) = dom::document() else {
		return;
	};
	// Reveal any copy buttons rendered hidden for progressive enhancement.
	for btn in dom::query_all::<HtmlButtonElement>(&doc, "[data-copy-button][hidden]") {
		btn.set_hidden(false);
	}

	dom::listen(&doc, "click", move |event| {
		let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
			return;
		};
		let Ok(Some(btn_el)) = target.closest("[data-copy-button]") else {
			return;
		};
		let Ok(btn) = btn_el.dyn_into::<HtmlButtonElement>() else {
			return;
		};

		let source_el = find_copy_source(&btn);
		let Some(source) = source_el else {
			return;
		};
		let text = source
			.dyn_ref::<HtmlElement>()
			.map(HtmlElement::inner_text)
			.or_else(|| source.text_content())
			.unwrap_or_default();
		let trimmed = text.trim_end_matches('\n').to_owned();
		let status_el = find_status_target(&btn);
		let copied_msg = btn
			.get_attribute("data-copy-copied")
			.unwrap_or_else(|| "Code copied to clipboard".to_owned());
		let selected_msg = btn
			.get_attribute("data-copy-selected")
			.unwrap_or_else(|| "Code selected, ready to copy".to_owned());
		let word_el = dom::query_in::<HtmlElement>(&btn, "[data-copy-word]");

		let fallback_node: web_sys::Node = source.into();
		dom::copy_with_fallback(&trimmed, Some(fallback_node), move |copied| {
			let label = if copied { "Copied" } else { "Selected" };
			if let Some(ref w) = word_el {
				w.set_text_content(Some(label));
			}
			let _ = btn.set_attribute("data-copied", "");
			if let Some(ref st) = status_el {
				st.set_text_content(Some(if copied { &copied_msg } else { &selected_msg }));
			}
			let btn_reset = btn.clone();
			let word_reset = word_el.clone();
			dom::set_timeout(1800, move || {
				let _ = btn_reset.remove_attribute("data-copied");
				if let Some(w) = word_reset {
					w.set_text_content(Some("Copy"));
				}
			});
		});
	});
}

fn find_copy_source(btn: &Element) -> Option<Element> {
	let doc = dom::document()?;
	if let Some(sel) = btn.get_attribute("data-copy-target")
		&& let Some(el) = doc.query_selector(&sel).ok().flatten()
	{
		return Some(el);
	}
	if let Ok(Some(frame)) = btn.closest(".docs-code, .service__example")
		&& let Some(code) = frame.query_selector("pre code, pre").ok().flatten()
	{
		return Some(code);
	}
	None
}

fn find_status_target(btn: &Element) -> Option<Element> {
	let doc = dom::document()?;
	if let Some(sel) = btn.get_attribute("data-copy-status")
		&& let Some(el) = doc.query_selector(&sel).ok().flatten()
	{
		return Some(el);
	}
	if let Ok(Some(parent)) = btn.closest(".service__tools")
		&& let Some(el) = parent.query_selector("[data-copy-status]").ok().flatten()
	{
		return Some(el);
	}
	None
}
