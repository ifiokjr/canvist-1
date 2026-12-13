//! Playground examples and live extension catalog shared between SSR and
//! the `wasm32` playground island.

/// One starter example shown in `/playground`'s example picker.
#[derive(Clone, Copy, Debug)]
pub struct PlaygroundExample {
	pub id: &'static str,
	pub title: &'static str,
	/// Summary containing `{count}` placeholder replaced with the total extension count.
	pub summary: &'static str,
	/// Default Markdown document loaded into the live canvist engine.
	pub markdown: &'static str,
	/// Initial switchable extensions enabled for this example (`None` = all extensions).
	pub default_extensions: Option<&'static [&'static str]>,
	/// Whether the example starts in multi-peer collaboration mode (CRDT peers).
	pub peers: usize,
	/// Whether this example shows the live conversion / headless inspector panel.
	pub show_server_doc: bool,
	/// Source snippet displayed in the Code pane.
	pub code_label: &'static str,
	pub code_lang: &'static str,
	pub code: &'static str,
}

/// Extension metadata rendered in the playground's Extensions panel.
#[derive(Clone, Debug)]
pub struct ExtensionEntry {
	pub name: &'static str,
	pub commands: Vec<String>,
}

/// StarterKit extensions in canonical registration order (matches `canvist_headless::named`).
pub const STARTER_KIT_NAMES: &[&str] = &[
	"heading",
	"blockquote",
	"codeBlock",
	"hardBreak",
	"horizontalRule",
	"bulletList",
	"orderedList",
	"listItem",
	"taskList",
	"bold",
	"italic",
	"underline",
	"strike",
	"code",
	"link",
	"history",
	"trailingNode",
];

/// Beyond-the-StarterKit extensions compiled with `canvist_headless/full`.
pub const EXTRA_EXTENSION_NAMES: &[&str] = &[
	"subscript",
	"superscript",
	"highlight",
	"textStyle",
	"color",
	"backgroundColor",
	"fontFamily",
	"fontSize",
	"lineHeight",
	"textAlign",
	"typography",
	"characterCount",
	"placeholder",
	"mention",
	"hashtag",
	"emoji",
	"image",
	"youtube",
	"twitch",
	"audio",
	"file",
	"details",
	"callout",
	"mathematics",
	"table",
	"findAndReplace",
	"tableOfContents",
	"comments",
	"dragHandle",
	"clearFormatting",
	"ink",
	"kinetic",
	"markdownReveal",
	"conditional",
];

/// Total number of switchable extensions.
pub const EXTENSION_COUNT: usize = STARTER_KIT_NAMES.len() + EXTRA_EXTENSION_NAMES.len();

/// Default example id opened on `/playground`.
pub const DEFAULT_EXAMPLE: &str = "editor";

/// Helper copy shown at the top of the Extensions sidebar.
pub const SWITCH_NOTE: &str = "Switching one rebuilds the live schema, updates the toolbar and \
                               code, and re-renders the document.";

/// Default extensions for the `editor` example (matching the original playground).
pub const EDITOR_EXAMPLE_EXTENSIONS: &[&str] = &[
	"heading",
	"blockquote",
	"bulletList",
	"listItem",
	"bold",
	"italic",
	"link",
	"history",
];

