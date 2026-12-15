#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod config;
mod crypto;
mod http;
mod island;
mod tray;
mod ui;
mod usage;

use std::ffi::c_void;
use std::mem::size_of;

use eframe::egui::{Pos2, ViewportBuilder};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
    DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONULL,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, MessageBoxW, SetForegroundWindow, ShowWindow, MB_ICONERROR, SW_RESTORE,
};

use crate::app::App;

const WINDOW_TITLE: &str = app::APP_TITLE;
const MUTEX_NAME: &str = "Local\\OpenCodeGoMonitor";
const APP_ID: &str = "OpenCodeGoMonitor";

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    let mutex_wide = wide(MUTEX_NAME);
    let mutex = unsafe { CreateMutexW(None, true, PCWSTR::from_raw(mutex_wide.as_ptr())) }.ok();
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // 单实例：既有的 eframe 窗口按标题定位并唤醒，随后第二个进程退出，
        // 避免两个进程同时写同一份配置。
        unsafe {
            let title = wide(WINDOW_TITLE);
            if let Ok(existing) = FindWindowW(PCWSTR::null(), PCWSTR::from_raw(title.as_ptr())) {
                if !existing.0.is_null() {
                    let _ = ShowWindow(existing, SW_RESTORE);
                    let _ = SetForegroundWindow(existing);
                }
            }
        }
        return;
    }

    let (startup_config, startup_warning) = config::load();
    let position = initial_position(&startup_config);
    let (width, height) = restored_window_size(&startup_config);
    let mut viewport = ViewportBuilder::default()
        .with_title(WINDOW_TITLE)
        .with_inner_size([width, height])
        .with_min_inner_size([app::LOGICAL_WIDTH, app::LOGICAL_HEIGHT])
        .with_resizable(true)
        .with_maximize_button(true);
    if let Some(position) = position {
        viewport = viewport.with_position(position);
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        centered: position.is_none(),
        ..Default::default()
    };

    let mut startup = Some((startup_config, startup_warning));
    let result = eframe::run_native(
        APP_ID,
        options,
        Box::new(move |cc| {
            ui::apply_theme(&cc.egui_ctx);
            let (config, warning) = startup.take().expect("app creator runs once");
            let mut app = App::new(cc.egui_ctx.clone(), config, warning);
            app.begin();
            Ok(Box::new(app) as Box<dyn eframe::App>)
        }),
    );

    if let Err(error) = result {
        message_box(&format!("程序启动失败：{error}"));
    }
    let _keep_mutex = mutex;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 配置中保存的逻辑尺寸，缺失或过小时回退到设计基准 760x600。
pub fn restored_window_size(config: &config::Config) -> (f32, f32) {
    let width = config
        .window_w
        .filter(|width| *width > 0)
        .map_or(app::LOGICAL_WIDTH, |width| width as f32)
        .max(app::LOGICAL_WIDTH);
    let height = config
        .window_h
        .filter(|height| *height > 0)
        .map_or(app::LOGICAL_HEIGHT, |height| height as f32)
        .max(app::LOGICAL_HEIGHT);
    (width, height)
}

/// 配置中的位置是逻辑点；只有换算成物理像素后与某显示器工作区相交
/// 至少 80x40 才恢复，否则交给 eframe 居中。
fn initial_position(config: &config::Config) -> Option<Pos2> {
    let (x, y) = (config.window_x?, config.window_y?);
    let (width, height) = restored_window_size(config);
    visible_position(x, y, width, height)
}

/// 校验保存的位置是否仍与某显示器工作区相交至少 80x40；主窗口使用。返回值是逻辑点坐标。
pub fn visible_position(x: i32, y: i32, width: f32, height: f32) -> Option<Pos2> {
    let scale = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let candidate = RECT {
        left: x,
        top: y,
        right: x + (width * scale).round() as i32,
        bottom: y + (height * scale).round() as i32,
    };
    unsafe {
        let monitor = MonitorFromRect(&candidate, MONITOR_DEFAULTTONULL);
        if monitor.0.is_null() {
            return None;
        }
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return None;
        }
        let work = info.rcWork;
        let overlap_w = (candidate.right.min(work.right) - candidate.left.max(work.left)).max(0);
        let overlap_h = (candidate.bottom.min(work.bottom) - candidate.top.max(work.top)).max(0);
        if overlap_w < 80 || overlap_h < 40 {
            return None;
        }
    }
    Some(Pos2::new(x as f32 / scale, y as f32 / scale))
}

/// 深色标题栏；Win10 2004+ 起支持 immersive dark mode，失败忽略。
pub fn apply_dark_title_bar(hwnd: HWND) {
    let enabled: i32 = 1;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &enabled as *const i32 as *const c_void,
            size_of::<i32>() as u32,
        );
        set_dwm_color(hwnd, DWMWA_CAPTION_COLOR, rgb(0x0D, 0x11, 0x17));
        set_dwm_color(hwnd, DWMWA_TEXT_COLOR, rgb(0xE6, 0xED, 0xF3));
        set_dwm_color(hwnd, DWMWA_BORDER_COLOR, rgb(0x21, 0x26, 0x2D));
    }
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

fn set_dwm_color(
    hwnd: HWND,
    attribute: windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE,
    color: COLORREF,
) {
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            attribute,
            &color.0 as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        );
    }
}

fn message_box(text: &str) {
    let text = wide(text);
    let caption = wide(WINDOW_TITLE);
    unsafe {
        let _ = MessageBoxW(
            None,
            PCWSTR::from_raw(text.as_ptr()),
            PCWSTR::from_raw(caption.as_ptr()),
            MB_ICONERROR,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restored_window_size_falls_back_and_clamps() {
        let mut config = config::Config::default();
        assert_eq!(
            restored_window_size(&config),
            (app::LOGICAL_WIDTH, app::LOGICAL_HEIGHT)
        );

        config.window_w = Some(1200);
        config.window_h = Some(800);
        assert_eq!(restored_window_size(&config), (1200.0, 800.0));

        config.window_w = Some(10);
        config.window_h = Some(-5);
        assert_eq!(
            restored_window_size(&config),
            (app::LOGICAL_WIDTH, app::LOGICAL_HEIGHT)
        );
    }
}
