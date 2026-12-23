//! Desktop system tray icon with play/pause state badge overlay (ported from ytm-rs #1235).

#[cfg(desktop)]
mod imp {
    use std::sync::{Mutex, OnceLock};

    use tauri::image::Image;
    use tauri::menu::{MenuBuilder, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
    use tauri::{AppHandle, Manager};

    use crate::AppState;

    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    struct TrayNow {
        song: Option<String>,
        playing: bool,
    }

    struct TrayHandle {
        icon: TrayIcon,
        base_rgba: Vec<u8>,
        width: u32,
        height: u32,
        play_pause: MenuItem<tauri::Wry>,
        title: MenuItem<tauri::Wry>,
        last: Mutex<TrayNow>,
    }

    static TRAY: OnceLock<TrayHandle> = OnceLock::new();

    pub fn setup(app: &AppHandle) -> tauri::Result<()> {
        let Some(default_icon) = app.default_window_icon() else {
            return Ok(());
        };
        let width = default_icon.width();
        let height = default_icon.height();
        let base_rgba = default_icon.rgba().to_vec();

        let title = MenuItem::with_id(app, "tray_title", "Spotibai", false, None::<&str>)?;
        let play_pause = MenuItem::with_id(app, "tray_play_pause", "Play", true, None::<&str>)?;
        let prev = MenuItem::with_id(app, "tray_prev", "Previous", true, None::<&str>)?;
        let next = MenuItem::with_id(app, "tray_next", "Next", true, None::<&str>)?;
        let show = MenuItem::with_id(app, "tray_show", "Show Spotibai", true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "tray_quit", "Quit", true, None::<&str>)?;

        let menu = MenuBuilder::new(app)
            .item(&title)
            .separator()
            .item(&play_pause)
            .item(&prev)
            .item(&next)
            .separator()
            .item(&show)
            .item(&quit)
            .build()?;

        let icon = TrayIconBuilder::with_id("spotibai-tray")
            .icon(Image::new_owned(base_rgba.clone(), width, height))
            .tooltip("Spotibai")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, event| match event.id().as_ref() {
                "tray_play_pause" => {
                    let ctrl = app.state::<AppState>().playback.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = ctrl.toggle_play().await;
                    });
                }
                "tray_prev" => {
                    let ctrl = app.state::<AppState>().playback.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = ctrl.skip_previous().await;
                    });
                }
                "tray_next" => {
                    let ctrl = app.state::<AppState>().playback.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = ctrl.skip_next().await;
                    });
                }
                "tray_show" => show_main_window(app),
                "tray_quit" => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    show_main_window(tray.app_handle());
                }
            })
            .build(app)?;

        let _ = TRAY.set(TrayHandle {
            icon,
            base_rgba,
            width,
            height,
            play_pause,
            title,
            last: Mutex::new(TrayNow::default()),
        });
        Ok(())
    }

    pub fn update_state(song: Option<String>, playing: bool) {
        let Some(handle) = TRAY.get() else {
            return;
        };
        let next = TrayNow { song, playing };
        {
            let mut last = handle.last.lock().unwrap();
            if *last == next {
                return;
            }
            *last = next.clone();
        }
        let rgba = if next.song.is_some() {
            super::draw_state_badge(&handle.base_rgba, handle.width, handle.height, next.playing)
        } else {
            handle.base_rgba.clone()
        };
        let _ = handle
            .icon
            .set_icon(Some(Image::new_owned(rgba, handle.width, handle.height)));
        let label = next.song.as_deref().unwrap_or("Spotibai");
        let _ = handle.title.set_text(label);
        let _ = handle
            .play_pause
            .set_text(if next.playing { "Pause" } else { "Play" });
        let tip = next
            .song
            .as_deref()
            .map(|s| format!("Spotibai — {s}"))
            .unwrap_or_else(|| "Spotibai".to_string());
        let _ = handle.icon.set_tooltip(Some(tip));
    }

    fn show_main_window(app: &AppHandle) {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.unminimize();
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

#[cfg(desktop)]
pub use imp::{setup, update_state};

#[cfg(not(desktop))]
pub fn setup(_app: &tauri::AppHandle) -> tauri::Result<()> {
    Ok(())
}

#[cfg(not(desktop))]
pub fn update_state(_song: Option<String>, _playing: bool) {}

/// Overlay an opaque play or pause circle badge on an RGBA icon buffer.
/// Keeps both glyphs inside the dark disc so a dark ring always frames them.
#[cfg_attr(not(desktop), allow(dead_code))]
pub(crate) fn draw_state_badge(base: &[u8], width: u32, height: u32, playing: bool) -> Vec<u8> {
    let mut out = base.to_vec();
    let side = width.min(height);
    if side < 8 || out.len() != (width as usize) * (height as usize) * 4 {
        return out;
    }
    let cx = width as f32 * 0.76;
    let cy = height as f32 * 0.76;
    let radius = side as f32 * 0.235;
    let blend = |buf: &mut [u8], x: u32, y: u32, src: [u8; 4]| {
        let idx = ((y * width + x) as usize) * 4;
        let sa = src[3] as f32 / 255.0;
        let da = buf[idx + 3] as f32 / 255.0;
        let out_a = sa + da * (1.0 - sa);
        if out_a == 0.0 {
            buf[idx..idx + 4].copy_from_slice(&[0, 0, 0, 0]);
            return;
        }
        for i in 0..3 {
            buf[idx + i] =
                (((src[i] as f32 * sa) + (buf[idx + i] as f32 * da * (1.0 - sa))) / out_a).round()
                    as u8;
        }
        buf[idx + 3] = (out_a * 255.0).round() as u8;
    };
    for y in 0..height {
        for x in 0..width {
            let dx = x as f32 + 0.5 - cx;
            let dy = y as f32 + 0.5 - cy;
            if dx * dx + dy * dy <= radius * radius {
                blend(&mut out, x, y, [20, 20, 20, 235]);
            }
        }
    }
    let half_h = side as f32 * 0.14;
    let top = (cy - half_h).round().max(0.0) as u32;
    let bottom = (cy + half_h).round().min(height as f32) as u32;
    if playing {
        let bar = (side as f32 * 0.09).round().max(1.0) as u32;
        let gap = (side as f32 * 0.105).round().max(1.0) as u32;
        let left = (cx - (2 * bar + gap) as f32 / 2.0).round().max(0.0) as u32;
        for bar_left in [left, left + bar + gap] {
            for y in top..bottom {
                for x in bar_left..(bar_left + bar).min(width) {
                    blend(&mut out, x, y, [255, 255, 255, 255]);
                }
            }
        }
    } else {
        let left = (cx - side as f32 * 0.09).round().max(0.0) as u32;
        let length = side as f32 * 0.27;
        let mid = (top + bottom) as f32 / 2.0;
        let half = (bottom - top) as f32 / 2.0;
        for y in top..bottom {
            let fy = (y as f32 + 0.5 - mid).abs();
            let to = left + (length * (1.0 - fy / half)).round() as u32;
            for x in left..to.min(width) {
                blend(&mut out, x, y, [255, 255, 255, 255]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::draw_state_badge;

    #[test]
    fn badge_glyph_stays_inside_disc_at_common_sizes() {
        for side in [16u32, 24, 32] {
            let base = vec![0u8; (side * side * 4) as usize];
            let cx = side as f32 * 0.76;
            let cy = side as f32 * 0.76;
            let r = side as f32 * 0.235;
            for playing in [false, true] {
                let img = draw_state_badge(&base, side, side, playing);
                for y in 0..side {
                    for x in 0..side {
                        let idx = ((y * side + x) as usize) * 4;
                        if img[idx + 3] > 0 {
                            let dx = x as f32 + 0.5 - cx;
                            let dy = y as f32 + 0.5 - cy;
                            assert!(
                                dx * dx + dy * dy <= r * r + 0.01,
                                "pixel ({x},{y}) escaped badge disc at {side}px (playing={playing})"
                            );
                        }
                    }
                }
            }
        }
    }
}
