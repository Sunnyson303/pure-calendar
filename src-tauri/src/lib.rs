mod calendar;
mod settings;
mod tray;

use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use chrono::Local;
use serde::Deserialize;
use tauri::{AppHandle, Manager, Runtime, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

use calendar::{MonthView, TodayInfo};
use settings::{Settings, TrayStyle, WeekStart};

const BUILTIN_QUOTES: [&str; 3] = [
    "慢慢来，比较快。🐢",
    "保持热爱，奔赴山海。🌊",
    "今天也要好好爱自己。🌷",
];

const QUOTES_JSON: &str = include_str!("../data/quotes.json");

/// 应用级内存状态。设置写入磁盘成功后才替换这里的内容。
pub struct AppState {
    pub settings: Mutex<Settings>,
    pub last_blur: Mutex<Option<Instant>>,
}

fn lock_settings(state: &AppState) -> MutexGuard<'_, Settings> {
    state
        .settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn current_settings<R: Runtime>(app: &AppHandle<R>) -> Settings {
    lock_settings(&app.state::<AppState>()).clone()
}

fn write_settings(
    app: &AppHandle,
    update: impl FnOnce(&mut Settings),
) -> Result<Settings, String> {
    let state = app.state::<AppState>();
    let mut guard = lock_settings(&state);
    let mut next = guard.clone();
    update(&mut next);

    // 先写盘；失败时内存保持原状。
    next.save(app)?;
    *guard = next.clone();
    Ok(next)
}

#[tauri::command]
fn get_month(app: AppHandle, year: i32, month: u32) -> Result<MonthView, String> {
    let week_start = lock_settings(&app.state::<AppState>()).week_start;
    calendar::month_view(year, month, Local::now().date_naive(), week_start)
}

#[tauri::command]
fn get_today_info() -> Result<TodayInfo, String> {
    calendar::today_info(Local::now().date_naive())
}

#[derive(Deserialize)]
struct QuoteFile {
    #[serde(default)]
    quotes: Vec<String>,
}

fn quote_pool() -> &'static [String] {
    static QUOTES: OnceLock<Vec<String>> = OnceLock::new();
    QUOTES
        .get_or_init(|| {
            serde_json::from_str::<QuoteFile>(QUOTES_JSON)
                .map(|file| file.quotes)
                .unwrap_or_default()
        })
        .as_slice()
}

fn random_quote() -> String {
    let quotes = quote_pool();
    if quotes.is_empty() {
        BUILTIN_QUOTES[fastrand::usize(..BUILTIN_QUOTES.len())].to_string()
    } else {
        quotes[fastrand::usize(..quotes.len())].clone()
    }
}

#[tauri::command]
fn get_quote() -> String {
    random_quote()
}

#[tauri::command]
fn get_auto_launch(app: AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn set_auto_launch(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let autolaunch = app.autolaunch();
    if enabled {
        autolaunch.enable().map_err(|error| error.to_string())?;
    } else {
        autolaunch.disable().map_err(|error| error.to_string())?;
    }
    autolaunch.is_enabled().map_err(|error| error.to_string())
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Result<Settings, String> {
    Ok(current_settings(&app))
}

#[tauri::command]
fn set_tray_style(app: AppHandle, style: String) -> Result<Settings, String> {
    let style: TrayStyle = style.parse()?;
    write_settings(&app, |settings| settings.tray_style = style)
}

#[tauri::command]
fn set_week_start(app: AppHandle, week_start: String) -> Result<Settings, String> {
    let week_start: WeekStart = week_start.parse()?;
    write_settings(&app, |settings| settings.week_start = week_start)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_nspanel::init())
        .invoke_handler(tauri::generate_handler![
            get_month,
            get_today_info,
            get_quote,
            get_auto_launch,
            set_auto_launch,
            quit_app,
            get_settings,
            set_tray_style,
            set_week_start,
        ])
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.handle()
                .set_activation_policy(tauri::ActivationPolicy::Accessory)?;

            let loaded = Settings::load(app.handle());
            let _ = app.manage(AppState {
                settings: Mutex::new(loaded),
                last_blur: Mutex::new(None),
            });

            let main_window = app.get_webview_window("main");
            if let Some(window) = main_window.as_ref() {
                // 普通 NSWindow 在全屏 Space 中无法可靠地覆盖其它应用；
                // 转成非激活 NSPanel，并加入所有 Space 与全屏辅助窗口集合。
                tray::configure_panel(window)?;
            }

            // 设置必须在创建托盘之前进入状态。
            tray::create(app.handle())?;

            if let Some(window) = main_window {
                let event_window = window.clone();
                let handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::Focused(false) = event {
                        #[cfg(debug_assertions)]
                        if event_window.is_devtools_open() {
                            return;
                        }

                        if event_window.is_visible().unwrap_or(false) {
                            {
                                let state = handle.state::<AppState>();
                                let mut last_blur = state
                                    .last_blur
                                    .lock()
                                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                                *last_blur = Some(Instant::now());
                            }
                            tray::hide_panel(&handle);
                        }
                    }
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running PureCalendar");
}
