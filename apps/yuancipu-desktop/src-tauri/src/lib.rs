mod batch_planner;
mod codex_task;
mod comparison_control;
mod comparison_draft;
mod comparison_record;
mod content;
mod details;
mod diagnostics;
mod draft_editor;
mod error;
mod experiments;
mod experiments_ai;
mod experiment_archive;
mod experiment_cli;
pub use experiment_cli::run as run_experiment_cli;
mod family_workspace;
mod indexer;
mod intake;
mod intake_import;
mod local_state;
mod management;
mod modular;
mod repository;
mod resources;
mod resource_current;
mod resource_create;
mod resource_updates;
mod resource_specification;
mod resource_iteration_cli;
pub use resource_iteration_cli::run as run_resource_iteration_cli;
mod composition;
mod run_initial_assessment;
mod skill_intake;
mod thumbnail;
mod watcher;
mod usage_guide;
mod portable_check;
pub use portable_check::run_cli as run_portable_cli;

use batch_planner::{export_batch_meta_prompt, list_batch_fit_cards};
use experiments::experiment_command;
use experiments_ai::experiment_ai_command;
use experiment_archive::experiment_archive_command;
use codex_task::{build_codex_task, list_version_comparisons};
use resource_create::{create_current_resource, update_current_resource_images};
use resource_current::{get_current_resource_usage, set_current_resource_archived, list_current_resources, read_current_resource, save_current_resource, undo_current_resource};
use resource_specification::get_resource_card_standard;
use resource_updates::{start_resource_update, get_resource_update_job, cancel_resource_update};
use composition::{list_compositions, save_composition, check_composition, build_composition, read_composition_artifact};
use comparison_control::assess_comparison_controls;
use comparison_draft::{load_comparison_draft, save_comparison_draft};
use comparison_record::{list_formal_comparisons, read_formal_comparison, save_formal_comparison};
use content::{read_skill_package_index, read_version_content};
use details::{read_run_execution_prompt, read_run_shot_prompt, read_version_run_detail};
use diagnostics::{run_environment_diagnostics, run_repository_diagnostics};
use draft_editor::{
    list_prompt_draft_recoveries, read_prompt_draft, read_prompt_draft_recovery, save_prompt_draft,
    save_prompt_draft_recovery,
};
use family_workspace::{
    create_family_workspace, list_family_workspaces, read_family_workspace_draft,
    save_family_workspace_draft,
};
use indexer::build_repository_index;
use intake::{
    find_visually_similar_cases, inspect_intake_sources, match_intake_cases,
    read_intake_prompt_sources,
};
use intake_import::execute_quick_intake;
use local_state::{load_local_ui_state, save_local_ui_state};
use management::{
    publish_version, read_publication_preflight, read_recommendation_preflight,
    read_version_language_workflow, save_family_management_annotations,
    save_version_management_annotations, set_family_cover_run, set_recommended_version,
    set_version_language_workflow, set_version_representative_run, set_version_visibility,
};
use modular::{create_modular_change_set, read_modular_module, read_modular_package_summary};
use repository::{load_repository_selection, save_repository_selection, validate_repository};
use resources::{
    build_resource_draft_codex_task, read_resource_library, read_resource_manifest,
    save_resource_draft,
};
use run_initial_assessment::{read_run_initial_assessment, save_run_initial_assessment};
use serde::Serialize;
use skill_intake::{import_skill_workspace, inspect_skill_package};
use thumbnail::{get_or_create_thumbnail, get_original_image};
use watcher::{RepositoryWatcherState, start_repository_watch, stop_repository_watch};

#[derive(Serialize)]
struct HealthStatus {
    app: &'static str,
    version: &'static str,
    backend: &'static str,
}

#[tauri::command]
fn health_check(app: tauri::AppHandle, probe: tauri::State<'_, portable_check::StartupProbe>) -> Result<HealthStatus, String> {
    probe.record_frontend_ready(&app)?;
    Ok(HealthStatus {
        app: "元词谱",
        version: env!("CARGO_PKG_VERSION"),
        backend: "ready",
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    run_with_startup_probe(None);
}

pub(crate) fn run_with_startup_probe(receipt: Option<std::path::PathBuf>) {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(RepositoryWatcherState::default())
        .manage(portable_check::StartupProbe::new(receipt))
        .invoke_handler(tauri::generate_handler![
            health_check,
            experiment_command,
            experiment_ai_command,
            experiment_archive_command,
            get_resource_card_standard,
            create_current_resource,
            update_current_resource_images,
            get_current_resource_usage,
            set_current_resource_archived,
            list_current_resources,
            read_current_resource,
            save_current_resource,
            undo_current_resource,
            start_resource_update,
            get_resource_update_job,
            cancel_resource_update,
            list_compositions,
            save_composition,
            check_composition,
            build_composition,
            read_composition_artifact,
            list_batch_fit_cards,
            export_batch_meta_prompt,
            build_codex_task,
            list_version_comparisons,
            assess_comparison_controls,
            load_comparison_draft,
            save_comparison_draft,
            list_formal_comparisons,
            read_formal_comparison,
            save_formal_comparison,
            read_version_content,
            read_skill_package_index,
            read_version_run_detail,
            read_run_execution_prompt,
            read_run_shot_prompt,
            read_modular_package_summary,
            read_modular_module,
            create_modular_change_set,
            read_resource_library,
            read_resource_manifest,
            save_resource_draft,
            build_resource_draft_codex_task,
            run_environment_diagnostics,
            run_repository_diagnostics,
            read_prompt_draft,
            save_prompt_draft,
            list_prompt_draft_recoveries,
            save_prompt_draft_recovery,
            read_prompt_draft_recovery,
            list_family_workspaces,
            read_family_workspace_draft,
            save_family_workspace_draft,
            create_family_workspace,
            build_repository_index,
            inspect_intake_sources,
            read_intake_prompt_sources,
            match_intake_cases,
            find_visually_similar_cases,
            execute_quick_intake,
            inspect_skill_package,
            import_skill_workspace,
            read_run_initial_assessment,
            save_run_initial_assessment,
            get_or_create_thumbnail,
            get_original_image,
            load_local_ui_state,
            load_repository_selection,
            save_local_ui_state,
            save_family_management_annotations,
            save_version_management_annotations,
            read_recommendation_preflight,
            set_recommended_version,
            read_publication_preflight,
            publish_version,
            read_version_language_workflow,
            set_version_language_workflow,
            set_family_cover_run,
            set_version_representative_run,
            set_version_visibility,
            save_repository_selection,
            start_repository_watch,
            stop_repository_watch,
            validate_repository
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
