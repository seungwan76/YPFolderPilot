//! Optional external AI integration isolated in the Tauri desktop shell (Phase 10).
//!
//! `folderpilot-core` remains strictly network-free and offline-first.

pub mod gemini;

pub use gemini::{
    AiProviderStatus, DEFAULT_GEMINI_MODEL, GeminiAiProvider, load_dotenv_quietly,
    read_gemini_status,
};
