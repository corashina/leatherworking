//! Makes the shader programs of the first loading screen at the same time. See `programs.js`.
//! A desktop build does this without help.

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(module = "/src/programs.js")]
    extern "C" {
        pub fn start_together();
        pub fn programs_left() -> usize;
        pub fn start_drawing();
        pub fn watch_drawing();
        pub fn is_drawn() -> bool;
    }
}

#[cfg(target_arch = "wasm32")]
pub use web::*;

#[cfg(not(target_arch = "wasm32"))]
mod desktop {
    pub fn start_together() {}

    pub fn programs_left() -> usize {
        0
    }

    pub fn start_drawing() {}

    pub fn watch_drawing() {}

    pub fn is_drawn() -> bool {
        true
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use desktop::*;
