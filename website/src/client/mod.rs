//! Interactive `wasm32` `LeptosKit` islands mounted onto server-rendered pages.

pub mod admin;
pub mod analytics;
pub mod docs;
pub mod dom;
pub mod editor_host;
pub mod everywhere;
pub mod pixel_demo;
pub mod playground;
pub mod pricing;
pub mod together;

use leptoskit_web::VNode;
use leptoskit_web::register_island;
use serde::Deserialize;

#[derive(Deserialize)]
struct EmptyProps {}

#[derive(Deserialize)]
struct DocsPageProps {
	#[serde(default)]
	live: bool,
}

/// Registers every interactive website island with `leptoskit_web`.
pub fn register_all_islands() {
	register_island("SiteChrome", |_: EmptyProps| {
		analytics::mount_site_chrome();
		VNode::Fragment(Vec::new())
	});
	register_island("PixelDemo", |_: EmptyProps| {
		pixel_demo::mount_pixel_demo();
		VNode::Fragment(Vec::new())
	});
	register_island("Everywhere", |_: EmptyProps| {
		everywhere::mount_everywhere();
		VNode::Fragment(Vec::new())
	});
	register_island("Together", |_: EmptyProps| {
		together::mount_together();
		VNode::Fragment(Vec::new())
	});
	register_island("Pricing", |_: EmptyProps| {
		pricing::mount_pricing();
		VNode::Fragment(Vec::new())
	});
	register_island("DocsPage", |props: DocsPageProps| {
		docs::mount_docs_page(props.live);
		VNode::Fragment(Vec::new())
	});
	register_island("Playground", |_: EmptyProps| {
		playground::mount_playground();
		VNode::Fragment(Vec::new())
	});
	register_island("AdminConsole", |_: EmptyProps| {
		admin::mount_admin_console();
		VNode::Fragment(Vec::new())
	});
}
