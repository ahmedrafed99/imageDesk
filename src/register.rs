//! Telling Windows that ImageDesk opens images (current user only, no admin).
//!
//! Windows does not let a program make itself the default: the user confirms
//! it on the Settings page opened by `open_default_apps_settings`.

use std::path::Path;

use anyhow::{Context, Result};
use windows_sys::Win32::UI::Shell::{
    SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW,
};
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};

use crate::{APP_NAME, formats};

const PROG_ID: &str = "ImageDesk.Image";
const APP_KEY: &str = r"Software\ImageDesk";
const APPLICATION_KEY: &str = r"Software\Classes\Applications\imagedesk.exe";
const REGISTERED: &str = r"Software\RegisteredApplications";

fn prog_id_key() -> String {
    format!(r"Software\Classes\{PROG_ID}")
}

fn open_with_key(extension: &str) -> String {
    format!(r"Software\Classes\.{extension}\OpenWithProgids")
}

fn set(path: &str, name: &str, value: &str) -> Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(path)
        .with_context(|| format!("cannot create registry key {path}"))?;
    key.set_value(name, &value)
        .with_context(|| format!("cannot write registry key {path}"))
}

/// Registers the window program at `exe` for every format it can open.
pub fn register(exe: &Path) -> Result<()> {
    let exe = exe.display();
    let command = format!("\"{exe}\" \"%1\"");
    let icon = format!("\"{exe}\",0");
    let prog_id = prog_id_key();

    set(&prog_id, "", "Image")?;
    set(&format!(r"{prog_id}\DefaultIcon"), "", &icon)?;
    set(&format!(r"{prog_id}\shell\open\command"), "", &command)?;

    set(APPLICATION_KEY, "FriendlyAppName", APP_NAME)?;
    set(&format!(r"{APPLICATION_KEY}\shell\open\command"), "", &command)?;

    let capabilities = format!(r"{APP_KEY}\Capabilities");
    set(&capabilities, "ApplicationName", APP_NAME)?;
    set(&capabilities, "ApplicationDescription", "View and convert images")?;
    set(&capabilities, "ApplicationIcon", &icon)?;

    for extension in formats::openable_extensions() {
        let dotted = format!(".{extension}");
        set(&format!(r"{capabilities}\FileAssociations"), &dotted, PROG_ID)?;
        set(&format!(r"{APPLICATION_KEY}\SupportedTypes"), &dotted, "")?;
        set(&open_with_key(extension), PROG_ID, "")?;
    }
    set(REGISTERED, APP_NAME, &capabilities)?;

    notify_shell();
    Ok(())
}

/// Removes everything `register` added.
pub fn unregister() -> Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let ignore_missing = |result: std::io::Result<()>| match result {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    for path in [prog_id_key().as_str(), APPLICATION_KEY, APP_KEY] {
        ignore_missing(user.delete_subkey_all(path))?;
    }
    let delete_value = |path: &str, name: &str| {
        ignore_missing(
            user.open_subkey_with_flags(path, KEY_READ | KEY_SET_VALUE)
                .and_then(|key| key.delete_value(name)),
        )
    };
    for extension in formats::openable_extensions() {
        delete_value(&open_with_key(extension), PROG_ID)?;
    }
    delete_value(REGISTERED, APP_NAME)?;

    notify_shell();
    Ok(())
}

fn notify_shell() {
    // SAFETY: this event takes no item pointers.
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        );
    }
}

/// Opens ImageDesk's page in Windows Settings, where it can be made default.
pub fn open_default_apps_settings() -> Result<()> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let verb = wide("open");
    let uri = wide(&format!(
        "ms-settings:defaultapps?registeredAppUser={APP_NAME}"
    ));
    const SHOW_NORMAL: i32 = 1;
    // SAFETY: both strings are NUL-terminated and outlive the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            uri.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SHOW_NORMAL,
        )
    };
    // ShellExecute reports success as a value above 32.
    anyhow::ensure!(result as usize > 32, "could not open Windows Settings");
    Ok(())
}
