//! The seven canvist hosts and where each one stands, from
//! `docs/src/quick-start/readme.md`.

/// Host readiness status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformStatus {
	Live,
	Preview,
}

/// One platform pill on the landing page's Everywhere section.
#[derive(Clone, Copy, Debug)]
pub struct Platform {
	pub id: &'static str,
	pub name: &'static str,
	pub how: &'static str,
	pub status: PlatformStatus,
	pub status_text: &'static str,
	/// True when the Everywhere stage renders this host inside a phone bezel.
	pub is_phone: bool,
}

/// All seven hosts in display order.
pub const PLATFORMS: &[Platform] = &[
	Platform {
		id: "web",
		name: "Web",
		how: "wasm and Canvas2D, input through EditContext",
		status: PlatformStatus::Live,
		status_text: "available · React, Vue, SSR",
		is_phone: false,
	},
	Platform {
		id: "desktop",
		name: "Desktop",
		how: "a winit window painted with vello",
		status: PlatformStatus::Live,
		status_text: "available · macOS, Windows, Linux",
		is_phone: false,
	},
	Platform {
		id: "ios",
		name: "iOS",
		how: "CanvistView over UITextInput and CoreText",
		status: PlatformStatus::Live,
		status_text: "available · UIKit, SwiftUI",
		is_phone: true,
	},
	Platform {
		id: "android",
		name: "Android",
		how: "CanvistView over InputConnection",
		status: PlatformStatus::Live,
		status_text: "available · Views, Jetpack Compose",
		is_phone: true,
	},
	Platform {
		id: "flutter",
		name: "Flutter",
		how: "a plugin over flutter_rust_bridge",
		status: PlatformStatus::Live,
		status_text: "available · iOS, Android, desktop",
		is_phone: false,
	},
	Platform {
		id: "react-native",
		name: "React Native",
		how: "a Fabric component over the iOS and Android views",
		status: PlatformStatus::Preview,
		status_text: "preview · npm, iOS pod from source",
		is_phone: true,
	},
	Platform {
		id: "lynx",
		name: "Lynx",
		how: "a custom native element over the iOS and Android views",
		status: PlatformStatus::Preview,
		status_text: "preview · npm, iOS pod from source",
		is_phone: true,
	},
];
