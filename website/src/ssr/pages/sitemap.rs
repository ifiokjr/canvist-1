//! `/sitemap.xml` generator covering every public route and all `/docs/*` pages
//! (excluding `/admin` and `/404`).

use crate::data::services::SERVICES;

/// Builds the XML sitemap string for `origin` and `docs_routes`.
pub fn render_sitemap_xml(origin: &str, docs_routes: &[String]) -> String {
	let base = origin.trim_end_matches('/');
	let mut urls: Vec<String> = vec![
		format!("{base}/"),
		format!("{base}/pricing"),
		format!("{base}/services"),
		format!("{base}/changelog"),
		format!("{base}/playground"),
	];
	for service in SERVICES {
		urls.push(format!("{base}/services/{}", service.id));
	}
	for route in docs_routes {
		urls.push(format!("{base}{route}"));
	}

	let mut xml = String::with_capacity(urls.len() * 64 + 128);
	xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
	xml.push_str("<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
	for url in urls {
		xml.push_str("\t<url><loc>");
		xml.push_str(&escape_xml(&url));
		xml.push_str("</loc></url>\n");
	}
	xml.push_str("</urlset>\n");
	xml
}

fn escape_xml(input: &str) -> String {
	input
		.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
		.replace('"', "&quot;")
		.replace('\'', "&apos;")
}
