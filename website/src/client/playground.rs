//! `Playground` island (`/playground`):
//! Pure-Rust WebAssembly playground with 4 starter examples, all 51 switchable
//! extensions, dynamic formatting toolbar, live Markdown editing, real
//! multi-peer CRDT sync (`canvist_headless::collab`), HTML/JSON/Markdown live
//! export inspector, and interactive console.

use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use canvist_headless::Format;
use serde_json::json;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;
use web_sys::HtmlButtonElement;
use web_sys::HtmlElement;
use web_sys::HtmlInputElement;
use web_sys::HtmlTextAreaElement;
use web_sys::KeyboardEvent;

use crate::client::dom;
use crate::client::editor_host::CanvasEditorHost;
use crate::client::editor_host::EditorConfig;
use crate::data::pixel::pixel_theme_json;
use crate::data::playground::DEFAULT_EXAMPLE;
use crate::data::playground::EXTENSION_COUNT;
use crate::data::playground::EXTRA_EXTENSION_NAMES;
use crate::data::playground::STARTER_KIT_NAMES;
use crate::data::playground::example_by_id;

const MAX_PEERS: usize = 4;
const PEER_NAMES: [&str; 4] = [
	"Peer 1 (You)",
	"Peer 2 (Ada)",
	"Peer 3 (Mei)",
	"Peer 4 (Kofi)",
];
const PEER_COLORS: [&str; 4] = ["#3B2CF5", "#E5484D", "#0E9384", "#C07A00"];

struct PeerSlot {
	id: u64,
	host: CanvasEditorHost,
	toolbar_buttons: Vec<(
		HtmlButtonElement,
		&'static str,
		&'static str,
		serde_json::Value,
	)>,
}

struct PlaygroundState {
	root: HtmlElement,
	peers_el: HtmlElement,
	peers_section: HtmlElement,
	add_peer_btn: HtmlButtonElement,
	server_doc_section: HtmlElement,
	server_doc_el: HtmlElement,
	console_el: HtmlElement,
	status_el: HtmlElement,
	ports_el: HtmlElement,
	ext_count_el: Option<HtmlElement>,
	code_static_el: Option<HtmlElement>,
	md_input: Option<HtmlTextAreaElement>,
	example_id: RefCell<String>,
	enabled_exts: RefCell<HashSet<String>>,
	peers: RefCell<Vec<PeerSlot>>,
	export_format: Cell<&'static str>,
	syncing: Cell<bool>,
	next_peer_id: Cell<u64>,
}

impl PlaygroundState {
	fn log_console(&self, kind: &str, message: &str) {
		let Some(doc) = dom::document() else {
			return;
		};
		let Ok(line) = doc.create_element("div") else {
			return;
		};
		line.set_class_name("pg-console__line");
		let _ = line.set_attribute("data-kind", kind);
		line.set_text_content(Some(message));
		let _ = self.console_el.append_child(&line);
		self.console_el
			.set_scroll_top(self.console_el.scroll_height());
	}

	fn ordered_extensions(&self) -> Vec<String> {
		let set = self.enabled_exts.borrow();
		STARTER_KIT_NAMES
			.iter()
			.chain(EXTRA_EXTENSION_NAMES.iter())
			.filter(|name| set.contains(**name))
			.map(|name| (*name).to_owned())
			.collect()
	}

