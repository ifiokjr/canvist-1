//! SSR renderer for `/changelog`: merges validated `user`-stream app releases
//! with the latest editor release from root `changelog.md`.

use leptoskit_web::html::*;

use crate::ssr::assets::BrandAssets;
use crate::ssr::assets::CSS_CHANGELOG;
use crate::ssr::assets::GITHUB_URL;
use crate::ssr::changelog::AppChangelogRelease;
use crate::ssr::changelog::ChangelogData;
use crate::ssr::changelog::EditorRelease;
use crate::ssr::changelog::format_en_gb_date;
use crate::ssr::changelog::nowrap_short_links;
use crate::ssr::changelog::with_code_and_compounds;
use crate::ssr::layout::PageMeta;
use crate::ssr::layout::render_base_page;

const SECTION_ORDER: &[&str] = &["New", "Plans and pricing", "Changed", "Fixed"];
const REGISTRIES: &str = "npm, crates.io, pub.dev, Maven Central and Swift Package Manager";

fn section_rank(title: &str) -> usize {
	SECTION_ORDER
		.iter()
		.position(|s| *s == title)
		.unwrap_or(SECTION_ORDER.len())
}

fn release_caveat(version: &str) -> Option<&'static str> {
	match version {
		"0.2.2" => {
			Some(
				"Collaboration in 0.2.2 runs on Yjs; native sync and Cloud Sync need <a \
				 class=\"nowrap\" \
				 href=\"/docs/guides/collaboration#which-release-has-native-sync\">the next \
				 release</a>.",
			)
		}
		_ => None,
	}
}

enum ChangelogItem<'a> {
	App(&'a AppChangelogRelease),
	Editor(&'a EditorRelease),
}

impl<'a> ChangelogItem<'a> {
	fn date(&self) -> &'a str {
		match self {
			Self::App(r) => &r.date,
			Self::Editor(r) => &r.date,
		}
	}
}

/// Renders `/changelog`.
pub fn render_changelog_page(data: &ChangelogData, origin: &str, brand: &BrandAssets) -> String {
	let mut items: Vec<ChangelogItem<'_>> =
		data.app_releases.iter().map(ChangelogItem::App).collect();
	if let Some(ref editor) = data.editor_release {
		items.push(ChangelogItem::Editor(editor));
	}
	items.sort_by(|a, b| b.date().cmp(a.date()));

	let body = if items.is_empty() {
		HtmlNode::from(
			section()
				.class("changelog__empty")
				.attr("aria-label", "No releases yet")
				.child(
					p().class("changelog__empty-title")
						.text("Nothing to report yet."),
				)
				.child(p().text("The first release notes appear here as soon as they ship.")),
		)
	} else {
		let mut list = ol().class("releases");
		for (index, item) in items.iter().enumerate() {
			let chip = (1 + (index % 3)).to_string();
			match item {
				ChangelogItem::Editor(release) => {
					let id = format!("editor-v{}", release.version);
					let mut body_div = div().class("release__body");
					let mut lede_html = format!(
						"canvist {} is on {REGISTRIES}. <a class=\"nowrap\" \
						 href=\"/docs/quick-start\">Pick your platform</a> to install it, or read \
						 <a class=\"nowrap\" href=\"{}\">the full release notes</a>.",
						release.version, release.url
					);
					if let Some(caveat) = release_caveat(&release.version) {
						lede_html.push(' ');
						lede_html.push_str(caveat);
					}
					body_div = body_div.child(
						p().class("release__lede")
							.raw_html(RawHtml::trusted(lede_html)),
					);

					for sec in &release.sections {
						let mut entries_ul = ul().class("entries entries--headlines");
						for entry in &sec.entries {
							let mut item_li = li().class("entry entry--headline").child(
								h4().class("entry__summary").child(
									a().attr("href", &entry.url).raw_html(RawHtml::trusted(
										with_code_and_compounds(&entry.title),
									)),
								),
							);
							if let Some(ref migration) = entry.migration {
								item_li = item_li.child(
									a().class("status entry__migration")
										.attr("data-status", "building")
										.attr("href", migration)
										.text("Needs migration")
										.child(
											span()
												.class("visually-hidden")
												.text(": how to upgrade"),
										),
								);
							}
							if !entry.summary.is_empty() {
								item_li = item_li.child(p().class("entry__details").raw_html(
									RawHtml::trusted(with_code_and_compounds(&entry.summary)),
								));
							}
							entries_ul = entries_ul.child(item_li);
						}
						body_div = body_div.child(
							section()
								.class("release__section")
								.child(h3().class("release__section-title").text(&sec.title))
								.child(entries_ul),
						);
					}

					list = list.child(
						li().class("chip release split")
							.attr("data-chip", chip)
							.id(&id)
							.child(
								header()
									.class("release__head")
									.child(
										h2().class("release__version").child(
											a().attr("href", format!("#{id}"))
												.child(
													span().class("release__product").text("Editor"),
												)
												.text(format!(" {}", release.version)),
										),
									)
									.child(
										time()
											.class("release__date")
											.attr("datetime", &release.date)
											.text(format_en_gb_date(&release.date)),
									),
							)
							.child(body_div),
					);
				}
				ChangelogItem::App(release) => {
					let id = format!("v{}", release.version);
					let mut ordered_sections: Vec<_> = release.sections.iter().collect();
					ordered_sections.sort_by_key(|s| section_rank(&s.title));

					let mut body_div = div().class("release__body");
					for sec in ordered_sections {
						let mut entries_ul = ul().class("entries");
						for entry in &sec.entries {
							entries_ul = entries_ul.child(
								li().class("entry")
									.child(h4().class("entry__summary").text(&entry.summary))
									.child(div().class("entry__details").raw_html(
										RawHtml::trusted(nowrap_short_links(&entry.html)),
									)),
							);
						}
						body_div = body_div.child(
							section()
								.class("release__section")
								.child(h3().class("release__section-title").text(&sec.title))
								.child(entries_ul),
						);
					}

					list = list.child(
						li().class("chip release split")
							.attr("data-chip", chip)
							.id(&id)
							.child(
								header()
									.class("release__head")
									.child(
										h2().class("release__version").child(
											a().attr("href", format!("#{id}"))
												.child(
													span()
														.class("release__product")
														.text("Website and Cloud"),
												)
												.text(format!(" {}", release.version)),
										),
									)
									.child(
										time()
											.class("release__date")
											.attr("datetime", &release.date)
											.text(format_en_gb_date(&release.date)),
									),
							)
							.child(body_div),
					);
				}
			}
		}
		HtmlNode::from(list)
	};

	let deck = div()
		.class("deck changelog")
		.child(
			section()
				.class("chip changelog__intro split")
				.attr("data-chip", "0")
				.attr("aria-labelledby", "changelog-title")
				.child(
					h1().id("changelog-title")
						.class("page-title")
						.text("What’s new"),
				)
				.child(p().raw_html(RawHtml::trusted(format!(
					"Changes you’ll notice on the canvist website and in canvist Cloud, newest \
					 first, plus the headlines of the latest editor release. Every package’s own \
					 notes are in its <a class=\"nowrap\" href=\"{GITHUB_URL}/releases\">release \
					 notes on GitHub</a>."
				)))),
		)
		.child(body);

	let mut meta = PageMeta::new(
		"Changelog",
		"What’s new in canvist: new features, fixes and pricing changes on the website and \
		 canvist Cloud, plus the biggest editor news, newest first.",
		"/changelog",
		origin,
	);
	meta.page_css = CSS_CHANGELOG;
	render_base_page(&meta, brand, HtmlNode::from(deck))
}
