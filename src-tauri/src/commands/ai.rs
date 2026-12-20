//! Thin Tauri IPC command reporting optional AI configuration status (never leaks API keys).

use crate::{
    ai::{AiProviderStatus, read_gemini_status},
    state::AppState,
};
use tauri::State;

/// Returns whether `GEMINI_API_KEY` is configured via `.env` / environment without returning the secret.
#[tauri::command]
pub fn get_ai_status(state: State<'_, AppState>) -> AiProviderStatus {
    read_gemini_status(state.env_file_found)
}