/// All four playground examples.
pub const EXAMPLES: &[PlaygroundExample] = &[
	PlaygroundExample {
		id: "editor",
		title: "Editor",
		summary: "The browser editor. Each on/off format you switch on adds its toolbar button.",
		markdown: "\
## Switch extensions on and off

**Bold**, *italic*, and ~~struck~~ text only look that way while their extensions are on.

- A bullet list
- with two items

* [ ] And a task, once Task list is on

> Type `## ` at the start of a line for a heading.

```
code, with Code block on
```",
		default_extensions: Some(EDITOR_EXAMPLE_EXTENSIONS),
		peers: 1,
		show_server_doc: true,
		code_label: "editor.md",
		code_lang: "markdown",
		code: "\
## Switch extensions on and off

**Bold**, *italic*, and ~~struck~~ text only look that way while their extensions are on.

- A bullet list
- with two items

* [ ] And a task, once Task list is on

> Type `## ` at the start of a line for a heading.

```
code, with Code block on
```",
	},
	PlaygroundExample {
		id: "extensions",
		title: "Every extension",
		summary: "One document using all {count} extensions, parsed and painted live in \
		          this\u{00a0}tab.",
		markdown: "\
# Every extension, one document

Switch an extension off and its syntax arrives as **plain text**: ==highlights==, H<sub>2</sub>O, \
		           E=mc<sup>2</sup>, and the area $\\pi r^2$.

> [!NOTE]
> Callouts are quotes with a type.

| Extension | Adds |
| --- | --- |
| table | this table |
| highlight | ==marks== |

- [x] Task lists
- [ ] ~~Struck~~ tasks",
		default_extensions: None,
		peers: 1,
		show_server_doc: true,
		code_label: "extensions.md",
		code_lang: "markdown",
		code: "\
# Every extension, one document

Switch an extension off and its syntax arrives as **plain text**: ==highlights==, H<sub>2</sub>O, \
		       E=mc<sup>2</sup>, and the area $\\pi r^2$.

> [!NOTE]
> Callouts are quotes with a type.

| Extension | Adds |
| --- | --- |
| table | this table |
| highlight | ==marks== |

- [x] Task lists
- [ ] ~~Struck~~ tasks",
	},
	PlaygroundExample {
		id: "collaboration",
		title: "Collaboration",
		summary: "Live CRDT peers running in this tab, syncing every keystroke in real time.",
		markdown: "\
**Shared notes.** Type in either editor, and watch the other one\u{2019}s document and cursor stay \
		           in sync.

- Edits merge in any order through `canvist_headless` CRDT
- Add up to 4 live peers in the same room",
		default_extensions: Some(STARTER_KIT_NAMES),
		peers: 2,
		show_server_doc: true,
		code_label: "room.md",
		code_lang: "markdown",
		code: "\
**Shared notes.** Type in either editor, and watch the other one\u{2019}s document and cursor stay \
		       in sync.

- Edits merge in any order through `canvist_headless` CRDT
- Add up to 4 live peers in the same room",
	},
	PlaygroundExample {
		id: "convert",
		title: "Convert & export",
		summary: "Parse Markdown and export ProseMirror JSON, HTML, Markdown, and plain text \
		          instantaneously.",
		markdown: "\
# Server-side conversion

Edit the Markdown on the left and watch **HTML**, **JSON**, and **Markdown** output update from \
		           the same Rust core that runs on your server.

> One schema in the browser and on the server means exports never drift.",
		default_extensions: Some(STARTER_KIT_NAMES),
		peers: 1,
		show_server_doc: true,
		code_label: "convert.md",
		code_lang: "markdown",
		code: "\
# Server-side conversion

Edit the Markdown on the left and watch **HTML**, **JSON**, and **Markdown** output update from \
		       the same Rust core that runs on your server.

> One schema in the browser and on the server means exports never drift.",
	},
];

/// Look up an example by id.
pub fn example_by_id(id: &str) -> &'static PlaygroundExample {
	EXAMPLES
		.iter()
		.find(|example| example.id == id)
		.unwrap_or(&EXAMPLES[0])
}

/// Build the full StarterKit + Extras extension catalog by inspecting the real
/// `canvist_headless::Engine` in this workspace!
pub fn build_extension_catalog() -> (Vec<ExtensionEntry>, Vec<ExtensionEntry>) {
	let all_names: Vec<String> = STARTER_KIT_NAMES
		.iter()
		.chain(EXTRA_EXTENSION_NAMES.iter())
		.map(|name| (*name).to_owned())
		.collect();
	let mut commands_by_ext = std::collections::HashMap::<String, Vec<String>>::new();
	if let Ok(engine) = canvist_headless::Engine::named(&all_names)
		&& let Some(items) = engine.metadata().as_array()
	{
		for item in items {
			let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
				continue;
			};
			let cmds: Vec<String> = item
				.get("commands")
				.and_then(|v| v.as_array())
				.map(|arr| {
					arr.iter()
						.filter_map(|c| c.get("name").and_then(|v| v.as_str()).map(str::to_owned))
						.collect()
				})
				.unwrap_or_default();
			commands_by_ext.insert(name.to_owned(), cmds);
		}
	}

	let build_group = |names: &[&'static str]| -> Vec<ExtensionEntry> {
		names
			.iter()
			.map(|name| {
				ExtensionEntry {
					name,
					commands: commands_by_ext.get(*name).cloned().unwrap_or_default(),
				}
			})
			.collect()
	};

	(
		build_group(STARTER_KIT_NAMES),
		build_group(EXTRA_EXTENSION_NAMES),
	)
}
