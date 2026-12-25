//! Explorer integration is opt-in. Only Windows Settings changes a default.
use crate::{
    model::{NAMES, Result, TYPES},
    shell,
};
#[cfg(feature = "portable")]
use std::path::Path;
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::PathBuf,
    ptr::{null, null_mut},
};
#[cfg(feature = "portable")]
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::{
    System::Com::*,
    UI::{Controls::Dialogs::*, Shell::*, WindowsAndMessaging::*},
};

// Capture the owner on the UI thread. A shell dialog can pump window messages
// and call UI Automation synchronously, so never run it in an egui callback.
pub fn picker() -> impl FnOnce() -> Result<Option<PathBuf>> + Send + 'static {
    let owner = shell::window() as usize;
    move || {
        // This fresh worker owns one STA for the lifetime of its dialog.
        let flags = (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32;
        if unsafe { CoInitializeEx(null(), flags) } < 0 {
            return Err("Windows could not initialize the file picker.".into());
        }
        let result = browse(owner);
        unsafe { CoUninitialize() };
        result
    }
}
fn browse(owner: usize) -> Result<Option<PathBuf>> {
    let mut path = vec![0u16; 32768];
    let patterns = TYPES.map(|t| match t {
        "stl" | "obj" => format!("*.{t};*.{t}.gz"),
        _ => format!("*.{t}"),
    });
    let mut filters = format!("All supported models\0{}\0", patterns.join(";"));
    for (name, pattern) in NAMES.into_iter().zip(patterns) {
        filters.push_str(&format!("{name} ({pattern})\0{pattern}\0"));
    }
    let filters = wide(&filters);
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner as _,
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        lpstrTitle: windows_sys::w!("Open model"),
        lpstrFilter: filters.as_ptr(),
        nFilterIndex: 1,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    // The owner and both UTF-16 buffers live through the modal call.
    if unsafe { GetOpenFileNameW(&mut dialog) } != 0 {
        let n = path.iter().position(|&x| x == 0).unwrap_or(path.len());
        Ok(Some(OsString::from_wide(&path[..n]).into()))
    } else if unsafe { CommDlgExtendedError() } != 0 {
        Err("Windows could not open the file picker.".into())
    } else {
        Ok(None)
    }
}
pub fn reduced_motion() -> bool {
    let mut on = 1i32;
    // SPI_GETCLIENTAREAANIMATION writes one BOOL.
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0);
    }
    on == 0
}
pub fn message(text: &str) {
    // Both arguments are valid for the synchronous dialog.
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            windows_sys::w!("Facet"),
            MB_ICONERROR,
        );
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[cfg(feature = "portable")]
const CAP: &str = r"Software\FacetViewer\Capabilities";
#[cfg(feature = "portable")]
const REGISTERED: &str = r"Software\RegisteredApplications";
#[cfg(feature = "portable")]
const NAME: &str = "Facet";
#[cfg(feature = "portable")]
const ASSOC: &str = r"Software\FacetViewer\Capabilities\FileAssociations";
pub type Selection = [bool; TYPES.len()];

