use crate::actions;
use crate::config::{AppConfig, Personality, ProviderKind};
use crate::lore::LoreStore;
use crate::providers::{self, AskRequest};
use crate::screen;
use crate::speech;
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::thread;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, EndPaint, FillRect,
    FrameRect, GetStockObject, InvalidateRect, LineTo, MoveToEx, Rectangle, SelectObject,
    SetBkColor, SetBkMode, SetTextColor, HOLLOW_BRUSH, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_SHIFT,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowTextW,
    LoadCursorW, LoadIconW, MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassW,
    SendMessageW, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos,
    SetWindowTextW, ShowWindow, TrackPopupMenu, TranslateMessage, BM_GETCHECK, BM_SETCHECK,
    CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CBN_SELCHANGE,
    CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE,
    ES_READONLY, HWND_TOPMOST, IDC_ARROW, IDC_CROSS, IDI_APPLICATION, IDYES, LWA_ALPHA, MB_ICONINFORMATION,
    MB_ICONQUESTION, MB_OK, MB_TOPMOST, MB_YESNO, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, MSG, SM_CXSCREEN, SM_CYSCREEN, SW_HIDE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    WM_APP, WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_HOTKEY, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP,
    WM_TIMER, WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const WM_TRAY: u32 = WM_APP + 1;
const WM_AI_REPLY: u32 = WM_APP + 2;
const WM_PROACTIVE_CHECK: u32 = WM_APP + 3;
const BST_CHECKED: usize = 1;
const BST_UNCHECKED: usize = 0;

const HOTKEY_ASK: i32 = 1;
const HOTKEY_GLOW: i32 = 2;
const HOTKEY_CROP: i32 = 3;
const HOTKEY_INCOGNITO: i32 = 4;

const TIMER_GLOW_HIDE: usize = 100;
const TIMER_PROACTIVE: usize = 101;

const ID_TRAY_ASK: usize = 1001;
const ID_TRAY_CROP: usize = 1002;
const ID_TRAY_GLOW: usize = 1003;
const ID_TRAY_PROACTIVE: usize = 1004;
const ID_TRAY_INCOGNITO: usize = 1005;
const ID_TRAY_SETTINGS: usize = 1006;
const ID_TRAY_LORE: usize = 1007;
const ID_TRAY_EXIT: usize = 1008;

const ID_ASK_PROVIDER: usize = 2001;
const ID_ASK_PERSONALITY: usize = 2002;
const ID_ASK_INPUT: usize = 2003;
const ID_ASK_SEND: usize = 2004;
const ID_ASK_CROP: usize = 2005;
const ID_ASK_INCOGNITO: usize = 2006;
const ID_ASK_REPLY: usize = 2007;
const ID_ASK_STATUS: usize = 2008;
const ID_ASK_HIDE: usize = 2009;
const ID_ASK_SETTINGS: usize = 2010;

const ID_SET_PROVIDER: usize = 3001;
const ID_SET_PERSONALITY: usize = 3002;
const ID_SET_CMD: usize = 3003;
const ID_SET_ARGS: usize = 3004;
const ID_SET_ENDPOINT: usize = 3005;
const ID_SET_MODEL: usize = 3006;
const ID_SET_KEY: usize = 3007;
const ID_SET_SPEAK: usize = 3008;
const ID_SET_SCREEN: usize = 3009;
const ID_SET_PROACTIVE: usize = 3010;
const ID_SET_SAVE: usize = 3011;

const ID_LORE_TEXT: usize = 4001;
const ID_LORE_CLEAR: usize = 4002;
const ID_LORE_CLOSE: usize = 4003;

const CLR_BG: COLORREF = 0x00181410; // deep dark blue-slate
const CLR_SURFACE: COLORREF = 0x0026201B;
const CLR_ICE: COLORREF = 0x00FFDF68; // ice-blue (BGR)
const CLR_TEXT: COLORREF = 0x00F5F0EB;
const CLR_MUTED: COLORREF = 0x00B8A89A;

struct PendingReply {
    prompt: String,
    context: String,
    result: Result<String, String>,
}

struct AppState {
    config: AppConfig,
    lore: LoreStore,
    main_hwnd: HWND,
    glow_hwnd: HWND,
    ask_hwnd: HWND,
    crop_hwnd: HWND,
    settings_hwnd: HWND,
    lore_hwnd: HWND,
    // ask controls
    ask_provider: HWND,
    ask_personality: HWND,
    ask_input: HWND,
    ask_reply: HWND,
    ask_status: HWND,
    // settings controls
    set_provider: HWND,
    set_personality: HWND,
    set_cmd: HWND,
    set_args: HWND,
    set_endpoint: HWND,
    set_model: HWND,
    set_key: HWND,
    set_speak: HWND,
    set_screen: HWND,
    set_proactive: HWND,
    set_editing_provider: ProviderKind,
    // lore controls
    lore_text: HWND,
    // runtime
    busy: bool,
    pending_reply: Option<PendingReply>,
    last_crop_path: Option<String>,
    last_crop_b64: Option<String>,
    // crop drag
    dragging: bool,
    drag_start: POINT,
    drag_end: POINT,
    // GDI
    bg_brush: windows_sys::Win32::Graphics::Gdi::HBRUSH,
    surface_brush: windows_sys::Win32::Graphics::Gdi::HBRUSH,
    font_ui: windows_sys::Win32::Graphics::Gdi::HFONT,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn get_hwnd_text(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let mut buf = [0u16; 2048];
    let len = unsafe { GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len.max(0) as usize])
}

