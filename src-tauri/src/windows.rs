use crate::Backend;
use flux_core::{DownloadRequest, Status, Task};
use std::path::PathBuf;
use tauri::{Manager, State};

pub fn appearance(window: &tauri::WebviewWindow, transparent: bool) {
    let color = tauri::window::Color(20, 22, 28, if transparent { 0 } else { 255 });
    let _ = window.set_background_color(Some(color));
    #[cfg(target_os = "windows")]
    {
        use tauri::window::{Effect, EffectsBuilder};
        let effects = transparent.then(|| EffectsBuilder::new().effect(Effect::Acrylic).build());
        if let Err(error) = window.set_effects(effects) {
            eprintln!("Window backdrop is unavailable: {error}");
            let _ = window.set_background_color(Some(tauri::window::Color(20, 22, 28, 255)));
        }
    }
}

pub fn show(
    app: &tauri::AppHandle,
    view: &str,
    id: Option<&str>,
    initial_url: Option<&str>,
) -> Result<(), String> {
    if !matches!(
        view,
        "download" | "settings" | "details" | "power" | "complete"
    ) {
        return Err("Unknown window".into());
    }
    if let Some(id) = id {
        uuid::Uuid::parse_str(id).map_err(|e| e.to_string())?;
    }
    let label = format!("{view}-{}", id.unwrap_or("new"));
    if let Some(window) = app.get_webview_window(&label) {
        window.unminimize().map_err(|e| e.to_string())?;
        window.show().map_err(|e| e.to_string())?;
        return window.set_focus().map_err(|e| e.to_string());
    }
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    query.append_pair("view", view);
    if let Some(id) = id {
        query.append_pair("id", id);
    }
    if let Some(value) = initial_url {
        query.append_pair("url", value);
    }
    let locale = app
        .state::<Backend>()
        .locale
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let words = crate::localization::words(&locale);
    let key = if view == "download" {
        "new_download"
    } else if view == "settings" {
        "settings"
    } else if view == "power" {
        "completion_action"
    } else if view == "complete" {
        "download_finished"
    } else {
        "details"
    };
    let title = format!("Flux · {}", words[key].as_str().unwrap_or("Flux"));
    let window = tauri::WebviewWindowBuilder::new(
        app,
        &label,
        tauri::WebviewUrl::App(format!("index.html?{}", query.finish()).into()),
    )
    .title(title)
    .inner_size(
        if matches!(view, "power" | "complete") {
            520.0
        } else if matches!(view, "download" | "details") {
            640.0
        } else {
            680.0
        },
        if view == "power" {
            280.0
        } else if view == "complete" {
            360.0
        } else if matches!(view, "download" | "details") {
            320.0
        } else {
            660.0
        },
    )
    .min_inner_size(
        if matches!(view, "power" | "complete") {
            400.0
        } else if matches!(view, "download" | "details") {
            540.0
        } else {
            570.0
        },
        if view == "power" {
            220.0
        } else if view == "complete" {
            300.0
        } else if matches!(view, "download" | "details") {
            220.0
        } else {
            440.0
        },
    )
    .data_directory(
        flux_core::default_data_directory()
            .map_err(|e| e.to_string())?
            .join("webview"),
    )
    .transparent(true)
    .background_color(tauri::window::Color(20, 22, 28, 255))
    .focused(true)
    .center()
    .build()
    .map_err(|e| e.to_string())?;
    appearance(
        &window,
        app.state::<Backend>()
            .transparency
            .load(std::sync::atomic::Ordering::SeqCst),
    );
    window.show().map_err(|e| e.to_string())?;
    window.set_focus().map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
pub fn resize_surface(window: tauri::WebviewWindow, height: f64) -> Result<(), String> {
    if !["download-", "details-", "complete-", "power-"]
        .iter()
        .any(|prefix| window.label().starts_with(prefix))
    {
        return Err("Only transfer and completion windows can fit their contents".into());
    }
    if !height.is_finite() {
        return Err("Invalid window height".into());
    }
    // A maximized window belongs to the user until it is restored.
    if window.is_maximized().map_err(|e| e.to_string())? {
        return Ok(());
    }
    let monitor = window.current_monitor().map_err(|e| e.to_string())?;
    let maximum = monitor
        .as_ref()
        .map(|m| m.size().height as f64 / m.scale_factor() - 100.0)
        .unwrap_or(800.0)
        .max(220.0);
    let width = window
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(window.scale_factor().map_err(|e| e.to_string())?)
        .width;
    window
        .set_size(tauri::LogicalSize::new(width, height.clamp(220.0, maximum)))
        .map_err(|e| e.to_string())?;
    if let (Some(monitor), Ok(position)) = (monitor, window.outer_position()) {
        let limit = monitor.position().y + monitor.size().height as i32
            - ((height.clamp(220.0, maximum) + 55.0) * monitor.scale_factor()) as i32;
        if position.y > limit {
            window
                .set_position(tauri::PhysicalPosition::new(
                    position.x,
                    limit.max(monitor.position().y),
                ))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
#[tauri::command]
pub async fn open_surface(
    app: tauri::AppHandle,
    view: String,
    id: Option<String>,
    initial_url: Option<String>,
) -> Result<(), String> {
    // WebView2 creation cannot run inside the main-thread IPC callback on Windows.
    tauri::async_runtime::spawn_blocking(move || {
        show(&app, &view, id.as_deref(), initial_url.as_deref())
    })
    .await
    .map_err(|error| error.to_string())?
}
#[tauri::command]
pub async fn close_surface(window: tauri::WebviewWindow) -> Result<(), String> {
    if window.label() == "main" {
        return Err("Main window cannot be closed through this command".into());
    }
    window.close().map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn get_task(id: String, state: State<'_, Backend>) -> Result<Task, String> {
    state.engine.task(&id).await.map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn approve_download(
    id: String,
    input: DownloadRequest,
    directory: PathBuf,
    start: bool,
    state: State<'_, Backend>,
) -> Result<Task, String> {
    state
        .engine
        .approve(&id, input, directory, start)
        .await
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn reject_download(id: String, state: State<'_, Backend>) -> Result<Task, String> {
    state.engine.reject(&id).await.map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn add_download_to(
    input: DownloadRequest,
    directory: Option<PathBuf>,
    start: bool,
    state: State<'_, Backend>,
) -> Result<Task, String> {
    state
        .engine
        .enqueue_with_directory(input, directory, start)
        .await
        .map_err(|e| e.to_string())
}
pub fn child_close(window: &tauri::Window) {
    let app = window.app_handle().clone();
    let label = window.label().to_owned();
    tauri::async_runtime::spawn(async move {
        if label == "power-new" {
            let _ = crate::power::cancel_power(app.clone()).await;
            return;
        }
        if let Some(id) = label.strip_prefix("download-") {
            let state = app.state::<Backend>();
            if state
                .engine
                .task(id)
                .await
                .is_ok_and(|task| task.status == Status::AwaitingApproval)
            {
                if let Err(error) = state.engine.reject(id).await {
                    eprintln!("Cannot reject pending download: {error}");
                    return;
                }
            }
        }
        if let Some(window) = app.get_webview_window(&label) {
            let _ = window.destroy();
        }
    });
}
