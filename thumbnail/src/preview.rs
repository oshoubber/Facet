//! Registration-free smoke host. Load the sibling prototype DLL by absolute
//! path, just as a COM host would. No changes to Explorer or file handlers.
#![windows_subsystem = "windows"]
mod identity;
use std::{ffi::c_void, io::Read, path::Path, ptr};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, LibraryLoader::*},
    UI::{
        Shell::{PropertiesSystem::*, *},
        WindowsAndMessaging::*,
    },
};
use windows_core::{GUID, HRESULT, HSTRING, Interface, Result, s, w};

type Entry = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
type Unload = unsafe extern "system" fn() -> HRESULT;
struct Bitmap(HBITMAP);
impl Drop for Bitmap {
    fn drop(&mut self) {
        // GetThumbnail transfers the DIB handle to the caller.
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

fn thumbnail(entry: Entry, bytes: &[u8], size: u32) -> Result<Bitmap> {
    // All interfaces stay on the initializing thread and precede DLL unload.
    unsafe {
        let mut raw = ptr::null_mut();
        entry(&identity::CLASS, &IClassFactory::IID, &mut raw).ok()?;
        let factory = IClassFactory::from_raw(raw);
        let init: IInitializeWithStream = factory.CreateInstance(None)?;
        let stream = SHCreateMemStream(Some(bytes)).ok_or(E_FAIL)?;
        init.Initialize(&stream, 0)?;
        let provider: IThumbnailProvider = init.cast()?;
        let mut alpha = WTSAT_UNKNOWN;
        let mut handle = HBITMAP::default();
        provider.GetThumbnail(size, &mut handle, &mut alpha)?;
        let dib = Bitmap(handle);
        if alpha != WTSAT_ARGB || dib.0.is_invalid() {
            return Err(E_FAIL.into());
        }
        Ok(dib)
    }
}
fn load(path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| E_FAIL)?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut data)
        .map_err(|_| E_FAIL)?;
    Ok(data)
}

// A top-level STATIC returns HTTRANSPARENT even on the close button.
// Let a regular window own the caption and keep the bitmap in a child.
unsafe extern "system" fn preview_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // This host has exactly one top-level window on its message thread.
    unsafe {
        match msg {
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_KEYDOWN if w.0 == 0x1b => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

fn display(dib: Bitmap, title: &HSTRING) -> Result<()> {
    // A system static control shows one 384 px image on an opaque dark field.
    // Keep the DIB alive until its window has closed.
    unsafe {
        let mut info = BITMAP::default();
        if GetObjectW(
            dib.0.into(),
            size_of::<BITMAP>() as i32,
            Some(ptr::from_mut(&mut info).cast()),
        ) == 0
            || info.bmWidth != 384
            || info.bmHeight != 384
            || info.bmBitsPixel != 32
            || info.bmBits.is_null()
        {
            return Err(E_FAIL.into());
        }
        for px in std::slice::from_raw_parts_mut(info.bmBits.cast::<u32>(), 384 * 384) {
            let a = 255 - (*px >> 24);
            *px = (*px & 0xffffff) + ((a * 18 / 255) << 16) + ((a * 23 / 255) << 8) + a * 34 / 255;
        }
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT {
            right: 384,
            bottom: 384,
            ..Default::default()
        };
        AdjustWindowRect(&mut r, style, false)?;
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let class = WNDCLASSW {
            lpfnWndProc: Some(preview_proc),
            hInstance: instance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("Facet.ThumbnailPreview"),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows_core::Error::from_thread());
        }
        let hwnd = CreateWindowExW(
            Default::default(),
            class.lpszClassName,
            title,
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            Some(instance),
            None,
        )?;
        let image = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            None,
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(14), // SS_BITMAP
            0,
            0,
            384,
            384,
            Some(hwnd),
            None,
            Some(instance),
            None,
        )?;
        SendMessageW(
            image,
            STM_SETIMAGE,
            Some(WPARAM(IMAGE_BITMAP.0 as usize)),
            Some(LPARAM(dib.0.0 as isize)),
        );
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

fn run() -> Result<()> {
    let dir = std::env::current_exe()
        .map_err(|_| E_FAIL)?
        .parent()
        .ok_or(E_FAIL)?
        .to_owned();
    let dll = HSTRING::from(dir.join("facet_thumbnail.dll").as_os_str());
    // The two exports have the standard COM signatures declared in lib.rs.
    // Retain the module until this short-lived test host exits.
    let (entry, can_unload) = unsafe {
        let handle = LoadLibraryExW(&dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let entry = GetProcAddress(handle, s!("DllGetClassObject")).ok_or(E_FAIL)?;
        let unload = GetProcAddress(handle, s!("DllCanUnloadNow")).ok_or(E_FAIL)?;
        (
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Entry>(entry),
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Unload>(unload),
        )
    };
    let mut args = std::env::args_os().skip(1);
    let path = args
        .next()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| dir.join("Samples/Flanged sleeve.stl"));
    if path == Path::new("--check") {
        for arg in args {
            let data = load(Path::new(&arg))?;
            for i in 0..100 {
                drop(thumbnail(entry, &data, [48, 96, 256][i % 3])?);
                if unsafe { can_unload() } != S_OK {
                    return Err(E_FAIL.into());
                }
            }
        }
        if thumbnail(entry, b"invalid", 128).is_ok() || unsafe { can_unload() } != S_OK {
            return Err(E_FAIL.into());
        }
    } else {
        let data = load(&path)?;
        let title = format!(
            "Facet preview   ·   {}",
            path.file_name().unwrap_or_default().to_string_lossy()
        );
        display(thumbnail(entry, &data, 384)?, &HSTRING::from(title))?;
    }
    Ok(())
}
fn main() {
    // This executable owns its STA for the entire run.
    let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .and_then(|_| {
            let result = run();
            unsafe { CoUninitialize() };
            result
        });
    if result.is_err() {
        if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new("--check")) {
            unsafe {
                MessageBoxW(
                    None,
                    w!("No preview available. Drop a valid small STL onto Preview.exe."),
                    w!("Facet preview"),
                    MB_OK,
                );
            }
        }
        std::process::exit(1)
    }
}
