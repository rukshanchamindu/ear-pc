use std::sync::{Arc, Mutex};

use crossbeam_channel::Receiver;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    Quit,
}

/// Ask the OS to trim idle working-set pages immediately (e.g. when minimized to tray/taskbar).
pub fn trim_memory() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        unsafe {
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

pub struct TrayHandle {
    evt_rx: Receiver<TrayEvent>,
    last_tooltip: Mutex<String>,
    #[cfg(windows)]
    hwnd: Arc<std::sync::atomic::AtomicIsize>,
    #[cfg(windows)]
    pending_tooltip: Arc<Mutex<Option<String>>>,
    #[cfg(windows)]
    pending_notification: Arc<Mutex<Option<(String, String)>>>,
    #[cfg(windows)]
    egui_ctx: Arc<Mutex<Option<egui::Context>>>,
}

impl TrayHandle {
    pub fn spawn() -> Self {
        #[cfg(windows)]
        {
            win32::spawn_tray()
        }
        #[cfg(not(windows))]
        {
            let (_tx, evt_rx) = crossbeam_channel::unbounded();
            Self {
                evt_rx,
                last_tooltip: Mutex::new(String::new()),
            }
        }
    }

    pub fn set_egui_ctx(&self, ctx: egui::Context) {
        #[cfg(windows)]
        if let Ok(mut slot) = self.egui_ctx.lock() {
            *slot = Some(ctx);
        }
        #[cfg(not(windows))]
        let _ = ctx;
    }

    pub fn update_tooltip(&self, text: String) {
        if let Ok(mut last) = self.last_tooltip.lock() {
            if *last == text {
                return;
            }
            *last = text.clone();
        }
        #[cfg(windows)]
        win32::post_tooltip_update(&self.hwnd, &self.pending_tooltip, text);
    }

    pub fn show_notification(&self, title: String, body: String) {
        #[cfg(windows)]
        win32::post_notification(&self.hwnd, &self.pending_notification, title, body);
        #[cfg(not(windows))]
        let _ = (title, body);
    }

    pub fn try_recv(&self) -> Option<TrayEvent> {
        self.evt_rx.try_recv().ok()
    }

    pub fn receiver(&self) -> &Receiver<TrayEvent> {
        &self.evt_rx
    }
}

#[cfg(windows)]
impl Drop for TrayHandle {
    fn drop(&mut self) {
        win32::request_close(&self.hwnd);
    }
}

#[cfg(windows)]
mod win32 {
    use std::mem::size_of;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;

    use crossbeam_channel::{unbounded, Sender};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HBITMAP,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_WARNING, NIM_ADD,
        NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, FindWindowW, GetCursorPos,
        GetMessageW, GetWindowLongPtrW, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassW,
        SetForegroundWindow, SetWindowLongPtrW, ShowWindow, TrackPopupMenu, TranslateMessage,
        CW_USEDEFAULT, GWLP_USERDATA, HICON, ICONINFO, IDI_APPLICATION, MF_SEPARATOR, MF_STRING,
        MSG, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WM_APP, WM_CLOSE,
        WM_CONTEXTMENU, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NULL, WM_RBUTTONUP,
        WNDCLASSW, WS_OVERLAPPED,
    };

    use super::{TrayEvent, TrayHandle};

    const TRAY_UID: u32 = 1;
    const WM_TRAY_CALLBACK: u32 = WM_APP + 10;
    const WM_UPDATE_TOOLTIP: u32 = WM_APP + 11;
    const WM_QUIT_TRAY: u32 = WM_APP + 12;
    const WM_SHOW_NOTIFY: u32 = WM_APP + 13;

    const MENU_OPEN_ID: u32 = 1001;
    const MENU_QUIT_ID: u32 = 1002;

    struct TrayContext {
        evt_tx: Sender<TrayEvent>,
        pending_tooltip: Arc<Mutex<Option<String>>>,
        pending_notification: Arc<Mutex<Option<(String, String)>>>,
        egui_ctx: Arc<Mutex<Option<egui::Context>>>,
        icon: HICON,
        owns_icon: bool,
    }

    pub fn spawn_tray() -> TrayHandle {
        let (evt_tx, evt_rx) = unbounded::<TrayEvent>();
        let hwnd_atomic = Arc::new(AtomicIsize::new(0));
        let pending_tooltip = Arc::new(Mutex::new(Some("ear (pc)\nDisconnected".to_string())));
        let pending_notification = Arc::new(Mutex::new(None));
        let egui_ctx = Arc::new(Mutex::new(None));

        let hwnd_thread = hwnd_atomic.clone();
        let pending_thread = pending_tooltip.clone();
        let notif_thread = pending_notification.clone();
        let ctx_thread = egui_ctx.clone();
        let _ = thread::Builder::new()
            .name("ear-tray".to_string())
            .spawn(move || tray_thread(evt_tx, hwnd_thread, pending_thread, notif_thread, ctx_thread));

        TrayHandle {
            evt_rx,
            last_tooltip: Mutex::new(String::new()),
            hwnd: hwnd_atomic,
            pending_tooltip,
            pending_notification,
            egui_ctx,
        }
    }

    pub fn post_notification(
        hwnd_atomic: &Arc<AtomicIsize>,
        pending_notification: &Arc<Mutex<Option<(String, String)>>>,
        title: String,
        body: String,
    ) {
        if let Ok(mut slot) = pending_notification.lock() {
            *slot = Some((title, body));
        }
        let raw = hwnd_atomic.load(Ordering::Acquire);
        if raw != 0 {
            let hwnd = HWND(raw as *mut core::ffi::c_void);
            unsafe {
                let _ = PostMessageW(hwnd, WM_SHOW_NOTIFY, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn post_tooltip_update(
        hwnd_atomic: &Arc<AtomicIsize>,
        pending_tooltip: &Arc<Mutex<Option<String>>>,
        text: String,
    ) {
        if let Ok(mut slot) = pending_tooltip.lock() {
            *slot = Some(text);
        }
        let raw = hwnd_atomic.load(Ordering::Acquire);
        if raw != 0 {
            let hwnd = HWND(raw as *mut core::ffi::c_void);
            unsafe {
                let _ = PostMessageW(hwnd, WM_UPDATE_TOOLTIP, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn request_close(hwnd_atomic: &Arc<AtomicIsize>) {
        let raw = hwnd_atomic.load(Ordering::Acquire);
        if raw != 0 {
            let hwnd = HWND(raw as *mut core::ffi::c_void);
            unsafe {
                let _ = PostMessageW(hwnd, WM_QUIT_TRAY, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn tray_thread(
        evt_tx: Sender<TrayEvent>,
        hwnd_atomic: Arc<AtomicIsize>,
        pending_tooltip: Arc<Mutex<Option<String>>>,
        pending_notification: Arc<Mutex<Option<(String, String)>>>,
        egui_ctx: Arc<Mutex<Option<egui::Context>>>,
    ) {
        unsafe {
            let hmodule = match GetModuleHandleW(None) {
                Ok(m) => m,
                Err(_) => return,
            };
            let hinstance = HINSTANCE(hmodule.0);
            let class_name = w!("EarPcTrayWindowClass");

            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinstance,
                lpszClassName: class_name,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let hwnd = match CreateWindowExW(
                Default::default(),
                class_name,
                w!("ear (pc) tray"),
                WS_OVERLAPPED,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                None,
                None,
                hinstance,
                None,
            ) {
                Ok(h) => h,
                Err(_) => return,
            };

            let (icon, owns_icon) = create_nothing_tray_icon().unwrap_or_else(|| {
                let fallback = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
                (fallback, false)
            });

            let ctx = Box::new(TrayContext {
                evt_tx,
                pending_tooltip: pending_tooltip.clone(),
                pending_notification,
                egui_ctx,
                icon,
                owns_icon,
            });
            let ctx_ptr = Box::into_raw(ctx);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, ctx_ptr as isize);

            let initial_tip = pending_tooltip
                .lock()
                .ok()
                .and_then(|mut s| s.take())
                .unwrap_or_else(|| "ear (pc)\nDisconnected".to_string());

            let nid = build_notify_icon_data(hwnd, icon, &initial_tip);
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            hwnd_atomic.store(hwnd.0 as isize, Ordering::Release);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            hwnd_atomic.store(0, Ordering::Release);

            let mut del_nid = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: TRAY_UID,
                ..Default::default()
            };
            let _ = Shell_NotifyIconW(NIM_DELETE, &mut del_nid);

            let recovered = Box::from_raw(ctx_ptr);
            if recovered.owns_icon && !recovered.icon.0.is_null() {
                let _ = DestroyIcon(recovered.icon);
            }
            drop(recovered);
        }
    }

    fn write_utf16_buf(dst: &mut [u16], text: &str) {
        let max_chars = dst.len().saturating_sub(1);
        for (i, unit) in text.encode_utf16().take(max_chars).enumerate() {
            dst[i] = unit;
        }
    }

    fn build_notify_icon_data(hwnd: HWND, icon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
        let mut tip = [0u16; 128];
        for (i, unit) in tooltip.encode_utf16().take(127).enumerate() {
            tip[i] = unit;
        }
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_UID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: icon,
            szTip: tip,
            ..Default::default()
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ctx_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayContext;

        match msg {
            WM_TRAY_CALLBACK => {
                if !ctx_ptr.is_null() {
                    let ctx = &*ctx_ptr;
                    let mouse_msg = (lparam.0 & 0xFFFF) as u32;
                    match mouse_msg {
                        WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                            emit_show(ctx);
                        }
                        WM_RBUTTONUP | WM_CONTEXTMENU => {
                            show_context_menu(hwnd, ctx);
                        }
                        _ => {}
                    }
                }
                LRESULT(0)
            }
            WM_UPDATE_TOOLTIP => {
                if !ctx_ptr.is_null() {
                    let ctx = &*ctx_ptr;
                    let next_tip = ctx.pending_tooltip.lock().ok().and_then(|mut s| s.take());
                    if let Some(tip) = next_tip {
                        let nid = build_notify_icon_data(hwnd, ctx.icon, &tip);
                        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                    }
                }
                LRESULT(0)
            }
            WM_SHOW_NOTIFY => {
                if !ctx_ptr.is_null() {
                    let ctx = &*ctx_ptr;
                    let next = ctx.pending_notification.lock().ok().and_then(|mut s| s.take());
                    if let Some((title, body)) = next {
                        let mut nid = NOTIFYICONDATAW {
                            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                            hWnd: hwnd,
                            uID: TRAY_UID,
                            uFlags: NIF_INFO,
                            dwInfoFlags: NIIF_WARNING,
                            ..Default::default()
                        };
                        write_utf16_buf(&mut nid.szInfoTitle, &title);
                        write_utf16_buf(&mut nid.szInfo, &body);
                        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
                    }
                }
                LRESULT(0)
            }
            WM_QUIT_TRAY => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn emit_show(ctx: &TrayContext) {
        if let Ok(main_hwnd) = FindWindowW(None, w!("ear (pc)")) {
            if !main_hwnd.0.is_null() {
                let _ = ShowWindow(main_hwnd, SW_SHOW);
                let _ = ShowWindow(main_hwnd, SW_RESTORE);
                let _ = SetForegroundWindow(main_hwnd);
            }
        }
        let _ = ctx.evt_tx.send(TrayEvent::Show);
        if let Ok(slot) = ctx.egui_ctx.lock() {
            if let Some(egui_ctx) = slot.as_ref() {
                egui_ctx.request_repaint();
            }
        }
    }

    unsafe fn emit_quit(ctx: &TrayContext) {
        let _ = ctx.evt_tx.send(TrayEvent::Quit);
        if let Ok(slot) = ctx.egui_ctx.lock() {
            if let Some(egui_ctx) = slot.as_ref() {
                egui_ctx.request_repaint();
            }
        }
        if let Ok(main_hwnd) = FindWindowW(None, w!("ear (pc)")) {
            if !main_hwnd.0.is_null() {
                let _ = PostMessageW(main_hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    unsafe fn show_context_menu(hwnd: HWND, ctx: &TrayContext) {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN_ID as usize, w!("Open ear (pc)"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT_ID as usize, w!("Quit"));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);

        let cmd = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);

        match cmd.0 as u32 {
            MENU_OPEN_ID => {
                emit_show(ctx);
            }
            MENU_QUIT_ID => {
                emit_quit(ctx);
            }
            _ => {}
        }
    }

    /// Generates a crisp 32x32 matte-black badge icon with a white ring and Nothing-red center dot.
    unsafe fn create_nothing_tray_icon() -> Option<(HICON, bool)> {
        let size = 32i32;
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            bmiColors: [Default::default(); 1],
        };

        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color_bmp: HBITMAP = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            .ok()?;
        if bits.is_null() {
            let _ = DeleteObject(color_bmp);
            return None;
        }

        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        let center = (size as f32 - 1.0) * 0.5;

        for y in 0..size {
            for x in 0..size {
                let dx = x as f32 - center;
                let dy = y as f32 - center;
                let dist = (dx * dx + dy * dy).sqrt();
                let argb: u32 = if dist <= 5.2 {
                    // Nothing red center dot (#E82525)
                    0xFFE8_2525
                } else if dist >= 11.2 && dist <= 13.0 {
                    // Crisp subtle white ring
                    0xFFF0_F0F2
                } else if dist <= 15.0 {
                    // Matte black background circle (#111113)
                    0xFF11_1113
                } else {
                    // Transparent outside
                    0x0000_0000
                };
                pixels[(y * size + x) as usize] = argb;
            }
        }

        // Monochrome mask (all 0s -> use alpha channel in 32-bit DIB)
        let mask_bytes = vec![0u8; ((size / 8) * size) as usize];
        let mask_bmp: HBITMAP = CreateBitmap(size, size, 1, 1, Some(mask_bytes.as_ptr() as _));

        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&info).ok();

        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);

        icon.map(|h| (h, true))
    }
}
