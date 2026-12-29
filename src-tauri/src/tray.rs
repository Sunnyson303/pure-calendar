use std::thread;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, Timelike};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime};

use crate::settings::{Settings, TrayStyle};
use crate::AppState;

const TRAY_ID: &str = "main-tray";
const MAIN_WINDOW: &str = "main";
const TICK: Duration = Duration::from_millis(200);
const BLUR_DEBOUNCE: Duration = Duration::from_millis(300);
const TRAY_GAP: f64 = 4.0;
const FALLBACK_WINDOW_WIDTH: f64 = 300.0;
const FALLBACK_WINDOW_HEIGHT: f64 = 600.0;

const CAT_FRAMES: [&[u8]; 4] = [
    include_bytes!("../icons/tray/cat-frame1.png"),
    include_bytes!("../icons/tray/cat-frame2.png"),
    include_bytes!("../icons/tray/cat-frame3.png"),
    include_bytes!("../icons/tray/cat-frame4.png"),
];

const DATE_ICONS: [&[u8]; 31] = [
    include_bytes!("../icons/date/01.png"),
    include_bytes!("../icons/date/02.png"),
    include_bytes!("../icons/date/03.png"),
    include_bytes!("../icons/date/04.png"),
    include_bytes!("../icons/date/05.png"),
    include_bytes!("../icons/date/06.png"),
    include_bytes!("../icons/date/07.png"),
    include_bytes!("../icons/date/08.png"),
    include_bytes!("../icons/date/09.png"),
    include_bytes!("../icons/date/10.png"),
    include_bytes!("../icons/date/11.png"),
    include_bytes!("../icons/date/12.png"),
    include_bytes!("../icons/date/13.png"),
    include_bytes!("../icons/date/14.png"),
    include_bytes!("../icons/date/15.png"),
    include_bytes!("../icons/date/16.png"),
    include_bytes!("../icons/date/17.png"),
    include_bytes!("../icons/date/18.png"),
    include_bytes!("../icons/date/19.png"),
    include_bytes!("../icons/date/20.png"),
    include_bytes!("../icons/date/21.png"),
    include_bytes!("../icons/date/22.png"),
    include_bytes!("../icons/date/23.png"),
    include_bytes!("../icons/date/24.png"),
    include_bytes!("../icons/date/25.png"),
    include_bytes!("../icons/date/26.png"),
    include_bytes!("../icons/date/27.png"),
    include_bytes!("../icons/date/28.png"),
    include_bytes!("../icons/date/29.png"),
    include_bytes!("../icons/date/30.png"),
    include_bytes!("../icons/date/31.png"),
];

#[cfg(target_os = "macos")]
tauri_nspanel::tauri_panel! {
    panel!(CalendarPanel {
        config: {
            can_become_key_window: true,
            can_become_main_window: false,
            is_floating_panel: true,
            hides_on_deactivate: false
        }
    })
}

/// 将 Tauri 主窗口升级成不激活 App 的 NSPanel。
///
/// 普通 NSWindow 在主屏幕进入其它 App 的全屏 Space 时，即使调用 show/set_focus
/// 也只会被系统无视或切回原桌面。全屏 Space 只接受带
/// `CanJoinAllSpaces | FullScreenAuxiliary` 的窗口，并且不能通过激活 App 来抢焦点。
#[cfg(target_os = "macos")]
pub(crate) fn configure_panel(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    use tauri_nspanel::{
        CollectionBehavior, PanelLevel, StyleMask, WebviewWindowExt,
    };

    let panel = window.to_panel::<CalendarPanel>()?;
    panel.set_hides_on_deactivate(false);
    panel.set_released_when_closed(false);
    panel
        .add_style_mask(StyleMask::empty().nonactivating_panel().into())
        .map_err(|error| tauri::Error::Io(std::io::Error::other(error)))?;
    panel.set_collection_behavior(
        CollectionBehavior::new()
            .full_screen_auxiliary()
            .can_join_all_spaces()
            .into(),
    );
    // 弹出菜单层级能稳定覆盖全屏 App 的内容，又不会压过锁屏等系统界面。
    panel.set_level(PanelLevel::PopUpMenu.value());
    Ok(())
}

fn show_panel<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    {
        use tauri_nspanel::ManagerExt;
        if let Ok(panel) = app.get_webview_panel(MAIN_WINDOW) {
            // 不唤醒 App，不触发 Space 切换。
            panel.show_and_make_key();
            return;
        }
    }

    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub(crate) fn hide_panel<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    {
        use tauri_nspanel::ManagerExt;
        if let Ok(panel) = app.get_webview_panel(MAIN_WINDOW) {
            panel.hide();
            return;
        }
    }

    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.hide();
    }
}

fn cat_icon(frame: usize) -> tauri::Result<Image<'static>> {
    Image::from_bytes(CAT_FRAMES[frame % CAT_FRAMES.len()])
}

fn date_icon(day: u32) -> tauri::Result<Image<'static>> {
    let index = day.saturating_sub(1).min(30) as usize;
    Image::from_bytes(DATE_ICONS[index])
}

fn weekday_name(now: &chrono::DateTime<Local>) -> &'static str {
    const NAMES: [&str; 7] = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
    NAMES[now.weekday().num_days_from_sunday() as usize]
}