fn set_hwnd_text(hwnd: HWND, text: &str) {
    if hwnd.is_null() {
        return;
    }
    let w = wide(text);
    unsafe {
        SetWindowTextW(hwnd, w.as_ptr());
    }
}

pub fn run() {
    unsafe {
        let hinst = GetModuleHandleW(null());

        let bg_brush = CreateSolidBrush(CLR_BG);
        let surface_brush = CreateSolidBrush(CLR_SURFACE);
        let font_name = wide("Segoe UI");
        let font_ui = CreateFontW(
            -14,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            font_name.as_ptr(),
        );

        let cls_main = wide("AyoRsMain");
        let cls_glow = wide("AyoRsGlow");
        let cls_ask = wide("AyoRsAsk");
        let cls_crop = wide("AyoRsCrop");
        let cls_set = wide("AyoRsSettings");
        let cls_lore = wide("AyoRsLore");

        register_class(hinst, &cls_main, Some(main_wnd_proc), null_mut());
        register_class(hinst, &cls_glow, Some(glow_wnd_proc), CreateSolidBrush(CLR_ICE));
        register_class(hinst, &cls_ask, Some(ask_wnd_proc), bg_brush);
        register_class(hinst, &cls_crop, Some(crop_wnd_proc), CreateSolidBrush(0x00000000));
        register_class(hinst, &cls_set, Some(settings_wnd_proc), bg_brush);
        register_class(hinst, &cls_lore, Some(lore_wnd_proc), bg_brush);

        let main_hwnd = CreateWindowExW(
            0,
            cls_main.as_ptr(),
            wide("AYO-RS").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );

        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);

        let glow_hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls_glow.as_ptr(),
            wide("AYO Glow").as_ptr(),
            WS_POPUP,
            0,
            0,
            sw,
            sh,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        SetLayeredWindowAttributes(glow_hwnd, 0, 175, LWA_ALPHA);

        let ask_w = 430;
        let ask_h = 370;
        let ask_hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            cls_ask.as_ptr(),
            wide("AYO-RS  •  Silent Ask").as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            sw - ask_w - 22,
            sh - ask_h - 62,
            ask_w,
            ask_h,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        SetLayeredWindowAttributes(ask_hwnd, 0, 242, LWA_ALPHA);

        let crop_hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls_crop.as_ptr(),
            wide("AYO Crop").as_ptr(),
            WS_POPUP,
            0,
            0,
            sw,
            sh,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        SetLayeredWindowAttributes(crop_hwnd, 0, 95, LWA_ALPHA);

        let config = AppConfig::load();
        let lore = LoreStore::load();

        STATE.with(|s| {
            *s.borrow_mut() = Some(AppState {
                config,
                lore,
                main_hwnd,
                glow_hwnd,
                ask_hwnd,
                crop_hwnd,
                settings_hwnd: null_mut(),
                lore_hwnd: null_mut(),
                ask_provider: null_mut(),
                ask_personality: null_mut(),
                ask_input: null_mut(),
                ask_reply: null_mut(),
                ask_status: null_mut(),
                set_provider: null_mut(),
                set_personality: null_mut(),
                set_cmd: null_mut(),
                set_args: null_mut(),
                set_endpoint: null_mut(),
                set_model: null_mut(),
                set_key: null_mut(),
                set_speak: null_mut(),
                set_screen: null_mut(),
                set_proactive: null_mut(),
                set_editing_provider: ProviderKind::ClaudeCode,
                lore_text: null_mut(),
                busy: false,
                pending_reply: None,
                last_crop_path: None,
                last_crop_b64: None,
                dragging: false,
                drag_start: POINT { x: 0, y: 0 },
                drag_end: POINT { x: 0, y: 0 },
                bg_brush,
                surface_brush,
                font_ui,
            });
        });

        build_ask_controls(hinst, ask_hwnd, font_ui);
        add_tray_icon(main_hwnd);

        RegisterHotKey(main_hwnd, HOTKEY_ASK, (MOD_ALT | MOD_SHIFT) as u32, b'S' as u32);
        RegisterHotKey(main_hwnd, HOTKEY_GLOW, (MOD_ALT | MOD_SHIFT) as u32, b'A' as u32);
        RegisterHotKey(main_hwnd, HOTKEY_CROP, (MOD_ALT | MOD_SHIFT) as u32, b'C' as u32);
        RegisterHotKey(main_hwnd, HOTKEY_INCOGNITO, (MOD_ALT | MOD_SHIFT) as u32, b'I' as u32);

        SetTimer(main_hwnd, TIMER_PROACTIVE, 300_000, None);

        flash_glow(1400);
        show_ask_window();

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn register_class(
    hinst: windows_sys::Win32::Foundation::HMODULE,
    name: &[u16],
    proc_fn: windows_sys::Win32::UI::WindowsAndMessaging::WNDPROC,
    brush: windows_sys::Win32::Graphics::Gdi::HBRUSH,
) {
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: proc_fn,
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinst,
        hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        hbrBackground: brush,
        lpszMenuName: null(),
        lpszClassName: name.as_ptr(),
    };
    RegisterClassW(&wc);
}

