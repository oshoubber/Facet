//! STL-only prototype. Load through the test host, without shell registration.
mod identity;
mod render;
#[path = "../../src/stl.rs"]
mod stl;

use std::{
    ffi::c_void,
    ptr,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
};
use windows::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::Com::*,
    UI::Shell::{PropertiesSystem::*, *},
};
use windows_core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, Result, implement};

static OBJECTS: AtomicUsize = AtomicUsize::new(0);
static LOCKS: AtomicUsize = AtomicUsize::new(0);
struct Live;
impl Live {
    fn new() -> Self {
        OBJECTS.fetch_add(1, SeqCst);
        Self
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        OBJECTS.fetch_sub(1, SeqCst);
    }
}

#[implement(IInitializeWithStream, IThumbnailProvider)]
struct Provider {
    data: OnceLock<Vec<u8>>,
    _active: Live,
}
impl IInitializeWithStream_Impl for Provider_Impl {
    fn Initialize(&self, stream: Ref<IStream>, _: u32) -> Result<()> {
        if self.data.get().is_some() {
            return Err(E_UNEXPECTED.into());
        }
        let stream = stream.ok()?;
        let mut bytes = Vec::new();
        let mut chunk = [0u8; 32768];
        // Bound the number of calls as well as the bytes on short reads.
        for _ in 0..1024 {
            let mut n = 0;
            // The writable buffer covers cb bytes and outlives this call.
            let hr =
                unsafe { stream.Read(chunk.as_mut_ptr().cast(), chunk.len() as u32, Some(&mut n)) };
            hr.ok()?;
            let n = n as usize;
            if n > chunk.len() || bytes.len() + n > render::MAX_BYTES {
                return Err(E_FAIL.into());
            }
            bytes.extend_from_slice(&chunk[..n]);
            if n == 0 || hr == S_FALSE {
                return self.data.set(bytes).map_err(|_| E_UNEXPECTED.into());
            }
        }
        Err(E_FAIL.into())
    }
}
impl IThumbnailProvider_Impl for Provider_Impl {
    fn GetThumbnail(&self, cx: u32, bitmap: *mut HBITMAP, alpha: *mut WTS_ALPHATYPE) -> Result<()> {
        if bitmap.is_null() || alpha.is_null() {
            return Err(E_POINTER.into());
        }
        // COM supplies these two writable out parameters. Transfer ownership
        // only once the complete premultiplied top-down DIB is initialized.
        unsafe {
            *bitmap = HBITMAP::default();
            *alpha = WTSAT_UNKNOWN;
        }
        let data = self.data.get().ok_or(E_UNEXPECTED)?;
        let pixels = render::render(data, cx as usize).ok_or(E_FAIL)?;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: cx as i32,
                biHeight: -(cx as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = ptr::null_mut();
        // 32 bpp needs no row padding. The renderer returned exactly cx² pixels.
        unsafe {
            let handle = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            if bits.is_null() {
                let _ = DeleteObject(handle.into());
                return Err(E_FAIL.into());
            }
            ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), pixels.len());
            *bitmap = handle;
            *alpha = WTSAT_ARGB;
        }
        Ok(())
    }
}
#[implement(IClassFactory)]
struct Factory {
    _active: Live,
}
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> Result<()> {
        if iid.is_null() || out.is_null() {
            return Err(E_POINTER.into());
        }
        // The ABI requires a null interface on failure and an owned reference on success.
        unsafe { *out = ptr::null_mut() }
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let obj: IThumbnailProvider = Provider {
            data: OnceLock::new(),
            _active: Live::new(),
        }
        .into();
        unsafe { obj.query(iid, out).ok() }
    }
    fn LockServer(&self, lock: BOOL) -> Result<()> {
        if lock.as_bool() {
            LOCKS.fetch_add(1, SeqCst);
        } else {
            LOCKS
                .try_update(SeqCst, SeqCst, |n| n.checked_sub(1))
                .map_err(|_| E_UNEXPECTED)?;
        }
        Ok(())
    }
}

/// # Safety
/// The COM loader supplies valid GUID pointers and a writable interface slot.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    class: *const GUID,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    if class.is_null() || iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    unsafe {
        *out = ptr::null_mut();
        if *class != identity::CLASS {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory: IClassFactory = Factory {
            _active: Live::new(),
        }
        .into();
        factory.query(iid, out)
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if OBJECTS.load(SeqCst) == 0 && LOCKS.load(SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
