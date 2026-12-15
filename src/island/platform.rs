//! 灵动岛窗口的 Win32 平台适配：查找窗口、读取工作区、处理无边框窗口外观。

use std::ffi::c_void;
use std::mem::size_of;

use eframe::egui::{Pos2, Rect, Vec2};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMNCRP_DISABLED, DWMWA_NCRENDERING_POLICY,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 按标题查找窗口；视口窗口由 eframe 创建，需要拿到原生句柄后才能读取显示器信息。
pub fn find_window(title: &str) -> Option<isize> {
    let name = wide(title);
    // SAFETY: `name` 以 NUL 结尾且在调用期间保持存活，符合 Win32 对宽字符指针的要求。
    let found = unsafe { FindWindowW(PCWSTR::null(), PCWSTR::from_raw(name.as_ptr())) };
    match found {
        Ok(hwnd) if !hwnd.0.is_null() => Some(hwnd.0 as isize),
        _ => None,
    }
}

/// 主窗口所在显示器的工作区（已扣除任务栏），从物理像素换算为逻辑点。
pub fn work_area(root: Option<isize>, fallback: Vec2) -> Rect {
    let Some(raw) = root else {
        return Rect::from_min_size(Pos2::ZERO, fallback);
    };
    let hwnd = HWND(raw as *mut c_void);
    // SAFETY: 句柄来自正在运行的 eframe 窗口；MONITORINFO 按 Win32 要求初始化 cbSize。
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.0.is_null() {
            return Rect::from_min_size(Pos2::ZERO, fallback);
        }
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Rect::from_min_size(Pos2::ZERO, fallback);
        }
        let dpi = GetDpiForWindow(hwnd);
        let scale = if dpi == 0 { 96.0 } else { dpi as f32 / 96.0 };
        let work = info.rcWork;
        Rect::from_min_max(
            Pos2::new(work.left as f32 / scale, work.top as f32 / scale),
            Pos2::new(work.right as f32 / scale, work.bottom as f32 / scale),
        )
    }
}

/// 去掉无边框窗口在 Win10/11 上残留的系统阴影与边框痕迹；失败时静默忽略。
pub fn prepare_window(hwnd: isize) {
    let policy = DWMNCRP_DISABLED.0 as i32;
    // SAFETY: `policy` 是栈上的 i32，长度与传入的字节数一致，调用返回后即失效。
    unsafe {
        let _ = DwmSetWindowAttribute(
            HWND(hwnd as *mut c_void),
            DWMWA_NCRENDERING_POLICY,
            &policy as *const i32 as *const c_void,
            size_of::<i32>() as u32,
        );
    }
}