unsafe fn add_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
    let tip = wide("AYO-RS  (Alt+Shift+S Ask • Alt+Shift+C Crop)");
    let len = tip.len().min(nid.szTip.len());
    nid.szTip[..len].copy_from_slice(&tip[..len]);
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

unsafe fn create_ctrl(
    hinst: windows_sys::Win32::Foundation::HMODULE,
    parent: HWND,
    class: &str,
    text: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    font: windows_sys::Win32::Graphics::Gdi::HFONT,
) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        w,
        h,
        parent,
        id as _,
        hinst,
        null(),
    );
    SendMessageW(hwnd, 0x0030 /* WM_SETFONT */, font as WPARAM, 1);
    hwnd
}

unsafe fn build_ask_controls(
    hinst: windows_sys::Win32::Foundation::HMODULE,
    parent: HWND,
    font: windows_sys::Win32::Graphics::Gdi::HFONT,
) {
    let ask_provider = create_ctrl(hinst, parent, "COMBOBOX", "", 0x0003 /* CBS_DROPDOWNLIST */ | WS_TABSTOP, 12, 10, 145, 180, ID_ASK_PROVIDER, font);
    for p in ProviderKind::ALL {
        SendMessageW(ask_provider, CB_ADDSTRING, 0, wide(p.label()).as_ptr() as LPARAM);
    }

    let ask_personality = create_ctrl(hinst, parent, "COMBOBOX", "", 0x0003 | WS_TABSTOP, 165, 10, 150, 140, ID_ASK_PERSONALITY, font);
    for p in Personality::ALL {
        SendMessageW(ask_personality, CB_ADDSTRING, 0, wide(p.label()).as_ptr() as LPARAM);
    }

    create_ctrl(hinst, parent, "BUTTON", "⚙", WS_TABSTOP, 324, 10, 40, 25, ID_ASK_SETTINGS, font);
    create_ctrl(hinst, parent, "BUTTON", "Hide", WS_TABSTOP, 370, 10, 42, 25, ID_ASK_HIDE, font);

    let ask_input = create_ctrl(
        hinst,
        parent,
        "EDIT",
        "",
        ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | WS_BORDER | WS_TABSTOP,
        12,
        44,
        400,
        56,
        ID_ASK_INPUT,
        font,
    );

    create_ctrl(hinst, parent, "BUTTON", "Ask AYO", WS_TABSTOP, 12, 108, 120, 28, ID_ASK_SEND, font);
    create_ctrl(hinst, parent, "BUTTON", "Crop (Alt+Shift+C)", WS_TABSTOP, 140, 108, 138, 28, ID_ASK_CROP, font);
    create_ctrl(hinst, parent, "BUTTON", "Incognito", WS_TABSTOP, 286, 108, 126, 28, ID_ASK_INCOGNITO, font);

    let ask_status = create_ctrl(
        hinst,
        parent,
        "STATIC",
        "Ready  •  Alt+Shift+S Ask  •  Alt+Shift+A Glow",
        0,
        12,
        142,
        400,
        18,
        ID_ASK_STATUS,
        font,
    );

    let ask_reply = create_ctrl(
        hinst,
        parent,
        "EDIT",
        "AYO-RS is ready. Pick any provider above (Claude Code, OpenCode, Antigravity, OmniRoute, or OpenAI-Compat) and ask anything.",
        ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_READONLY as u32 | WS_BORDER | WS_VSCROLL,
        12,
        164,
        400,
        162,
        ID_ASK_REPLY,
        font,
    );

    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.ask_provider = ask_provider;
            st.ask_personality = ask_personality;
            st.ask_input = ask_input;
            st.ask_reply = ask_reply;
            st.ask_status = ask_status;
            let pidx = ProviderKind::ALL.iter().position(|p| *p == st.config.active_provider).unwrap_or(0);
            let pers_idx = Personality::ALL.iter().position(|p| *p == st.config.personality).unwrap_or(0);
            SendMessageW(ask_provider, CB_SETCURSEL, pidx, 0);
            SendMessageW(ask_personality, CB_SETCURSEL, pers_idx, 0);
        }
    });
}

fn flash_glow(duration_ms: u32) {
    STATE.with(|s| {
        if let Some(st) = s.borrow().as_ref() {
            unsafe {
                ShowWindow(st.glow_hwnd, SW_SHOW);
                InvalidateRect(st.glow_hwnd, null(), 1);
                SetTimer(st.main_hwnd, TIMER_GLOW_HIDE, duration_ms, None);
            }
        }
    });
}

fn show_ask_window() {
    STATE.with(|s| {
        if let Some(st) = s.borrow().as_ref() {
            unsafe {
                let pidx = ProviderKind::ALL.iter().position(|p| *p == st.config.active_provider).unwrap_or(0);
                SendMessageW(st.ask_provider, CB_SETCURSEL, pidx, 0);
                let pers_idx = Personality::ALL.iter().position(|p| *p == st.config.personality).unwrap_or(0);
                SendMessageW(st.ask_personality, CB_SETCURSEL, pers_idx, 0);
                ShowWindow(st.ask_hwnd, SW_SHOW);
                SetForegroundWindow(st.ask_hwnd);
                SetWindowPos(st.ask_hwnd, HWND_TOPMOST, 0, 0, 0, 0, 0x0001 | 0x0002);
            }
            update_status_line(st);
        }
    });
}

