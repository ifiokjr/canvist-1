//! `canvist_website` — pure-Rust `LeptosKit` SSR + islands website for canvist.dev.

pub mod data;

#[cfg(feature = "ssr")]
pub mod ssr;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
pub mod client;

/// Client-side WebAssembly entry point invoked by `LeptosKit`'s islands hydration script.
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate_islands() {
	console_error_panic_hook::set_once();
	client::register_all_islands();
	leptoskit_web::hydrate_islands();
}

/// Alias for non-island hydration callers.
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
	hydrate_islands();
}
