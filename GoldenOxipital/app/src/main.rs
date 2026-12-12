#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

include!(concat!(env!("OUT_DIR"), "/ui_assets.rs"));

const APP_UI_DEV_SERVER: golden_core::app::FrontendDevServerConfig =
    golden_core::app::FrontendDevServerConfig {
        working_dir: concat!(env!("CARGO_MANIFEST_DIR"), "/ui"),
        npm_script: "dev",
        url: "http://127.0.0.1:5174",
    };

fn main() -> std::io::Result<()> {
    golden_core::app::run_default_with_ui_assets_and_dev_server::<
        golden_oxipital::AppNode,
        tauri::Wry,
    >(
        tauri::generate_context!(),
        APP_UI_ASSETS,
        Some(APP_UI_DEV_SERVER),
    )
}