fn update_status_line(st: &AppState) {
    let mode = if st.config.incognito { "INCOGNITO" } else { "Normal" };
    let crop = if st.last_crop_path.is_some() { "  •  Crop attached" } else { "" };
    let busy = if st.busy { "  •  Thinking..." } else { "" };
    let txt = format!("{}  •  {}{}{}", st.config.active_provider.label(), mode, crop, busy);
    set_hwnd_text(st.ask_status, &txt);
}

fn start_crop() {
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.dragging = false;
            unsafe {
                ShowWindow(st.ask_hwnd, SW_HIDE);
                ShowWindow(st.crop_hwnd, SW_SHOW);
                SetForegroundWindow(st.crop_hwnd);
                InvalidateRect(st.crop_hwnd, null(), 1);
            }
        }
    });
}

fn toggle_incognito() {
    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.config.incognito = !st.config.incognito;
            let _ = st.config.save();
            update_status_line(st);
            flash_glow(500);
        }
    });
}

fn trigger_ask() {
    let req_opt = STATE.with(|s| {
        let mut guard = s.borrow_mut();
        let st = guard.as_mut()?;
        if st.busy {
            return None;
        }
        let prompt = get_hwnd_text(st.ask_input).trim().to_string();
        if prompt.is_empty() {
            set_hwnd_text(st.ask_status, "Type a question first.");
            return None;
        }
        st.busy = true;
        update_status_line(st);
        set_hwnd_text(st.ask_reply, "Thinking...");

        let ctx = if st.config.include_screen_context && !st.config.incognito {
            let c = screen::active_context();
            Some(format!("{} ({}x{})", c.window_title, c.screen_w, c.screen_h))
        } else {
            None
        };
        let lore_summary = if !st.config.incognito {
            let sum = st.lore.recent_summary(5);
            if sum.is_empty() { None } else { Some(sum) }
        } else {
            None
        };

        let req = AskRequest {
            prompt: prompt.clone(),
            screen_context: ctx.clone(),
            lore_summary,
            crop_path: st.last_crop_path.clone(),
            crop_base64_bmp: st.last_crop_b64.clone(),
        };
        let cfg = st.config.clone();
        let main_hwnd = st.main_hwnd;
        Some((cfg, req, main_hwnd, prompt, ctx.unwrap_or_else(|| "Hidden".into())))
    });

    if let Some((cfg, req, main_hwnd, prompt, context)) = req_opt {
        let hwnd_raw = main_hwnd as isize;
        flash_glow(1200);
        thread::spawn(move || {
            let result = providers::send(&cfg, &req);
            let boxed = Box::new(PendingReply {
                prompt,
                context,
                result,
            });
            unsafe {
                PostMessageW(hwnd_raw as HWND, WM_AI_REPLY, Box::into_raw(boxed) as WPARAM, 0);
            }
        });
    }
}

