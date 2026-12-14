//! Tray icon in the colour of the worst drive status, with a small menu.

use crate::{strings, AppState};
use dirtydisk_core::model::Health;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const TRAY_ID: &str = "main";

fn icon(h: Health) -> Image<'static> {
    let bytes: &'static [u8] = match h {
        Health::Good => include_bytes!("../icons/tray/good.png"),
        Health::Caution => include_bytes!("../icons/tray/caution.png"),
        Health::Bad => include_bytes!("../icons/tray/bad.png"),
        Health::Unknown => include_bytes!("../icons/tray/unknown.png"),
    };
    Image::from_bytes(bytes).expect("tray icon is a valid PNG")
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let open = MenuItem::with_id(
        app,
        "open",
        strings::get(app, "tray.open"),
        true,
        None::<&str>,
    )?;
    let rescan = MenuItem::with_id(
        app,
        "rescan",
        strings::get(app, "tray.rescan"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(
        app,
        "quit",
        strings::get(app, "tray.quit"),
        true,
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;
    Menu::with_items(app, &[&open, &rescan, &sep, &quit])
}

pub fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<TrayIcon> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon(Health::Unknown))
        .tooltip("DirtyDisk")
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "rescan" => crate::monitor::trigger(app),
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
                show_window(tray.app_handle());
            }
        })
        .build(app)
}

/// Sets icon and tooltip for the worst status.
pub fn update(app: &AppHandle, worst: Health) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let state = app.state::<AppState>();
    if let Ok(mut w) = state.tray_health.lock() {
        *w = worst;
    }
    let _ = tray.set_icon(Some(icon(worst)));
    let status = strings::get(app, &format!("status.{}", worst.key()));
    let tip = strings::format(&strings::get(app, "tray.tooltip"), &[("status", status)]);
    let _ = tray.set_tooltip(Some(tip));
}

/// Rebuilds the menu and tooltip after the language changed.
pub fn relabel(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Ok(m) = menu(app) {
        let _ = tray.set_menu(Some(m));
    }
    let worst = app
        .state::<AppState>()
        .tray_health
        .lock()
        .map(|h| *h)
        .unwrap_or(Health::Unknown);
    update(app, worst);
}