	fn sync_extension_checkboxes(&self) {
		let set = self.enabled_exts.borrow();
		for input in dom::query_all_in::<HtmlInputElement>(&self.root, r#"input[name="extension"]"#)
		{
			input.set_disabled(false);
			input.set_checked(set.contains(&input.value()));
		}
		if let Some(ref count_el) = self.ext_count_el {
			count_el.set_text_content(Some(&format!("{} / {EXTENSION_COUNT}", set.len())));
		}
	}

	fn refresh_exports_and_toolbars(&self) {
		let peers = self.peers.borrow();
		let Some(first) = peers.first() else {
			return;
		};
		for peer in peers.iter() {
			for (btn, _cmd, query_name, query_args) in &peer.toolbar_buttons {
				if !query_name.is_empty() {
					let active = peer.host.query_bool(query_name, query_args);
					let _ =
						btn.set_attribute("aria-pressed", if active { "true" } else { "false" });
				}
			}
		}

		let fmt = match self.export_format.get() {
			"json" => Format::Json,
			"markdown" => Format::Markdown,
			_ => Format::Html,
		};
		let exported = first.host.export(fmt);
		if let Some(pre) = dom::query_in::<HtmlElement>(&self.server_doc_el, "[data-export-pre]") {
			pre.set_text_content(Some(&exported));
		}
	}

	fn rebuild_workspace(
		self: &Rc<Self>,
		markdown: &str,
		peer_count: usize,
		show_server_doc: bool,
	) {
		self.peers.borrow_mut().clear();
		self.peers_el.set_inner_html("");
		self.server_doc_section.set_hidden(!show_server_doc);
		self.peers_section.set_hidden(false);

		let exts = self.ordered_extensions();
		let use_collab = peer_count > 1;
		self.add_peer_btn.set_hidden(false);
		self.add_peer_btn.set_disabled(peer_count >= MAX_PEERS);

		self.ports_el.set_text_content(Some(if use_collab {
			"in-tab CRDT sync · wasm32"
		} else {
			"in-tab engine · wasm32"
		}));

		if show_server_doc {
			self.render_export_panel();
		}

		for idx in 0..peer_count {
			let initial_state = if idx > 0 {
				self.peers
					.borrow()
					.first()
					.and_then(|p| p.host.encode_state())
			} else {
				None
			};
			self.spawn_peer(idx, &exts, markdown, use_collab, initial_state);
		}

		let _ = self.root.set_attribute("data-state", "ready");
		self.status_el
			.set_text_content(Some(&format!("Ready · {} extensions active", exts.len())));
		self.refresh_exports_and_toolbars();
	}

	fn spawn_peer(
		self: &Rc<Self>,
		slot_idx: usize,
		exts: &[String],
		markdown: &str,
		use_collab: bool,
		initial_state: Option<Vec<u8>>,
	) {
		let Some(doc) = dom::document() else {
			return;
		};
		let peer_id = self.next_peer_id.get();
		self.next_peer_id.set(peer_id + 1);

		let Ok(card) = doc.create_element("div") else {
			return;
		};
		card.set_class_name("pg-peer");

		// Peer header.
		if let Ok(head) = doc.create_element("div") {
			head.set_class_name("pg-peer__head");
			let name = PEER_NAMES[slot_idx % PEER_NAMES.len()];
			let color = PEER_COLORS[slot_idx % PEER_COLORS.len()];
			head.set_inner_html(&format!(
				r#"<span class="pg-peer__dot" style="display:inline-block;width:0.55rem;height:0.55rem;border-radius:50%;background:{color};margin-right:0.4rem;"></span><strong>{name}</strong>"#
			));
			let _ = card.append_child(&head);
		}

		// Dynamic toolbar built from currently enabled extensions.
		let toolbar_specs: &[(&str, &str, &str, &str, serde_json::Value)] = &[
			("bold", "B", "toggleBold", "isBold", json!(null)),
			("italic", "I", "toggleItalic", "isItalic", json!(null)),
			(
				"underline",
				"U",
				"toggleUnderline",
				"isUnderline",
				json!(null),
			),
			("strike", "S", "toggleStrike", "isStrike", json!(null)),
			("code", "</>", "toggleCode", "isCode", json!(null)),
			(
				"heading",
				"H1",
				"toggleHeading",
				"isHeading",
				json!({"level": 1}),
			),
			(
				"heading",
				"H2",
				"toggleHeading",
				"isHeading",
				json!({"level": 2}),
			),
			(
				"bulletList",
				"• List",
				"toggleBulletList",
				"isBulletList",
				json!(null),
			),
			(
				"orderedList",
				"1. List",
				"toggleOrderedList",
				"isOrderedList",
				json!(null),
			),
			(
				"taskList",
				"☑ Task",
				"toggleTaskList",
				"isTaskList",
				json!(null),
			),
			(
				"blockquote",
				"“ Quote",
				"toggleBlockquote",
				"isBlockquote",
				json!(null),
			),
			(
				"codeBlock",
				"{ } Code",
				"toggleCodeBlock",
				"isCodeBlock",
				json!(null),
			),
		];

		let ext_set = self.enabled_exts.borrow();
		let mut toolbar_buttons = Vec::new();
		if let Ok(toolbar) = doc.create_element("div") {
			toolbar.set_class_name("pg-toolbar");
			let _ = toolbar.set_attribute("role", "toolbar");
			let _ = toolbar.set_attribute("aria-label", "Formatting");
			let _ = toolbar.set_attribute(
				"style",
				"display:flex;flex-wrap:wrap;gap:0.25rem;padding:0.45rem \
				 0.65rem;border-bottom:1px solid var(--line);",
			);

			for &(req_ext, label, cmd, query_name, ref args) in toolbar_specs {
				if !ext_set.contains(req_ext) {
					continue;
				}
				if let Ok(el) = doc.create_element("button")
					&& let Ok(btn) = el.dyn_into::<HtmlButtonElement>()
				{
					btn.set_type("button");
					btn.set_class_name("pg-small-button");
					let _ = btn.set_attribute("aria-pressed", "false");
					btn.set_text_content(Some(label));
					let _ = toolbar.append_child(&btn);
					toolbar_buttons.push((btn, cmd, query_name, args.clone()));
				}
			}
			drop(ext_set);

			if !toolbar_buttons.is_empty() {
				let _ = card.append_child(&toolbar);
			}
		} else {
			drop(ext_set);
		}

		let Ok(editor_box) = doc
			.create_element("div")
			.and_then(|e| e.dyn_into::<HtmlElement>().map_err(|_| JsValue::NULL))
		else {
			return;
		};
		editor_box.set_class_name("pg-peer__editor");
		let _ = editor_box.style().set_property("padding", "0.9rem 1rem");
		let _ = editor_box.style().set_property("min-height", "12rem");
		let _ = card.append_child(&editor_box);
		let _ = self.peers_el.append_child(&card);

		let dark = dom::color_scheme() == "dark";
		let host = match CanvasEditorHost::mount(
			&editor_box,
			&EditorConfig {
				extensions: exts.to_vec(),
				theme_json: pixel_theme_json(dark),
				markdown: markdown.to_owned(),
				client_id: (peer_id as u32).max(1),
				aria_label: format!("Canvist editor {}", PEER_NAMES[slot_idx % PEER_NAMES.len()]),
				min_height: 180.0,
				collab_client_id: use_collab.then_some(peer_id),
				initial_crdt_state: initial_state,
			},
		) {
			Ok(h) => h,
			Err(err) => {
				self.log_console("error", &format!("Mount error: {err}"));
				return;
			}
		};

		// Wire formatting toolbar buttons to this peer's editor.
		for (btn, cmd, _q, args) in &toolbar_buttons {
			let h = host.clone();
			let cmd_name = *cmd;
			let args_val = args.clone();
			let st = self.clone();
			dom::listen(btn, "click", move |_| {
				let _ = h.run_command(cmd_name, &args_val);
				h.focus();
				st.broadcast_updates(peer_id);
				st.refresh_exports_and_toolbars();
			});
		}

		// Sync edits to other peers & refresh exports.
		{
			let st = self.clone();
			host.set_on_change(move || {
				st.broadcast_updates(peer_id);
				st.refresh_exports_and_toolbars();
			});
		}

		// Theme hot-swap.
		{
			let h = host.clone();
			dom::on_color_scheme_change(move || {
				h.set_theme_json(&pixel_theme_json(dom::color_scheme() == "dark"));
			});
		}

		self.peers.borrow_mut().push(PeerSlot {
			id: peer_id,
			host,
			toolbar_buttons,
		});
	}

	fn broadcast_updates(&self, source_peer_id: u64) {
		if self.syncing.replace(true) {
			return;
		}
		let updates: Vec<Vec<u8>> = {
			let peers = self.peers.borrow();
			peers
				.iter()
				.find(|p| p.id == source_peer_id)
				.map(|p| p.host.take_updates())
				.unwrap_or_default()
		};
		if !updates.is_empty() {
			let peers = self.peers.borrow();
			let mut applied_peers = 0usize;
			let mut total_bytes = 0usize;
			for update in &updates {
				total_bytes += update.len();
				for peer in peers.iter() {
					if peer.id != source_peer_id && peer.host.apply_update(update) {
						applied_peers += 1;
					}
				}
			}
			if applied_peers > 0 {
				self.log_console(
					"log",
					&format!(
						"Synced CRDT update ({total_bytes} B) from peer {source_peer_id} -> \
						 {applied_peers} peer(s)"
					),
				);
			}
		}
		self.syncing.set(false);
	}

	fn render_export_panel(self: &Rc<Self>) {
		let Some(doc) = dom::document() else {
			return;
		};
		self.server_doc_el.set_inner_html("");
		let Ok(tabs) = doc.create_element("div") else {
			return;
		};
		let _ = tabs.set_attribute(
			"style",
			"display:flex;gap:0.35rem;padding:0.5rem 0.75rem;border-bottom:1px solid var(--line);",
		);
		for &(fmt, label) in &[("html", "HTML"), ("json", "JSON"), ("markdown", "Markdown")] {
			if let Ok(el) = doc.create_element("button")
				&& let Ok(btn) = el.dyn_into::<HtmlButtonElement>()
			{
				btn.set_type("button");
				btn.set_class_name("pg-small-button");
				let _ = btn.set_attribute(
					"aria-pressed",
					if self.export_format.get() == fmt {
						"true"
					} else {
						"false"
					},
				);
				btn.set_text_content(Some(label));
				let st = self.clone();
				let tabs_ref = tabs.clone();
				let btn_ref = btn.clone();
				dom::listen(&btn, "click", move |_| {
					st.export_format.set(fmt);
					for b in dom::query_all_in::<HtmlButtonElement>(&tabs_ref, "button") {
						let _ = b.set_attribute(
							"aria-pressed",
							if b == btn_ref { "true" } else { "false" },
						);
					}
					st.refresh_exports_and_toolbars();
				});
				let _ = tabs.append_child(&btn);
			}
		}
		let _ = self.server_doc_el.append_child(&tabs);

		if let Ok(pre) = doc.create_element("pre") {
			let _ = pre.set_attribute("data-export-pre", "");
			let _ = pre.set_attribute(
				"style",
				"margin:0;padding:0.75rem \
				 1rem;max-height:16rem;overflow:auto;font-family:var(--font-mono);font-size:\
				 var(--t-micro);white-space:pre-wrap;word-break:break-word;",
			);
			let _ = self.server_doc_el.append_child(&pre);
		}
	}

	fn load_example(self: &Rc<Self>, id: &str) {
		let ex = example_by_id(id);
		ex.id.clone_into(&mut self.example_id.borrow_mut());

		{
			let mut set = self.enabled_exts.borrow_mut();
			set.clear();
			match ex.default_extensions {
				Some(list) => {
					for &name in list {
						set.insert(name.to_owned());
					}
				}
				None => {
					for &name in STARTER_KIT_NAMES.iter().chain(EXTRA_EXTENSION_NAMES.iter()) {
						set.insert(name.to_owned());
					}
				}
			}
		}
		self.sync_extension_checkboxes();

		if let Some(ref pre_wrap) = self.code_static_el {
			pre_wrap.set_inner_html(&format!(
				"<pre class=\"astro-code\" data-language=\"{}\"><code>{}</code></pre>",
				ex.code_lang,
				escape_html(ex.code)
			));
		}
		if let Some(ref md_ta) = self.md_input {
			md_ta.set_value(ex.markdown);
		}
		if let Some(source_tab) = dom::query_in::<HtmlButtonElement>(&self.root, "#pg-file-source")
		{
			source_tab.set_text_content(Some(ex.code_label));
		}

		self.console_el.set_inner_html("");
		self.log_console(
			"info",
			&format!(
				"Loaded \"{}\" ({} extensions, {} peer{})",
				ex.title,
				self.enabled_exts.borrow().len(),
				ex.peers,
				if ex.peers == 1 { "" } else { "s" }
			),
		);
		self.rebuild_workspace(ex.markdown, ex.peers, ex.show_server_doc);
	}
}

fn escape_html(text: &str) -> String {
	text.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
}

/// Hydrates `/playground`.
pub fn mount_playground() {
	let Some(doc) = dom::document() else {
		return;
	};
	let Some(root) = dom::query::<HtmlElement>(&doc, "[data-playground]") else {
		return;
	};
	let (
		Some(peers_el),
		Some(peers_section),
		Some(add_peer_btn),
		Some(server_doc_section),
		Some(server_doc_el),
		Some(console_el),
		Some(status_el),
		Some(ports_el),
	) = (
		dom::query_in::<HtmlElement>(&root, "[data-peers]"),
		dom::query_in::<HtmlElement>(&root, "[data-peers-section]"),
		dom::query_in::<HtmlButtonElement>(&root, "[data-add-peer]"),
		dom::query_in::<HtmlElement>(&root, "[data-server-doc-section]"),
		dom::query_in::<HtmlElement>(&root, "[data-server-doc]"),
		dom::query_in::<HtmlElement>(&root, "[data-console]"),
		dom::query_in::<HtmlElement>(&root, "[data-status]"),
		dom::query_in::<HtmlElement>(&root, "[data-ports]"),
	)
	else {
		return;
	};

	let state = Rc::new(PlaygroundState {
		root: root.clone(),
		peers_el,
		peers_section,
		add_peer_btn: add_peer_btn.clone(),
		server_doc_section,
		server_doc_el,
		console_el: console_el.clone(),
		status_el,
		ports_el,
		ext_count_el: dom::query_in::<HtmlElement>(&root, "[data-extensions-count]"),
		code_static_el: dom::query_in::<HtmlElement>(&root, ".pg-code__static"),
		md_input: dom::query_in::<HtmlTextAreaElement>(&root, "[data-md-input]"),
		example_id: RefCell::new(DEFAULT_EXAMPLE.to_owned()),
		enabled_exts: RefCell::new(HashSet::new()),
		peers: RefCell::new(Vec::new()),
		export_format: Cell::new("html"),
		syncing: Cell::new(false),
		next_peer_id: Cell::new(1),
	});

	// Wire extensions drawer toggle on narrow viewports.
	if let (Some(ext_panel), Some(ext_toggle), Some(ext_body)) = (
		dom::query_in::<HtmlElement>(&root, "[data-extensions]"),
		dom::query_in::<HtmlButtonElement>(&root, "[data-extensions-toggle]"),
		dom::query_in::<HtmlElement>(&root, "[data-extensions-body]"),
	) {
		let panel = ext_panel.clone();
		let toggle = ext_toggle.clone();
		let body = ext_body.clone();
		dom::listen(&ext_toggle, "click", move |_| {
			let open = body.hidden();
			body.set_hidden(!open);
			let _ = toggle.set_attribute("aria-expanded", if open { "true" } else { "false" });
			if open {
				let _ = panel.set_attribute("data-open", "");
			} else {
				let _ = panel.remove_attribute("data-open");
			}
		});
	}

	// Wire file tabs (`source` vs `markdown`).
	let file_tabs = dom::query_all_in::<HtmlButtonElement>(&root, "[data-file]");
	for tab in &file_tabs {
		let root_ref = root.clone();
		let all_tabs = file_tabs.clone();
		let file_name = tab.get_attribute("data-file").unwrap_or_default();
		dom::listen(tab, "click", move |_| {
			for other in &all_tabs {
				let active =
					other.get_attribute("data-file").as_deref() == Some(file_name.as_str());
				let _ = other.set_attribute("aria-selected", if active { "true" } else { "false" });
				other.set_tab_index(if active { 0 } else { -1 });
			}
			for panel in dom::query_all_in::<HtmlElement>(&root_ref, "[data-file-panel]") {
				let active =
					panel.get_attribute("data-file-panel").as_deref() == Some(file_name.as_str());
				panel.set_hidden(!active);
			}
		});
	}

	// Wire example picker radios.
	for radio in dom::query_all_in::<HtmlInputElement>(&root, r#"input[name="example"]"#) {
		let st = state.clone();
		let val = radio.value();
		dom::listen(&radio, "change", move |_| {
			st.load_example(&val);
		});
	}

	// Wire all 51 extension checkboxes.
	for checkbox in dom::query_all_in::<HtmlInputElement>(&root, r#"input[name="extension"]"#) {
		let st = state.clone();
		let cb_ref = checkbox.clone();
		dom::listen(&checkbox, "change", move |_| {
			let name = cb_ref.value();
			let checked = cb_ref.checked();
			{
				let mut set = st.enabled_exts.borrow_mut();
				if checked {
					set.insert(name.clone());
				} else {
					set.remove(&name);
				}
			}
			st.sync_extension_checkboxes();
			let current_md = st.peers.borrow().first().map_or_else(
				|| example_by_id(&st.example_id.borrow()).markdown.to_owned(),
				|p| p.host.export(Format::Markdown),
			);
			let peer_count = st.peers.borrow().len().max(1);
			let show_doc = !st.server_doc_section.hidden();
			st.log_console(
				"info",
				&format!(
					"{} extension `{name}` ({} active)",
					if checked { "Enabled" } else { "Disabled" },
					st.enabled_exts.borrow().len()
				),
			);
			st.rebuild_workspace(&current_md, peer_count, show_doc);
		});
	}

	// Wire Run button & Ctrl/Cmd+Enter on document.md textarea.
	let run_markdown = {
		let st = state.clone();
		Rc::new(move || {
			let md = st.md_input.as_ref().map_or_else(
				|| example_by_id(&st.example_id.borrow()).markdown.to_owned(),
				HtmlTextAreaElement::value,
			);
			let peer_count = st.peers.borrow().len().max(1);
			let show_doc = !st.server_doc_section.hidden();
			st.log_console("info", "Applied document.md to active editor(s)");
			st.rebuild_workspace(&md, peer_count, show_doc);
		})
	};
	if let Some(run_btn) = dom::query_in::<HtmlButtonElement>(&root, "[data-run]") {
		let run = run_markdown.clone();
		dom::listen(&run_btn, "click", move |_| run());
	}
	if let Some(ref md_ta) = state.md_input {
		let run = run_markdown.clone();
		dom::listen(md_ta, "keydown", move |event| {
			let Ok(ke) = event.dyn_into::<KeyboardEvent>() else {
				return;
			};
			if (ke.ctrl_key() || ke.meta_key()) && ke.key() == "Enter" {
				ke.prevent_default();
				run();
			}
		});
	}

	// Wire "Add a peer" for live CRDT collaboration.
	{
		let st = state.clone();
		dom::listen(&add_peer_btn, "click", move |_| {
			let current_count = st.peers.borrow().len();
			if current_count >= MAX_PEERS {
				return;
			}
			let current_md = st.peers.borrow().first().map_or_else(
				|| example_by_id(&st.example_id.borrow()).markdown.to_owned(),
				|p| p.host.export(Format::Markdown),
			);
			let next_count = current_count + 1;
			let show_doc = !st.server_doc_section.hidden();
			st.log_console(
				"info",
				&format!(
					"Connected {} over in-tab CRDT sync",
					PEER_NAMES[(next_count - 1) % PEER_NAMES.len()]
				),
			);
			st.rebuild_workspace(&current_md, next_count, show_doc);
		});
	}

	// Wire Console Clear button.
	if let Some(clear_btn) = dom::query_in::<HtmlButtonElement>(&root, "[data-clear]") {
		let con = console_el.clone();
		dom::listen(&clear_btn, "click", move |_| con.set_inner_html(""));
	}

	state.load_example(DEFAULT_EXAMPLE);
}