unsafe fn open_settings_window() {
    let existing = STATE.with(|s| s.borrow().as_ref().map(|x| x.settings_hwnd).unwrap_or(null_mut()));
    if !existing.is_null() {
        ShowWindow(existing, SW_SHOW);
        SetForegroundWindow(existing);
        return;
    }

    let hinst = GetModuleHandleW(null());
    let font = STATE.with(|s| s.borrow().as_ref().map(|x| x.font_ui).unwrap_or(null_mut()));
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    let w = 460;
    let h = 420;
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        wide("AyoRsSettings").as_ptr(),
        wide("AYO-RS  •  Providers & Settings").as_ptr(),
        WS_OVERLAPPED_FIXED(),
        (sw - w) / 2,
        (sh - h) / 2,
        w,
        h,
        null_mut(),
        null_mut(),
        hinst,
        null(),
    );

    create_ctrl(hinst, hwnd, "STATIC", "Provider:", 0, 16, 18, 90, 20, 0, font);
    let set_provider = create_ctrl(hinst, hwnd, "COMBOBOX", "", 0x0003 | WS_TABSTOP, 120, 14, 310, 180, ID_SET_PROVIDER, font);
    for p in ProviderKind::ALL {
        SendMessageW(set_provider, CB_ADDSTRING, 0, wide(p.label()).as_ptr() as LPARAM);
    }

    create_ctrl(hinst, hwnd, "STATIC", "Personality:", 0, 16, 52, 90, 20, 0, font);
    let set_personality = create_ctrl(hinst, hwnd, "COMBOBOX", "", 0x0003 | WS_TABSTOP, 120, 48, 310, 140, ID_SET_PERSONALITY, font);
    for p in Personality::ALL {
        SendMessageW(set_personality, CB_ADDSTRING, 0, wide(p.label()).as_ptr() as LPARAM);
    }

    create_ctrl(hinst, hwnd, "STATIC", "CLI Command:", 0, 16, 92, 96, 20, 0, font);
    let set_cmd = create_ctrl(hinst, hwnd, "EDIT", "", ES_AUTOHSCROLL as u32 | WS_BORDER | WS_TABSTOP, 120, 88, 310, 24, ID_SET_CMD, font);

    create_ctrl(hinst, hwnd, "STATIC", "CLI Args:", 0, 16, 126, 96, 20, 0, font);
    let set_args = create_ctrl(hinst, hwnd, "EDIT", "", ES_AUTOHSCROLL as u32 | WS_BORDER | WS_TABSTOP, 120, 122, 310, 24, ID_SET_ARGS, font);

    create_ctrl(hinst, hwnd, "STATIC", "API Endpoint:", 0, 16, 160, 96, 20, 0, font);
    let set_endpoint = create_ctrl(hinst, hwnd, "EDIT", "", ES_AUTOHSCROLL as u32 | WS_BORDER | WS_TABSTOP, 120, 156, 310, 24, ID_SET_ENDPOINT, font);

    create_ctrl(hinst, hwnd, "STATIC", "Model:", 0, 16, 194, 96, 20, 0, font);
    let set_model = create_ctrl(hinst, hwnd, "EDIT", "", ES_AUTOHSCROLL as u32 | WS_BORDER | WS_TABSTOP, 120, 190, 310, 24, ID_SET_MODEL, font);

    create_ctrl(hinst, hwnd, "STATIC", "API Key:", 0, 16, 228, 96, 20, 0, font);
    let set_key = create_ctrl(hinst, hwnd, "EDIT", "", ES_AUTOHSCROLL as u32 | WS_BORDER | WS_TABSTOP, 120, 224, 310, 24, ID_SET_KEY, font);

    let set_speak = create_ctrl(hinst, hwnd, "BUTTON", "Speak replies out loud (Windows SAPI)", 0x0003 /* BS_AUTOCHECKBOX */ | WS_TABSTOP, 16, 264, 360, 22, ID_SET_SPEAK, font);
    let set_screen = create_ctrl(hinst, hwnd, "BUTTON", "Include active window context", 0x0003 | WS_TABSTOP, 16, 290, 360, 22, ID_SET_SCREEN, font);
    let set_proactive = create_ctrl(hinst, hwnd, "BUTTON", "Proactive mode (check screen every 5 min)", 0x0003 | WS_TABSTOP, 16, 316, 360, 22, ID_SET_PROACTIVE, font);

    create_ctrl(hinst, hwnd, "BUTTON", "Save & Apply", WS_TABSTOP, 310, 348, 120, 30, ID_SET_SAVE, font);

    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.settings_hwnd = hwnd;
            st.set_provider = set_provider;
            st.set_personality = set_personality;
            st.set_cmd = set_cmd;
            st.set_args = set_args;
            st.set_endpoint = set_endpoint;
            st.set_model = set_model;
            st.set_key = set_key;
            st.set_speak = set_speak;
            st.set_screen = set_screen;
            st.set_proactive = set_proactive;
            st.set_editing_provider = st.config.active_provider;
            load_provider_fields(st, st.config.active_provider);
            let pers_idx = Personality::ALL.iter().position(|p| *p == st.config.personality).unwrap_or(0);
            SendMessageW(set_personality, CB_SETCURSEL, pers_idx, 0);
            SendMessageW(set_speak, BM_SETCHECK, if st.config.speak_replies { BST_CHECKED } else { BST_UNCHECKED } as WPARAM, 0);
            SendMessageW(set_screen, BM_SETCHECK, if st.config.include_screen_context { BST_CHECKED } else { BST_UNCHECKED } as WPARAM, 0);
            SendMessageW(set_proactive, BM_SETCHECK, if st.config.proactive_enabled { BST_CHECKED } else { BST_UNCHECKED } as WPARAM, 0);
        }
    });

    ShowWindow(hwnd, SW_SHOW);
}

#[allow(non_snake_case)]
fn WS_OVERLAPPED_FIXED() -> u32 {
    WS_CAPTION | WS_SYSMENU
}

unsafe fn load_provider_fields(st: &AppState, kind: ProviderKind) {
    let idx = ProviderKind::ALL.iter().position(|p| *p == kind).unwrap_or(0);
    SendMessageW(st.set_provider, CB_SETCURSEL, idx, 0);
    let p = st.config.provider_config(kind);
    set_hwnd_text(st.set_cmd, &p.command);
    set_hwnd_text(st.set_args, &p.extra_args);
    set_hwnd_text(st.set_endpoint, &p.endpoint);
    set_hwnd_text(st.set_model, &p.model);
    set_hwnd_text(st.set_key, &p.api_key);
}

fn store_provider_fields(st: &mut AppState, kind: ProviderKind) {
    let p = st.config.provider_config_mut(kind);
    p.command = get_hwnd_text(st.set_cmd).trim().to_string();
    p.extra_args = get_hwnd_text(st.set_args).trim().to_string();
    p.endpoint = get_hwnd_text(st.set_endpoint).trim().to_string();
    p.model = get_hwnd_text(st.set_model).trim().to_string();
    p.api_key = get_hwnd_text(st.set_key).trim().to_string();
}

