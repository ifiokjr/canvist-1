//! Native Rust server-side rendering of the landing page's "Type into the real
//! engine" sample document via `canvist_headless` + `canvist_layout`.

use std::sync::Arc;

use canvist_headless::Engine;
use canvist_headless::Format;
use canvist_layout::HtmlOptions;
use canvist_layout::StarterKitOptions;
use canvist_layout::Theme;
use canvist_layout::to_html;

use crate::data::pixel::PIXEL_CONTENT_MD;
use crate::data::pixel::fluid;
use crate::data::pixel::named_document;
use crate::data::pixel::page_color;
use crate::data::pixel::pixel_theme_json;
use crate::data::pixel::silent_markers;
use crate::data::pixel::themed_css;
use crate::data::pixel::token_weights;

/// Pre-rendered light + dark SSR HTML and stylesheet for `EveryPixel`.
#[derive(Clone, Debug)]
pub struct PixelDocument {
	pub html: String,
	pub css: String,
	pub page_light: String,
	pub page_dark: String,
}

const WIDTHS: [u32; 2] = [320, 640];

/// Renders `PIXEL_CONTENT_MD` natively using `canvist_headless::Engine::starter_kit()`
/// and `canvist_layout::to_html` for both light and dark themes.
pub fn render_pixel_document() -> Result<PixelDocument, String> {
	let engine = Engine::starter_kit();
	let doc = engine
		.parse(Format::Markdown, PIXEL_CONTENT_MD)
		.map_err(|err| format!("failed to parse PIXEL_CONTENT_MD: {err}"))?;

	let (light_html, light_css) = render_scheme(&doc, false)?;
	let (dark_html, dark_css) = render_scheme(&doc, true)?;

	if light_html != dark_html {
		return Err("The light and dark themes rendered different HTML".to_owned());
	}

	let page_light = page_color(&light_css)?;
	let page_dark = page_color(&dark_css)?;
	let merged_css = themed_css(&light_css, &dark_css);
	let css = token_weights(&silent_markers(&merged_css));
	let html = named_document(&light_html, "Sample document")?;

	Ok(PixelDocument {
		html,
		css,
		page_light,
		page_dark,
	})
}

fn render_scheme(doc: &canvist_headless::Doc, dark: bool) -> Result<(String, String), String> {
	let json: serde_json::Value = serde_json::from_str(&pixel_theme_json(dark))
		.map_err(|err| format!("invalid pixel theme json: {err}"))?;
	let options = StarterKitOptions::from_json(&json)?;
	let theme = Arc::new(Theme::starter_kit_with(&options));

	let narrow = to_html(doc.document(), &theme, &HtmlOptions::new(WIDTHS[0] as f32));
	let wide = to_html(doc.document(), &theme, &HtmlOptions::new(WIDTHS[1] as f32));

	if narrow.html != wide.html {
		return Err(
			"The document's HTML depends on its width, so it can't fill a fluid editor".to_owned(),
		);
	}

	let fluid_css = fluid(&wide.css, WIDTHS[1])?;
	Ok((wide.html, fluid_css))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn renders_pixel_document_for_light_and_dark() {
		let doc = render_pixel_document().expect("pixel document should render");
		assert!(doc.html.contains("aria-label=\"Sample document\""));
		assert!(doc.html.contains("Paint, not markup."));
		assert!(doc.css.contains("light-dark("));
		assert!(doc.page_light.starts_with('#'));
		assert!(doc.page_dark.starts_with('#'));
		assert_ne!(doc.page_light, doc.page_dark);
	}
}