fn full_title(now: &chrono::DateTime<Local>) -> String {
    format!(
        "\u{2007}{:04}年{:02}月{:02}日\u{2007}{:02}:{:02}:{:02}\u{2007}{}\u{2007}",
        now.year(),
        now.month(),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
        weekday_name(now)
    )
}

fn current_style(app: &AppHandle) -> TrayStyle {
    let state = app.state::<AppState>();
    let settings = state
        .settings
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    settings.tray_style
}

fn build_tray(app: &AppHandle, settings: Settings) -> tauri::Result<()> {
    let quit = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&quit])?;
    let now = Local::now();

    // 不设置悬停 tooltip：系统在相邻状态栏图标间悬停时，可能把两个提示叠在桌面上。
    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            if event.id().as_ref() == "quit" {
                app.exit(0);
            }
        })
        .on_tray_icon_event(handle_tray_event);

    let builder = match settings.tray_style {
        TrayStyle::Full => builder
            .icon(cat_icon(0)?)
            .title(full_title(&now)),
        TrayStyle::Compact => builder.icon_templated(date_icon(now.day())?),
    };

    builder.build(app)?;
    Ok(())
}

fn handle_tray_event<R: Runtime>(tray: &TrayIcon<R>, event: TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        rect,
        ..
    } = event
    {
        toggle_panel(tray.app_handle(), rect);
    }
}

fn toggle_panel<R: Runtime>(app: &AppHandle<R>, rect: tauri::Rect) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };

    if window.is_visible().unwrap_or(false) {
        hide_panel(app);
        return;
    }

    {
        let state = app.state::<AppState>();
        let last_blur = state
            .last_blur
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if last_blur
            .is_some_and(|hidden_at: Instant| hidden_at.elapsed() < BLUR_DEBOUNCE)
        {
            return;
        }
    }

    let scale = window.scale_factor().unwrap_or(1.0);
    let icon_position = rect.position.to_physical::<f64>(scale);
    let icon_size = rect.size.to_physical::<f64>(scale);
    let window_size = window.outer_size().unwrap_or_else(|_| {
        PhysicalSize::new(
            (FALLBACK_WINDOW_WIDTH * scale).round() as u32,
            (FALLBACK_WINDOW_HEIGHT * scale).round() as u32,
        )
    });

    let center_x = icon_position.x + icon_size.width / 2.0;
    let icon_center_y = icon_position.y + icon_size.height / 2.0;
    let desired_x = center_x - f64::from(window_size.width) / 2.0;
    let desired_y = icon_position.y + icon_size.height + TRAY_GAP * scale;

    let monitors = window.available_monitors().unwrap_or_default();
    let mut monitor = monitors.iter().find(|monitor| {
        let origin = monitor.position();
        let size = monitor.size();
        center_x >= f64::from(origin.x)
            && center_x <= f64::from(origin.x) + f64::from(size.width)
            && icon_center_y >= f64::from(origin.y)
            && icon_center_y <= f64::from(origin.y) + f64::from(size.height)
    });
    if monitor.is_none() {
        monitor = monitors.first();
    }
    let mut owned_monitor = monitor.cloned();
    if owned_monitor.is_none() {
        owned_monitor = window.current_monitor().ok().flatten();
    }
    if owned_monitor.is_none() {
        owned_monitor = window.primary_monitor().ok().flatten();
    }

    let x = if let Some(monitor) = owned_monitor {
        let left = f64::from(monitor.position().x);
        let right = left + f64::from(monitor.size().width);
        let latest_left = (right - f64::from(window_size.width)).max(left);
        desired_x.clamp(left, latest_left)
    } else {
        desired_x
    };

    let _ = window.set_position(PhysicalPosition::new(
        x.round() as i32,
        desired_y.round() as i32,
    ));
    show_panel(app);
}

fn run_clock(app: AppHandle) {
    let mut style = current_style(&app);
    let mut frame = 0usize;
    let mut last_day = Local::now().day();
    let mut last_title: Option<String> = None;

    loop {
        thread::sleep(TICK);
        let Some(tray) = app.tray_by_id(TRAY_ID) else {
            continue;
        };

        let next_style = current_style(&app);
        let now = Local::now();
        let today = now.day();

        match next_style {
            TrayStyle::Full => {
                frame = (frame + 1) % CAT_FRAMES.len();
                if let Ok(icon) = cat_icon(frame) {
                    let _ = tray.set_icon(Some(icon));
                }

                let title = full_title(&now);
                if last_title.as_deref() != Some(title.as_str())
                    && tray.set_title(Some(&title)).is_ok()
                {
                    last_title = Some(title);
                }
                last_day = today;
            }
            TrayStyle::Compact => {
                if style != TrayStyle::Compact {
                    let _ = tray.set_title(None::<String>);
                    last_title = None;
                }
                if style != TrayStyle::Compact || last_day != today {
                    if let Ok(icon) = date_icon(today) {
                        let _ = tray.set_icon_templated(Some(icon));
                    }
                }
                last_day = today;
            }
        }

        style = next_style;
    }
}

pub(crate) fn create(app: &AppHandle) -> tauri::Result<()> {
    let settings = crate::current_settings(app);
    build_tray(app, settings.clone())?;

    let thread_app = app.clone();
    thread::Builder::new()
        .name("tray-clock".to_string())
        .spawn(move || run_clock(thread_app))?;

    Ok(())
}