unsafe fn open_lore_window() {
    let existing = STATE.with(|s| s.borrow().as_ref().map(|x| x.lore_hwnd).unwrap_or(null_mut()));
    if !existing.is_null() {
        STATE.with(|s| {
            if let Some(st) = s.borrow().as_ref() {
                set_hwnd_text(st.lore_text, &st.lore.format_all());
            }
        });
        ShowWindow(existing, SW_SHOW);
        SetForegroundWindow(existing);
        return;
    }

    let hinst = GetModuleHandleW(null());
    let font = STATE.with(|s| s.borrow().as_ref().map(|x| x.font_ui).unwrap_or(null_mut()));
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    let w = 520;
    let h = 420;
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        wide("AyoRsLore").as_ptr(),
        wide("AYO-RS  •  Lore Web (Local Memory)").as_ptr(),
        WS_OVERLAPPED_FIXED(),
        (sw - w) / 2,
        (sh - h) / 2,
        w,
        h,
        null_mut(),
        null_mut(),
        hinst,
        null(),
    );
    let lore_text = create_ctrl(
        hinst,
        hwnd,
        "EDIT",
        "",
        ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | ES_READONLY as u32 | WS_BORDER | WS_VSCROLL,
        14,
        14,
        476,
        320,
        ID_LORE_TEXT,
        font,
    );
    create_ctrl(hinst, hwnd, "BUTTON", "Clear All Lore", WS_TABSTOP, 14, 344, 130, 28, ID_LORE_CLEAR, font);
    create_ctrl(hinst, hwnd, "BUTTON", "Close", WS_TABSTOP, 390, 344, 100, 28, ID_LORE_CLOSE, font);

    STATE.with(|s| {
        if let Some(st) = s.borrow_mut().as_mut() {
            st.lore_hwnd = hwnd;
            st.lore_text = lore_text;
            set_hwnd_text(lore_text, &st.lore.format_all());
        }
    });
    ShowWindow(hwnd, SW_SHOW);
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    let (proactive, incognito) = STATE.with(|s| {
        s.borrow()
            .as_ref()
            .map(|st| (st.config.proactive_enabled, st.config.incognito))
            .unwrap_or((false, false))
    });
    AppendMenuW(menu, MF_STRING, ID_TRAY_ASK, wide("Silent Ask  (Alt+Shift+S)").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_TRAY_CROP, wide("Crop Screen  (Alt+Shift+C)").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_TRAY_GLOW, wide("Pulse Glow  (Alt+Shift+A)").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(
        menu,
        MF_STRING | if proactive { MF_CHECKED } else { MF_UNCHECKED },
        ID_TRAY_PROACTIVE,
        wide("Proactive Mode").as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING | if incognito { MF_CHECKED } else { MF_UNCHECKED },
        ID_TRAY_INCOGNITO,
        wide("Incognito Mode  (Alt+Shift+I)").as_ptr(),
    );
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, ID_TRAY_SETTINGS, wide("Providers & Settings...").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_TRAY_LORE, wide("Lore Web (Local Memory)...").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT, wide("Exit AYO-RS").as_ptr());

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, null());
    DestroyMenu(menu);
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            match wparam as i32 {
                HOTKEY_ASK => show_ask_window(),
                HOTKEY_GLOW => {
                    flash_glow(1400);
                    show_ask_window();
                }
                HOTKEY_CROP => start_crop(),
                HOTKEY_INCOGNITO => toggle_incognito(),
                _ => {}
            }
            0
        }
        WM_TRAY => {
            let ev = lparam as u32;
            if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            } else if ev == 0x0203 /* WM_LBUTTONDBLCLK */ {
                show_ask_window();
            }
            0
        }
        WM_TIMER => {
            if wparam == TIMER_GLOW_HIDE {
                STATE.with(|s| {
                    if let Some(st) = s.borrow().as_ref() {
                        ShowWindow(st.glow_hwnd, SW_HIDE);
                    }
                });
            } else if wparam == TIMER_PROACTIVE {
                let should_check = STATE.with(|s| {
                    s.borrow()
                        .as_ref()
                        .map(|st| st.config.proactive_enabled && !st.config.incognito && !st.busy)
                        .unwrap_or(false)
                });
                if should_check {
                    let ctx = screen::active_context();
                    flash_glow(900);
                    STATE.with(|s| {
                        if let Some(st) = s.borrow().as_ref() {
                            set_hwnd_text(
                                st.ask_status,
                                &format!("Proactive: watching '{}'", ctx.window_title),
                            );
                        }
                    });
                }
            }
            0
        }
        WM_AI_REPLY => {
            let boxed = Box::from_raw(wparam as *mut PendingReply);
            let mut action_to_ask: Option<String> = None;
            let mut speak_text: Option<String> = None;

            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.busy = false;
                    match &boxed.result {
                        Ok(reply) => {
                            let display = reply.replace('\n', "\r\n");
                            set_hwnd_text(st.ask_reply, &display);
                            if !st.config.incognito {
                                st.lore.record(&boxed.context, &boxed.prompt, reply);
                            }
                            if st.config.speak_replies {
                                speak_text = Some(reply.clone());
                            }
                            action_to_ask = actions::extract_action(reply);
                        }
                        Err(err) => {
                            set_hwnd_text(st.ask_reply, &format!("Error:\r\n{}", err));
                        }
                    }
                    st.last_crop_path = None;
                    st.last_crop_b64 = None;
                    update_status_line(st);
                }
            });

            if let Some(t) = speak_text {
                speech::speak_async(t);
            }
            if let Some(cmd) = action_to_ask {
                let prompt = format!(
                    "AYO wants to run this Windows action:\n\n{}\n\nAllow?",
                    cmd
                );
                let res = MessageBoxW(
                    hwnd,
                    wide(&prompt).as_ptr(),
                    wide("AYO-RS  •  Approve Action").as_ptr(),
                    MB_YESNO | MB_ICONQUESTION | MB_TOPMOST,
                );
                if res == IDYES {
                    match actions::execute_confirmed(&cmd) {
                        Ok(out) => {
                            MessageBoxW(
                                hwnd,
                                wide(&out).as_ptr(),
                                wide("AYO-RS  •  Action Done").as_ptr(),
                                MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
                            );
                        }
                        Err(err) => {
                            MessageBoxW(
                                hwnd,
                                wide(&err).as_ptr(),
                                wide("AYO-RS  •  Action Error").as_ptr(),
                                MB_OK | MB_TOPMOST,
                            );
                        }
                    }
                }
            }
            0
        }
        WM_COMMAND => {
            match wparam & 0xFFFF {
                ID_TRAY_ASK => show_ask_window(),
                ID_TRAY_CROP => start_crop(),
                ID_TRAY_GLOW => flash_glow(1500),
                ID_TRAY_PROACTIVE => {
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            st.config.proactive_enabled = !st.config.proactive_enabled;
                            let _ = st.config.save();
                        }
                    });
                }
                ID_TRAY_INCOGNITO => toggle_incognito(),
                ID_TRAY_SETTINGS => open_settings_window(),
                ID_TRAY_LORE => open_lore_window(),
                ID_TRAY_EXIT => {
                    remove_tray_icon(hwnd);
                    UnregisterHotKey(hwnd, HOTKEY_ASK);
                    UnregisterHotKey(hwnd, HOTKEY_GLOW);
                    UnregisterHotKey(hwnd, HOTKEY_CROP);
                    UnregisterHotKey(hwnd, HOTKEY_INCOGNITO);
                    PostQuitMessage(0);
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            remove_tray_icon(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn glow_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            let bg = CreateSolidBrush(0x00000000);
            FillRect(hdc, &rc, bg);
            DeleteObject(bg);
            let pen = CreatePen(PS_SOLID, 16, CLR_ICE);
            let old_pen = SelectObject(hdc, pen);
            let old_br = SelectObject(hdc, GetStockObject(HOLLOW_BRUSH));
            Rectangle(hdc, rc.left, rc.top, rc.right, rc.bottom);
            SelectObject(hdc, old_br);
            SelectObject(hdc, old_pen);
            DeleteObject(pen);
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn ask_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN => {
            let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
            let (bg_b, surf_b) = STATE.with(|s| {
                s.borrow()
                    .as_ref()
                    .map(|st| (st.bg_brush, st.surface_brush))
                    .unwrap_or((null_mut(), null_mut()))
            });
            if msg == WM_CTLCOLOREDIT {
                SetTextColor(hdc, CLR_TEXT);
                SetBkColor(hdc, CLR_SURFACE);
                surf_b as LRESULT
            } else {
                SetTextColor(hdc, if msg == WM_CTLCOLORSTATIC { CLR_ICE } else { CLR_TEXT });
                SetBkMode(hdc, TRANSPARENT as i32);
                bg_b as LRESULT
            }
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = (wparam >> 16) & 0xFFFF;
            match id {
                ID_ASK_PROVIDER if code == CBN_SELCHANGE as usize => {
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            let idx = SendMessageW(st.ask_provider, CB_GETCURSEL, 0, 0) as usize;
                            if let Some(&kind) = ProviderKind::ALL.get(idx) {
                                st.config.active_provider = kind;
                                let _ = st.config.save();
                                update_status_line(st);
                            }
                        }
                    });
                }
                ID_ASK_PERSONALITY if code == CBN_SELCHANGE as usize => {
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            let idx = SendMessageW(st.ask_personality, CB_GETCURSEL, 0, 0) as usize;
                            if let Some(&p) = Personality::ALL.get(idx) {
                                st.config.personality = p;
                                let _ = st.config.save();
                            }
                        }
                    });
                }
                ID_ASK_SEND => trigger_ask(),
                ID_ASK_CROP => start_crop(),
                ID_ASK_INCOGNITO => toggle_incognito(),
                ID_ASK_SETTINGS => open_settings_window(),
                ID_ASK_HIDE => {
                    ShowWindow(hwnd, SW_HIDE);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn crop_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.dragging = true;
                    st.drag_start = POINT { x, y };
                    st.drag_end = POINT { x, y };
                }
            });
            InvalidateRect(hwnd, null(), 1);
            0
        }
        WM_MOUSEMOVE => {
            let dragging = STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    if st.dragging {
                        let x = (lparam & 0xFFFF) as i16 as i32;
                        let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                        st.drag_end = POINT { x, y };
                        return true;
                    }
                }
                false
            });
            if dragging {
                InvalidateRect(hwnd, null(), 1);
            }
            0
        }
        WM_LBUTTONUP => {
            let rect_opt = STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    if st.dragging {
                        st.dragging = false;
                        let x1 = st.drag_start.x.min(st.drag_end.x);
                        let y1 = st.drag_start.y.min(st.drag_end.y);
                        let w = (st.drag_start.x - st.drag_end.x).abs();
                        let h = (st.drag_start.y - st.drag_end.y).abs();
                        return Some((x1, y1, w, h));
                    }
                }
                None
            });
            ShowWindow(hwnd, SW_HIDE);
            if let Some((x, y, w, h)) = rect_opt {
                if let Ok(img) = screen::capture_region(x, y, w, h) {
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            st.last_crop_path = Some(img.path.to_string_lossy().to_string());
                            st.last_crop_b64 = Some(img.base64_bmp);
                            update_status_line(st);
                        }
                    });
                }
            }
            show_ask_window();
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            let bg = CreateSolidBrush(0x00101010);
            FillRect(hdc, &rc, bg);
            DeleteObject(bg);
            STATE.with(|s| {
                if let Some(st) = s.borrow().as_ref() {
                    if st.dragging {
                        let sel = RECT {
                            left: st.drag_start.x.min(st.drag_end.x),
                            top: st.drag_start.y.min(st.drag_end.y),
                            right: st.drag_start.x.max(st.drag_end.x),
                            bottom: st.drag_start.y.max(st.drag_end.y),
                        };
                        let br = CreateSolidBrush(CLR_ICE);
                        FrameRect(hdc, &sel, br);
                        DeleteObject(br);
                    }
                }
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_CREATE => {
            let _ = IDC_CROSS;
            let _ = MoveToEx;
            let _ = LineTo;
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN => {
            let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
            let (bg_b, surf_b) = STATE.with(|s| {
                s.borrow()
                    .as_ref()
                    .map(|st| (st.bg_brush, st.surface_brush))
                    .unwrap_or((null_mut(), null_mut()))
            });
            if msg == WM_CTLCOLOREDIT {
                SetTextColor(hdc, CLR_TEXT);
                SetBkColor(hdc, CLR_SURFACE);
                surf_b as LRESULT
            } else {
                SetTextColor(hdc, CLR_TEXT);
                SetBkMode(hdc, TRANSPARENT as i32);
                bg_b as LRESULT
            }
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = (wparam >> 16) & 0xFFFF;
            if id == ID_SET_PROVIDER && code == CBN_SELCHANGE as usize {
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        let prev = st.set_editing_provider;
                        store_provider_fields(st, prev);
                        let idx = SendMessageW(st.set_provider, CB_GETCURSEL, 0, 0) as usize;
                        if let Some(&next) = ProviderKind::ALL.get(idx) {
                            st.set_editing_provider = next;
                            load_provider_fields(st, next);
                        }
                    }
                });
            } else if id == ID_SET_SAVE {
                STATE.with(|s| {
                    if let Some(st) = s.borrow_mut().as_mut() {
                        let cur = st.set_editing_provider;
                        store_provider_fields(st, cur);
                        st.config.active_provider = cur;
                        let pers_idx = SendMessageW(st.set_personality, CB_GETCURSEL, 0, 0) as usize;
                        if let Some(&p) = Personality::ALL.get(pers_idx) {
                            st.config.personality = p;
                        }
                        st.config.speak_replies = SendMessageW(st.set_speak, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                        st.config.include_screen_context = SendMessageW(st.set_screen, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                        st.config.proactive_enabled = SendMessageW(st.set_proactive, BM_GETCHECK, 0, 0) == BST_CHECKED as isize;
                        let _ = st.config.save();
                        update_status_line(st);
                    }
                });
                ShowWindow(hwnd, SW_HIDE);
                show_ask_window();
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_DESTROY => {
            STATE.with(|s| {
                if let Some(st) = s.borrow_mut().as_mut() {
                    st.settings_hwnd = null_mut();
                }
            });
            let _ = DestroyWindow;
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn lore_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN => {
            let hdc = wparam as windows_sys::Win32::Graphics::Gdi::HDC;
            let (bg_b, surf_b) = STATE.with(|s| {
                s.borrow()
                    .as_ref()
                    .map(|st| (st.bg_brush, st.surface_brush))
                    .unwrap_or((null_mut(), null_mut()))
            });
            if msg == WM_CTLCOLOREDIT {
                SetTextColor(hdc, CLR_TEXT);
                SetBkColor(hdc, CLR_SURFACE);
                surf_b as LRESULT
            } else {
                SetTextColor(hdc, CLR_TEXT);
                SetBkMode(hdc, TRANSPARENT as i32);
                bg_b as LRESULT
            }
        }
        WM_COMMAND => {
            match wparam & 0xFFFF {
                ID_LORE_CLEAR => {
                    STATE.with(|s| {
                        if let Some(st) = s.borrow_mut().as_mut() {
                            st.lore.clear();
                            set_hwnd_text(st.lore_text, &st.lore.format_all());
                        }
                    });
                }
                ID_LORE_CLOSE => {
                    ShowWindow(hwnd, SW_HIDE);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
