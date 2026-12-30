//! Win32 presentation only. The callback never borrows application state:
//! synchronous window messages can re-enter it during file and menu dialogs.
use super::Id;
use std::{
    ffi::{OsStr, OsString},
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    System::SystemServices::SS_NOPREFIX,
    UI::{
        Controls::{
            Dialogs::*, DRAWITEMSTRUCT, EM_SETMARGINS, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED,
        },
        HiDpi::*,
        Input::KeyboardAndMouse::EnableWindow,
        Shell::*,
        WindowsAndMessaging::*,
    },
};

const BG: u32 = 0x181311;
const CARD: u32 = 0x251e1b;
const INK: u32 = 0xf6f3f1;
const MUTED: u32 = 0xa89992;
const PRIMARY: u32 = 0xb2d658;
pub const ACTION: u32 = WM_APP + 10;
pub const DROP: u32 = WM_APP + 11;
pub const CLOSE: u32 = WM_APP + 12;

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
unsafe fn label(hwnd: HWND) -> Vec<u16> {
    let mut data = vec![0; GetWindowTextLengthW(hwnd) as usize + 1];
    let n = GetWindowTextW(hwnd, data.as_mut_ptr(), data.len() as i32);
    data.truncate(n as usize);
    data
}
unsafe fn fill(dc: HDC, r: &RECT, color: u32) {
    SetDCBrushColor(dc, color);
    FillRect(dc, r, GetStockObject(DC_BRUSH));
}
unsafe fn button(item: &DRAWITEMSTRUCT) {
    let primary = item.CtlID as usize == Id::Build as usize;
    let dc = item.hDC;
    let text = label(item.hwndItem);
    let mut rect = item.rcItem;
    let disabled = item.itemState & ODS_DISABLED != 0;
    let bg = if item.itemState & ODS_SELECTED != 0 {
        0x50442f
    } else if primary && !disabled {
        PRIMARY
    } else {
        CARD
    };
    fill(dc, &rect, bg);
    let font = SendMessageW(item.hwndItem, WM_GETFONT, 0, 0);
    let old = SelectObject(dc, font as _);
    SetTextColor(
        dc,
        if disabled {
            MUTED
        } else if bg == PRIMARY {
            BG
        } else {
            INK
        },
    );
    SetBkMode(dc, TRANSPARENT as i32);
    InflateRect(&mut rect, -9, -3);
    DrawTextW(
        dc,
        text.as_ptr(),
        text.len() as i32,
        &mut rect,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
    if item.itemState & ODS_FOCUS != 0 {
        DrawFocusRect(dc, &rect);
    }
    SelectObject(dc, old);
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND if w >> 16 == 0 => {
            PostMessageW(hwnd, ACTION, w & 65535, 0);
            0
        }
        WM_DROPFILES => {
            if PostMessageW(hwnd, DROP, w, 0) == 0 {
                DragFinish(w as _);
            }
            0
        }
        WM_CLOSE => {
            PostMessageW(hwnd, CLOSE, 0, 0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_DRAWITEM if l != 0 && w != 0 => {
            button(&*(l as *const DRAWITEMSTRUCT));
            1
        }
        WM_ERASEBKGND => {
            let mut rect = RECT::default();
            GetClientRect(hwnd, &mut rect);
            fill(w as _, &rect, BG);
            1
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let dc = w as HDC;
            let id = GetDlgCtrlID(l as _) as usize;
            let background = if msg == WM_CTLCOLOREDIT { CARD } else { BG };
            let color = if id == Id::Title as usize {
                INK
            } else if id == Id::Status as usize {
                PRIMARY
            } else if msg == WM_CTLCOLOREDIT {
                INK
            } else {
                MUTED
            };
            SetTextColor(dc, color);
            SetBkColor(dc, background);
            SetDCBrushColor(dc, background);
            GetStockObject(DC_BRUSH) as LRESULT
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

pub struct Window {
    pub hwnd: HWND,
    normal: HFONT,
    title: HFONT,
    scale: i32,
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                DestroyWindow(self.hwnd);
            }
            DeleteObject(self.normal);
            DeleteObject(self.title);
        }
    }
}
impl Window {
    pub fn create() -> io::Result<Self> {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
            let mut scale = GetDpiForSystem().max(96) as i32;
            // Keep the bottom row reachable on small screens at high Windows scaling.
            let mut work = RECT::default();
            let mut trim = RECT::default();
            let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
            if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0) != 0
                && AdjustWindowRect(&mut trim, style, 0) != 0
            {
                let w = work.right - work.left - (trim.right - trim.left);
                let h = work.bottom - work.top - (trim.bottom - trim.top);
                scale = scale.min(w * 96 / 760).min(h * 96 / 506).max(48);
            }
            let px = |n: i32| n * scale / 96;
            let class = wide("UmsMapWizard");
            let instance = GetModuleHandleW(null());
            let cls = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: class.as_ptr(),
                ..Default::default()
            };
            if RegisterClassW(&cls) == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: px(760),
                bottom: px(506),
            };
            AdjustWindowRect(&mut rect, style, 0);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                wide("Universal Multi Save · Native preview").as_ptr(),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                rect.right - rect.left,
                rect.bottom - rect.top,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(io::Error::last_os_error());
            }
            let font = |size, bold| {
                CreateFontW(
                    -px(size),
                    0,
                    0,
                    0,
                    if bold { 600 } else { 400 },
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    wide("Segoe UI").as_ptr(),
                )
            };
            let ui = Self {
                hwnd,
                scale,
                normal: font(16, false),
                title: font(26, true),
            };
            if ui.normal.is_null() || ui.title.is_null() {
                return Err(io::Error::last_os_error());
            }
            ui.controls()?;
            DragAcceptFiles(hwnd, 1);
            Ok(ui)
        }
    }
    unsafe fn controls(&self) -> io::Result<()> {
        use Id::*;
        let px = |n: i32| n * self.scale / 96;
        let add = |id: Id, caption: &str, rect: [i32; 4]| -> io::Result<()> {
            let (class, style) = match id {
                Title | Hint | Status | Heading | SlotLabel | MapLabel => ("STATIC", SS_NOPREFIX),
                Bank | Slots => ("EDIT", WS_TABSTOP | ES_AUTOHSCROLL as u32),
                _ => ("BUTTON", WS_TABSTOP | BS_OWNERDRAW as u32),
            };
            let [x, y, w, h] = rect.map(px);
            let control = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(caption).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                w,
                h,
                self.hwnd,
                id as usize as _,
                GetModuleHandleW(null()),
                null(),
            );
            if control.is_null() {
                return Err(io::Error::last_os_error());
            }
            SendMessageW(
                control,
                WM_SETFONT,
                if id == Title { self.title } else { self.normal } as _,
                1,
            );
            if class == "EDIT" {
                SendMessageW(control, EM_SETMARGINS, 3, px(8) as isize * 65537);
            }
            Ok(())
        };
        add(Title, "Universal Multi Save", [32, 24, 490, 40])?;
        add(Recent, "Recent maps", [566, 24, 162, 36])?;
        add(Hint,"Rust preview    /    Expanded is experimental. Keep your original map and test a new save.",[32,69,698,40])?;
        add(
            Browse,
            "Drop your map here or browse files",
            [32, 111, 696, 80],
        )?;
        add(Heading, "Optional build settings", [32, 210, 218, 25])?;
        add(MapLabel, "Map ID", [32, 245, 65, 25])?;
        add(Bank, "", [100, 242, 250, 27])?;
        add(SlotLabel, "Player slots", [380, 245, 104, 25])?;
        add(Slots, "", [482, 242, 246, 27])?;
        add(Analyze, "Analyze map", [32, 290, 217, 46])?;
        add(Build, "Build Expanded", [260, 290, 286, 46])?;
        add(World, "World only", [415, 438, 142, 38])?;
        add(Remove, "Remove UMS", [557, 290, 171, 46])?;
        add(
            Status,
            "Choose a .SC2Map file or ComponentList.SC2Components.",
            [32, 355, 696, 70],
        )?;
        add(Open, "Open result", [32, 438, 180, 38])?;
        add(Mods, "Add local mod", [222, 438, 183, 38])?;
        add(Cancel, "Cancel", [567, 438, 161, 38])?;
        Ok(())
    }
    pub fn caption(&self, id: Id, text: &str) {
        unsafe {
            SetDlgItemTextW(self.hwnd, id as i32, wide(text).as_ptr());
            InvalidateRect(GetDlgItem(self.hwnd, id as i32), null(), 1);
        }
    }
    pub fn enable(&self, id: Id, enabled: bool) {
        unsafe {
            EnableWindow(GetDlgItem(self.hwnd, id as i32), enabled.into());
        }
    }
    pub fn input(&self, id: Id) -> String {
        unsafe { String::from_utf16_lossy(&label(GetDlgItem(self.hwnd, id as i32))) }
    }
    pub fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_SHOW);
        }
    }
    pub fn confirm(&self, text: &str) -> bool {
        unsafe {
            MessageBoxW(
                self.hwnd,
                wide(text).as_ptr(),
                wide("Universal Multi Save").as_ptr(),
                MB_OKCANCEL | MB_ICONINFORMATION,
            ) == IDOK
        }
    }
    pub fn browse(&self, filter: &str) -> Option<PathBuf> {
        unsafe {
            let mut buffer = vec![0u16; 32768];
            let filter = wide(filter);
            let mut dialog = OPENFILENAMEW {
                lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
                hwndOwner: self.hwnd,
                lpstrFilter: filter.as_ptr(),
                lpstrFile: buffer.as_mut_ptr(),
                nMaxFile: buffer.len() as u32,
                Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST,
                ..Default::default()
            };
            if GetOpenFileNameW(&mut dialog) == 0 {
                return None;
            }
            Some(OsString::from_wide(&buffer[..buffer.iter().position(|v| *v == 0)?]).into())
        }
    }
    pub fn recent(&self, items: &[String]) -> usize {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return 0;
            }
            for (i, item) in items.iter().enumerate() {
                AppendMenuW(
                    menu,
                    MF_STRING,
                    i + 1,
                    wide(item.replace('&', "&&")).as_ptr(),
                );
            }
            AppendMenuW(menu, MF_STRING, 100, wide("Clear recent maps").as_ptr());
            let mut rect = RECT::default();
            GetWindowRect(GetDlgItem(self.hwnd, Id::Recent as i32), &mut rect);
            let answer = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTALIGN,
                rect.right,
                rect.bottom,
                0,
                self.hwnd,
                null(),
            );
            DestroyMenu(menu);
            answer as usize
        }
    }
    pub fn open(&self, path: &Path) -> bool {
        unsafe {
            ShellExecuteW(
                self.hwnd,
                wide("open").as_ptr(),
                wide(path).as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            ) as usize
                > 32
        }
    }
    pub fn next(&self) -> Option<(u32, usize)> {
        unsafe {
            loop {
                let mut msg = MSG::default();
                if GetMessageW(&mut msg, null_mut(), 0, 0) <= 0 {
                    return None;
                }
                if msg.hwnd == self.hwnd && matches!(msg.message, ACTION | DROP | CLOSE | WM_TIMER)
                {
                    return Some((msg.message, msg.wParam));
                }
                if IsDialogMessageW(self.hwnd, &msg) == 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
    }
    pub fn timer(&self, enable: bool) -> bool {
        unsafe {
            if enable {
                SetTimer(self.hwnd, 1, 80, None) != 0
            } else {
                KillTimer(self.hwnd, 1) != 0
            }
        }
    }
}
pub fn dropped(handle: usize) -> Option<PathBuf> {
    unsafe {
        let drop = handle as HDROP;
        let path = if DragQueryFileW(drop, u32::MAX, null_mut(), 0) == 1 {
            let n = DragQueryFileW(drop, 0, null_mut(), 0);
            let mut data = vec![0; n as usize + 1];
            let len = DragQueryFileW(drop, 0, data.as_mut_ptr(), n + 1);
            (len > 0).then(|| PathBuf::from(OsString::from_wide(&data[..len as usize])))
        } else {
            None
        };
        DragFinish(drop);
        path
    }
}
