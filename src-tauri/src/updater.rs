use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

pub fn check_for_updates(app: AppHandle, manual: bool) {
    tauri::async_runtime::spawn(async move {
        let updater = match app.updater() {
            Ok(u) => u,
            Err(err) => {
                if manual {
                    eprintln!("[updater] unavailable: {err}");
                }
                return;
            }
        };

        match updater.check().await {
            Ok(Some(update)) => {
                eprintln!(
                    "[updater] update available: {} -> {}",
                    update.current_version, update.version
                );
                if let Err(err) = update.download_and_install(|_, _| {}, || {}).await {
                    eprintln!("[updater] failed to install update: {err}");
                    return;
                }
                app.restart();
            }
            Ok(None) => {
                if manual {
                    eprintln!("[updater] already on the latest version");
                }
            }
            Err(err) => {
                if manual {
                    eprintln!("[updater] check failed: {err}");
                }
            }
        }
    });
}
