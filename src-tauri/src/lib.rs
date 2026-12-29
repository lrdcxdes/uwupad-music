mod discord_rpc;
mod nav;
mod updater;

use std::sync::{Arc, OnceLock};

use discord_rpc::{DiscordRpcManager, PlaybackState};
use nav::{classify_url, NavDecision, MUSIC_HOME_URL};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_opener::OpenerExt;
use url::Url;

const MAIN_WINDOW_LABEL: &str = "main";

fn focus_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        if window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false) {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
}

#[tauri::command]
fn sync_playback_state(state: PlaybackState, rpc: State<'_, DiscordRpcManager>) {
    rpc.update(state);
}

#[tauri::command]
fn clear_presence(rpc: State<'_, DiscordRpcManager>) {
    rpc.clear();
}

/// Compatibility shim for uwupad.me/music's built-in `scheduleRPC()` call so it never throws.
/// Rich playback state (including `playbackRate` and `track_url`) is handled by `bridge.js`.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn update_presence(
    _song: Option<String>,
    _artist: Option<String>,
    _cover_url: Option<String>,
    _duration_sec: Option<f64>,
    _position_sec: Option<f64>,
    _is_playing: Option<bool>,
) {
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_hide = MenuItem::with_id(app, "show_hide", "Show / Hide", true, None::<&str>)?;
    let check_updates =
        MenuItem::with_id(app, "check_updates", "Check for Updates", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_hide, &check_updates, &quit])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("UwUpad Music")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show_hide" => toggle_main_window(app),
            "check_updates" => updater::check_for_updates(app.clone(), true),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_handle_slot: Arc<OnceLock<AppHandle>> = Arc::new(OnceLock::new());
    let join_slot = Arc::clone(&app_handle_slot);
    let rpc_manager = DiscordRpcManager::spawn(Arc::new(move |url_str| {
        if let Some(handle) = join_slot.get() {
            focus_main_window(handle);
            if let Some(win) = handle.get_webview_window(MAIN_WINDOW_LABEL) {
                if let Ok(target) = Url::parse(&url_str) {
                    let _ = win.navigate(target);
                }
            }
        }
    }));

    tauri::Builder::default()
        .manage(rpc_manager)
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            focus_main_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            sync_playback_state,
            clear_presence,
            update_presence,
        ])
        .setup(move |app| {
            let _ = app_handle_slot.set(app.handle().clone());
            let app_handle_nav = app.handle().clone();
            let app_handle_new = app.handle().clone();

            let music_url = Url::parse(MUSIC_HOME_URL).expect("valid MUSIC_HOME_URL");

            WebviewWindowBuilder::new(app, MAIN_WINDOW_LABEL, WebviewUrl::External(music_url))
                .title("UwUpad Music")
                .inner_size(1280.0, 820.0)
                .min_inner_size(900.0, 600.0)
                .center()
                .initialization_script(include_str!("bridge.js"))
                .on_navigation(move |url| match classify_url(url) {
                    NavDecision::Allow => true,
                    NavDecision::RedirectToMusic => {
                        let handle = app_handle_nav.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Some(win) = handle.get_webview_window(MAIN_WINDOW_LABEL) {
                                if let Ok(target) = Url::parse(MUSIC_HOME_URL) {
                                    let _ = win.navigate(target);
                                }
                            }
                        });
                        false
                    }
                    NavDecision::OpenExternal => {
                        let _ = app_handle_nav.opener().open_url(url.as_str(), None::<&str>);
                        false
                    }
                })
                .on_new_window(move |url, _features| match classify_url(&url) {
                    NavDecision::Allow => {
                        if let Some(win) = app_handle_new.get_webview_window(MAIN_WINDOW_LABEL) {
                            let _ = win.navigate(url);
                        }
                        NewWindowResponse::Deny
                    }
                    NavDecision::RedirectToMusic => {
                        if let Some(win) = app_handle_new.get_webview_window(MAIN_WINDOW_LABEL) {
                            if let Ok(target) = Url::parse(MUSIC_HOME_URL) {
                                let _ = win.navigate(target);
                            }
                        }
                        NewWindowResponse::Deny
                    }
                    NavDecision::OpenExternal => {
                        let _ = app_handle_new.opener().open_url(url.as_str(), None::<&str>);
                        NewWindowResponse::Deny
                    }
                })
                .build()?;

            build_tray(app.handle())?;

            // Non-blocking startup update check
            updater::check_for_updates(app.handle().clone(), false);

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == MAIN_WINDOW_LABEL {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running UwUpad Music");
}
