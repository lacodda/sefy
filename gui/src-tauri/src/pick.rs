//! Asking the system for a file, without the system remembering which.
//!
//! Every file dialog keeps a memory. On Windows the common dialog writes the
//! file it opened into its own most-recent list in the registry, which the
//! next open dialog of any program offers back, and notes under the program's
//! name that the program used it — a record, kept under the user's profile,
//! of exactly the files the vault format makes unremarkable. The dialog is told
//! not to (`FOS_DONTADDTORECENT`, which also keeps the file out of the shell's
//! recent documents), and the state it keeps between uses is filed under
//! sefy's own client id rather than its name, and cleared as it closes. Each
//! of the three was measured by its absence: take one away and the registry
//! holds the trace (ADR 0010).
//!
//! Elsewhere the dialog is Tauri's, which offers none of these switches.
//!
//! The same holds for where a file leaving the vault is saved: the save dialog
//! is told the same three things, and no filter or extension is put to it.

use std::path::{Path, PathBuf};

/// Shows the dialog over `owner`, opening in `folder`, and gives back the
/// chosen file, or nothing when the person cancels.
#[cfg(windows)]
pub fn file(owner: Option<isize>, folder: Option<&Path>) -> Option<PathBuf> {
    win32::file(owner, folder)
}

/// Asks over `owner` where a file leaving the vault goes, offering `name`, and
/// gives back the path chosen, or nothing when the person cancels. Asking
/// before replacing a file that is there is the dialog's own.
#[cfg(windows)]
pub fn save(owner: Option<isize>, name: &str) -> Option<PathBuf> {
    win32::save(owner, name)
}

/// The one place this crate calls the operating system directly: the common
/// item dialog is COM, and COM is `unsafe` to call from Rust.
#[cfg(windows)]
#[allow(unsafe_code)]
mod win32 {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
        CoInitializeEx, CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FILEOPENDIALOGOPTIONS, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
        FOS_NOCHANGEDIR, FOS_NOREADONLYRETURN, FOS_OVERWRITEPROMPT, FOS_PATHMUSTEXIST,
        FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::core::{GUID, PCWSTR};

    /// The id the dialog files what it keeps between uses under, instead of
    /// under the name of the program — so that it can be cleared, which
    /// state filed under a program's name cannot.
    const CLIENT: GUID = GUID::from_u128(0x6f0c_2d41_9b5e_4a83_8d2c_51e7_a0b3_c94f);

    pub fn file(owner: Option<isize>, folder: Option<&Path>) -> Option<PathBuf> {
        with_com(|| open(owner, folder))
    }

    pub fn save(owner: Option<isize>, name: &str) -> Option<PathBuf> {
        with_com(|| save_as(owner, name))
    }

    /// Runs `show` with COM initialised on this thread, and uninitialises it on
    /// the way out.
    fn with_com(show: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
        // SAFETY: COM is initialised on this thread for the length of the
        // call and uninitialised on the way out, once every interface taken
        // from it has been dropped inside `show`.
        let initialised =
            unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let chosen = if initialised.is_ok() { show() } else { None };
        if initialised.is_ok() {
            unsafe { CoUninitialize() };
        }
        chosen
    }

    fn open(owner: Option<isize>, folder: Option<&Path>) -> Option<PathBuf> {
        // SAFETY: each call is on an interface created here, on the thread
        // that initialised COM; the strings passed in outlive the calls that
        // read them.
        unsafe {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            if let Some(folder) = folder {
                let wide = wide(folder.as_os_str());
                if let Ok(item) =
                    SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide.as_ptr()), None)
                {
                    let _ = dialog.SetFolder(&item);
                }
            }
            show(&dialog, owner, FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST)
        }
    }

    fn save_as(owner: Option<isize>, name: &str) -> Option<PathBuf> {
        // SAFETY: as in `open`.
        unsafe {
            let dialog: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let name = wide(std::ffi::OsStr::new(name));
            let _ = dialog.SetFileName(PCWSTR(name.as_ptr()));
            show(
                &dialog,
                owner,
                FOS_OVERWRITEPROMPT | FOS_NOREADONLYRETURN | FOS_PATHMUSTEXIST,
            )
        }
    }

    /// Shows `dialog` over `owner` told what keeps it from leaving a trace and
    /// whatever `options` add, and gives back the file chosen.
    ///
    /// # Safety
    ///
    /// On the thread that initialised COM, with `dialog` created there.
    unsafe fn show(
        dialog: &IFileDialog,
        owner: Option<isize>,
        options: FILEOPENDIALOGOPTIONS,
    ) -> Option<PathBuf> {
        // SAFETY: the caller's; the one string handed back is freed after
        // copying.
        unsafe {
            dialog.SetClientGuid(&CLIENT).ok()?;
            let current = dialog.GetOptions().ok()?;
            dialog
                .SetOptions(
                    current | FOS_DONTADDTORECENT | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | options,
                )
                .ok()?;

            let shown = dialog.Show(owner.map(|handle| HWND(handle as *mut _)));
            let chosen = shown
                .ok()
                .and_then(|()| dialog.GetResult().ok())
                .and_then(|item| item.GetDisplayName(SIGDN_FILESYSPATH).ok())
                .map(|name| {
                    let path = PathBuf::from(String::from_utf16_lossy(name.as_wide()));
                    CoTaskMemFree(Some(name.0 as *const _));
                    path
                });
            // Whatever the dialog filed under the client id while it was open
            // goes with it.
            let _ = dialog.ClearClientData();
            chosen
        }
    }

    /// A string as Windows takes it: UTF-16, ending in a zero.
    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain([0]).collect()
    }
}

/// Elsewhere: the system's dialog, through Tauri.
#[cfg(not(windows))]
pub fn file_through<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    folder: Option<&Path>,
) -> Option<PathBuf> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;

    let mut dialog = app.dialog().file();
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    if let Some(folder) = folder {
        dialog = dialog.set_directory(folder);
    }
    dialog
        .blocking_pick_file()
        .and_then(|picked| picked.into_path().ok())
}

/// Elsewhere: where a file leaving the vault goes, through Tauri's dialog.
#[cfg(not(windows))]
pub fn save_through<R: tauri::Runtime>(app: &tauri::AppHandle<R>, name: &str) -> Option<PathBuf> {
    use tauri::Manager;
    use tauri_plugin_dialog::DialogExt;

    let mut dialog = app.dialog().file().set_file_name(name);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog
        .blocking_save_file()
        .and_then(|picked| picked.into_path().ok())
}