#[cfg(feature = "portable")]
pub fn registered() -> Selection {
    registered_at(HKEY_CURRENT_USER)
}
#[cfg(feature = "portable")]
fn registered_at(root: HKEY) -> Selection {
    TYPES.map(|ext| {
        let mut buf = [0u16; 128];
        let mut bytes = 256;
        // Read only the viewer's own advertised extensions.
        let rc = unsafe {
            RegGetValueW(
                root,
                wide(ASSOC).as_ptr(),
                wide(&format!(".{ext}")).as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                buf.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        rc == 0 && buf.starts_with(&wide(&format!("FacetViewer.{ext}")))
    })
}
pub fn defaults() -> Selection {
    let Ok(exe) = std::env::current_exe() else {
        return [false; TYPES.len()];
    };
    TYPES.map(|ext| {
        let mut buf = vec![0u16; 32768];
        let mut n = buf.len() as u32;
        // Ask the shell for the effective open command, including user choices.
        let hr = unsafe {
            AssocQueryStringW(
                0,
                ASSOCSTR_EXECUTABLE,
                wide(&format!(".{ext}")).as_ptr(),
                windows_sys::w!("open"),
                buf.as_mut_ptr(),
                &mut n,
            )
        };
        hr == 0
            && n > 0
            && (n as usize) <= buf.len()
            && OsString::from_wide(&buf[..n as usize - 1]).eq_ignore_ascii_case(exe.as_os_str())
    })
}

#[cfg(feature = "portable")]
#[derive(Debug, PartialEq)]
enum Change {
    Set(String),
    Offer,
    Remove,
}
#[cfg(feature = "portable")]
type Entry = (String, String, Change);

#[cfg(feature = "portable")]
fn plan(exe: &Path, selected: Selection, previous: Selection) -> Vec<Entry> {
    use Change::*;
    let mut edits = vec![];
    let app = exe.display();
    let icon = format!(r#""{app}",0"#);
    let any = selected.contains(&true);
    if any {
        for (key, value) in [
            ("ApplicationName", NAME),
            ("ApplicationDescription", "View 3D models in Facet"),
            ("ApplicationIcon", &icon),
        ] {
            edits.push((CAP.into(), key.into(), Set(value.into())));
        }
    }
    for (i, t) in TYPES.into_iter().enumerate() {
        let ext = format!(".{t}");
        let id = format!("FacetViewer.{t}");
        let class = format!(r"Software\Classes\{id}");
        let open = format!(r"Software\Classes\{ext}\OpenWithProgids");
        if selected[i] {
            for (suffix, name, data) in [
                ("", "", format!("{} model", t.to_ascii_uppercase())),
                (r"\DefaultIcon", "", icon.clone()),
                (r"\Application", "ApplicationName", NAME.to_string()),
                (r"\Application", "ApplicationIcon", icon.clone()),
                (r"\shell\open\command", "", format!(r#""{app}" "%1""#)),
            ] {
                edits.push((format!("{class}{suffix}"), name.into(), Set(data)));
            }
            edits.push((ASSOC.into(), ext, Set(id.clone())));
            edits.push((open, id, Offer));
        } else if previous[i] {
            // Keep the class handler working if Windows still points to it.
            edits.push((ASSOC.into(), ext, Remove));
            edits.push((open, id, Remove));
        }
    }
    if any || previous.contains(&true) {
        edits.push((
            REGISTERED.into(),
            NAME.into(),
            if any { Set(CAP.into()) } else { Remove },
        ));
    }
    edits
}
#[cfg(feature = "portable")]
fn apply(root: HKEY, edits: Vec<Entry>) -> Result<()> {
    for (key, name, change) in edits {
        let key = wide(&key);
        let name = wide(&name);
        // All keys below root are from the fixed plan. RegSetKeyValueW creates
        // missing subkeys and copies the value before returning.
        let rc = unsafe {
            match change {
                Change::Set(value) => {
                    let data = wide(&value);
                    RegSetKeyValueW(
                        root,
                        key.as_ptr(),
                        name.as_ptr(),
                        REG_SZ,
                        data.as_ptr().cast(),
                        (data.len() * 2) as u32,
                    )
                }
                Change::Offer => {
                    RegSetKeyValueW(root, key.as_ptr(), name.as_ptr(), REG_NONE, null(), 0)
                }
                Change::Remove => match RegDeleteKeyValueW(root, key.as_ptr(), name.as_ptr()) {
                    2 | 3 => 0,
                    n => n,
                },
            }
        };
        if rc != 0 {
            return Err(std::io::Error::from_raw_os_error(rc as i32).to_string());
        }
    }
    Ok(())
}

#[cfg(feature = "portable")]
pub fn save(selected: Selection) -> Result<()> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    apply(HKEY_CURRENT_USER, plan(&exe, selected, registered()))?;
    // No item pointers are used for SHCNE_ASSOCCHANGED.
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null());
    }
    let uri = if selected.contains(&true) {
        "ms-settings:defaultapps?registeredAppUser=Facet"
    } else {
        "ms-settings:defaultapps"
    };
    launch_defaults(uri)
}

#[cfg(not(feature = "portable"))]
pub fn open_defaults() -> Result<()> {
    launch_defaults("ms-settings:defaultapps")
}

fn launch_defaults(uri: &str) -> Result<()> {
    // Launch the built-in Settings page. The user confirms each default there.
    if unsafe {
        ShellExecuteW(
            shell::window(),
            null(),
            wide(uri).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    } as usize
        <= 32
    {
        return Err("Open Default apps in Windows Settings to finish.".into());
    }
    Ok(())
}

#[cfg(all(test, feature = "portable"))]
mod tests {
    use super::*;
    #[test]
    fn only_offers_selected_types() {
        let exe = Path::new(r"C:\Folder with spaces\Facet.exe");
        for flags in 0..(1 << TYPES.len()) {
            let selected = std::array::from_fn(|i| flags & (1 << i) != 0);
            let edits = plan(exe, selected, Selection::default());
            let all = format!("{edits:?}").to_ascii_lowercase();
            assert!(!all.contains("userchoice") && !all.contains(".gz") && !all.contains(".mtl"));
            assert_eq!(
                all.contains("3mf"),
                TYPES.iter().zip(selected).any(|(&t, on)| t == "3mf" && on)
            );
            for (i, t) in TYPES.iter().enumerate() {
                assert_eq!(
                    edits
                        .iter()
                        .any(|(k, n, _)| k == ASSOC && n == &format!(".{t}")),
                    selected[i]
                );
            }
            for (k, _, v) in edits {
                if k.ends_with("command") {
                    assert_eq!(
                        v,
                        Change::Set(r#""C:\Folder with spaces\Facet.exe" "%1""#.into())
                    )
                }
            }
        }
    }
    #[test]
    #[ignore = "Uses a disposable HKCU subtree, outside the real Classes and RegisteredApplications keys"]
    fn registration_round_trip() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = wide(&format!(r"Software\FacetQA-{}-{id}", std::process::id()));
        let mut root = null_mut();
        // The key is unique to this test. Only edits below that private root
        // are exercised, without broadcasting a shell notification.
        unsafe {
            assert_eq!(
                RegCreateKeyW(HKEY_CURRENT_USER, name.as_ptr(), &mut root),
                0
            );
            let result = std::panic::catch_unwind(|| {
                let exe = Path::new(r"D:\test folder\Facet.exe");
                for selection in [
                    TYPES.map(|t| matches!(t, "stl" | "glb")),
                    TYPES.map(|t| t != "stl"),
                    Selection::default(),
                ] {
                    let edits = plan(exe, selection, registered_at(root));
                    apply(root, edits).unwrap();
                    assert_eq!(registered_at(root), selection);
                    for (i, t) in TYPES.iter().enumerate() {
                        let mut bytes = 0;
                        let key = wide(&format!(r"Software\Classes\.{t}\OpenWithProgids"));
                        let prog = wide(&format!("FacetViewer.{t}"));
                        assert_eq!(
                            RegGetValueW(
                                root,
                                key.as_ptr(),
                                prog.as_ptr(),
                                RRF_RT_ANY,
                                null_mut(),
                                null_mut(),
                                &mut bytes
                            ) == 0,
                            selection[i]
                        );
                        if selection[i] {
                            let mut text = [0u16; 512];
                            let mut size = 1024;
                            let cmd = wide(&format!(
                                r"Software\Classes\FacetViewer.{t}\shell\open\command"
                            ));
                            assert_eq!(
                                RegGetValueW(
                                    root,
                                    cmd.as_ptr(),
                                    null(),
                                    RRF_RT_REG_SZ,
                                    null_mut(),
                                    text.as_mut_ptr().cast(),
                                    &mut size
                                ),
                                0
                            );
                            assert!(text.starts_with(&wide(r#""D:\test folder\Facet.exe" "%1""#)));
                        }
                    }
                }
            });
            RegCloseKey(root);
            assert_eq!(RegDeleteTreeW(HKEY_CURRENT_USER, name.as_ptr()), 0);
            result.unwrap()
        }
    }
    #[test]
    fn removal_is_scoped() {
        let edits = plan(
            Path::new("Facet.exe"),
            Selection::default(),
            TYPES.map(|t| t == "stl"),
        );
        assert_eq!(edits.len(), 3);
        assert!(edits.iter().all(|(_, name, v)| *v == Change::Remove
            && [".stl", "FacetViewer.stl", NAME].contains(&name.as_str())));
    }
}
