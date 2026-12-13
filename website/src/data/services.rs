//! canvist's hosted services, from `docs/src/cloud/readme.md`.

/// Service lifecycle state (`building` = filled dot, `next` = hollow ring).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceStatus {
	Building,
	Next,
}

/// Code sample language on a service detail page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExampleLang {
	Ts,
	Bash,
}

impl ExampleLang {
	/// Fence tag passed to `leptoskit_docs` highlighting.
	pub const fn fence(self) -> &'static str {
		match self {
			Self::Ts => "ts",
			Self::Bash => "bash",
		}
	}

	/// Human-readable header label.
	pub const fn label(self) -> &'static str {
		match self {
			Self::Ts => "TypeScript",
			Self::Bash => "Shell",
		}
	}
}

/// Code example rendered inside a service page's hero chip.
#[derive(Clone, Copy, Debug)]
pub struct ServiceExample {
	pub label: &'static str,
	pub code: &'static str,
	pub lang: ExampleLang,
	/// Trusted HTML note below the code example.
	pub note_html: Option<&'static str>,
}

/// One hosted canvist Cloud service.
#[derive(Clone, Copy, Debug)]
pub struct Service {
	pub id: &'static str,
	pub name: &'static str,
	pub tagline: &'static str,
	pub summary: &'static str,
	pub status: ServiceStatus,
	pub status_text: &'static str,
	pub does: &'static [&'static str],
	pub self_host: &'static str,
	pub example: ServiceExample,
}

/// All three services in display order.
pub const SERVICES: &[Service] = &[
	Service {
		id: "sync",
		name: "Sync",
		tagline: "Real-time collaboration without running a server.",
		summary: "A managed relay for canvist\u{2019}s own CRDT, with persistence, auth, presence \
		          and webhooks. Editors and servers on every platform join over canvist\u{2019}s \
		          binary\u{00a0}sync\u{00a0}protocol.",
		status: ServiceStatus::Building,
		status_text: "Early access",
		does: &[
			"Relays every edit to every peer in a document",
			"Persists each document between sessions",
			"Carries presence: carets, selections and who is here",
			"Authenticates connections and calls your webhooks on change",
		],
		self_host: "Build the relay from the same source and Dockerfile canvist deploys, and run \
		            it on your own infrastructure with the same protocols.",
		example: ServiceExample {
			label: "Connect a browser editor",
			lang: ExampleLang::Ts,
			code: "import { connect, createEditor } from \"@canvist/web/collab\";\n\nconst token \
			       = await fetch(\"/api/canvist-token\")\n  .then((r) => r.text());\nconst host = \
			       document.querySelector(\"#editor\")!;\nconst editor = await \
			       createEditor(host);\nconst connection = connect(editor, {\n  url: \
			       \"wss://SYNC_HOST/v1/sync\",\n  room: \"team/notes\",\n  params: { token \
			       },\n});\nawait connection.whenSynced();",
			note_html: Some(
				"In 0.2.2 this call speaks <code>y-websocket</code>. Cloud\u{00a0}Sync\u{2019}s \
				 native protocol comes with the next <code>@canvist/web</code> release (<a \
				 href=\"/docs/guides/collaboration#which-release-has-native-sync\">which release \
				 has it</a>); until\u{00a0}then, <a \
				 href=\"/docs/guides/collaboration#use-the-next-release-before-it-ships\">build \
				 the package from <code>main</code></a>.",
			),
		},
	},
	Service {
		id: "convert",
		name: "Convert",
		tagline: "JSON, Markdown, HTML and text, one HTTP\u{00a0}call\u{00a0}away.",
		summary: "A REST API that converts between ProseMirror and TipTap JSON, Markdown, HTML \
		          and plain text, using the editor\u{2019}s StarterKit schema.",
		status: ServiceStatus::Building,
		status_text: "Early access",
		does: &[
			"Converts JSON, Markdown, HTML and plain text in any direction",
			"Uses the StarterKit schema: paragraphs, headings, quotes, code blocks, lists and \
			 task lists, rules and line breaks, links and inline marks",
			"Tables, maths and other extensions come later, then DOCX and PDF",
		],
		self_host: "Build the same server from the same source and Dockerfile canvist deploys, \
		            and run it next to your app.",
		example: ServiceExample {
			label: "Markdown to canvist JSON",
			lang: ExampleLang::Bash,
			code: "curl -X POST https://CONVERT_HOST/v1/convert \\\n  -H \"Authorization: Bearer \
			       $CANVIST_API_KEY\" \\\n  -H \"Content-Type: application/json\" \\\n  -d '{ \
			       \"from\": \"markdown\", \"to\": \"json\", \"input\": \"Hello **world**\" }'",
			note_html: None,
		},
	},
	Service {
		id: "history",
		name: "History",
		tagline: "Every version of every document, kept.",
		summary: "Snapshots, named versions and restore for documents on Sync. Scrub back through \
		          a document\u{2019}s life and bring any moment back.",
		status: ServiceStatus::Next,
		status_text: "Next",
		does: &[
			"Takes snapshots of each document",
			"Names the versions you want to keep",
			"Restores any version",
		],
		self_host: "Build the same server from the source canvist deploys and keep every version \
		            on your own storage.",
		example: ServiceExample {
			label: "Name and restore a version (provisional API)",
			lang: ExampleLang::Ts,
			code: "const v = await history.name(\n  \"notes/launch-plan\",\n  \"Sent to \
			       legal\",\n);\n\n// Later:\nawait history.restore(\"notes/launch-plan\", v.id);",
			note_html: None,
		},
	},
];

/// Look up a service by slug (`sync`, `convert`, `history`).
pub fn service_by_id(id: &str) -> Option<(usize, &'static Service)> {
	SERVICES
		.iter()
		.enumerate()
		.find(|(_, service)| service.id == id)
}
