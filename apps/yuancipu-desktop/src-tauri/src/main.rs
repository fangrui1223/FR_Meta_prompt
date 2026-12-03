// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Some(code) = yuancipu_desktop_lib::run_portable_cli(&std::env::args_os().collect::<Vec<_>>()) {
        std::process::exit(code);
    }
    if let Some(code) = yuancipu_desktop_lib::run_experiment_cli(&std::env::args_os().collect::<Vec<_>>()) {
        std::process::exit(code);
    }
    if let Some(code) =
        yuancipu_desktop_lib::run_resource_iteration_cli(&std::env::args_os().collect::<Vec<_>>())
    {
        std::process::exit(code);
    }
    yuancipu_desktop_lib::run()
}
