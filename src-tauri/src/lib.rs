//! Thin Tauri 2.x shell wiring React IPC commands to `folderpilot-core`.

pub mod ai;
pub mod commands;
pub mod dto;
pub mod events;
pub mod state;

use folderpilot_core::storage::{Database, SettingsRepository};
use state::AppState;
use std::path::PathBuf;
use tauri::Manager;
use tracing::{error, info};
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

fn resolve_app_data_dir(app: &tauri::App) -> anyhow::Result<PathBuf> {
    let dir = app.path().app_local_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn init_logging(log_dir: &std::path::Path) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    if std::fs::create_dir_all(log_dir).is_err() {
        return None;
    }
    let file_appender = tracing_appender::rolling::daily(log_dir, "folderpilot.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,folderpilot_core=debug,folderpilot_lib=debug"));

    let _ = tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt::layer().with_ansi(false).with_writer(non_blocking))
        .with(fmt::layer().with_target(true))
        .try_init();

    Some(guard)
}

/// Runs the FolderPilot Tauri desktop application.
pub fn run() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let env_file_found = ai::load_dotenv_quietly();
            let app_data_dir = resolve_app_data_dir(app)?;
            let log_dir = app_data_dir.join("logs");
            let log_guard = init_logging(&log_dir);

            let db_path = app_data_dir.join("data").join("folderpilot.db");
            let db = Database::open(&db_path)?;
            let schema_version = db.schema_version()?;

            // Auto-enable external AI when `.env` provides a valid non-placeholder GEMINI_API_KEY.
            let ai_status = ai::read_gemini_status(env_file_found);
            if env_file_found && ai_status.key_configured {
                let repo = SettingsRepository::new(&db);
                if let Ok(mut current) = repo.load()
                    && !current.ai_enabled
                {
                    current.ai_enabled = true;
                    if repo.save(&current).is_ok() {
                        info!(
                            model = %ai_status.model,
                            "auto-enabled external AI integration from .env"
                        );
                    }
                }
            }

            info!(
                db_path = %db_path.display(),
                schema_version,
                env_file_found,
                ai_key_configured = ai_status.key_configured,
                "FolderPilot desktop shell initialized"
            );

            app.manage(AppState::new(
                db,
                db_path,
                log_dir,
                env_file_found,
                log_guard,
            ));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::system::ping,
            commands::system::get_app_info,
            commands::system::get_settings,
            commands::system::update_settings,
            commands::system::run_foundation_check,
            commands::system::cancel_job,
            commands::system::save_sample_rules_md,
            commands::scan::select_and_validate_root,
            commands::scan::start_scan,
            commands::scan::get_scan_session,
            commands::scan::list_scan_sessions,
            commands::scan::get_scan_items,
            commands::analysis::start_analysis,
            commands::analysis::get_analysis_results,
            commands::analysis::get_plan_preview,
            commands::analysis::update_plan_overrides,
            commands::execute::execute_plan,
            commands::history::list_transactions,
            commands::history::get_transaction_detail,
            commands::history::check_undo_eligibility_cmd,
            commands::history::execute_undo,
            commands::history::check_pending_recovery,
            commands::history::resolve_recovery,
            commands::ai::get_ai_status,
        ])
        .run(tauri::generate_context!());

    if let Err(err) = result {
        error!(error = %err, "failed to run Tauri application");
    }
}
