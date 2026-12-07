use crate::bindings::{self, Action, Binding, Bindings, decode_binding, encode_binding};
use crate::localization::normalize_preference;
use std::{io, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::*, System::Registry::*, UI::Input::KeyboardAndMouse::GetDoubleClickTime,
};

const SETTINGS_KEY: &str = "Software\\WinRoll RS";
const INTERVAL_NAME: &str = "DoubleClickInterval";

fn invalid_data(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub fn load() -> io::Result<u32> {
    load_from(SETTINGS_KEY)
}

pub fn save(percent: u32) -> io::Result<()> {
    save_to(SETTINGS_KEY, percent)
}

pub fn load_language() -> io::Result<u32> {
    load_language_from(SETTINGS_KEY)
}

pub fn save_language(language: u32) -> io::Result<()> {
    save_dword(SETTINGS_KEY, "Language", normalize_preference(language))
}

fn load_language_from(key: &str) -> io::Result<u32> {
    Ok(normalize_preference(load_dword(key, "Language", 0)?))
}

pub fn load_sound_enabled() -> io::Result<bool> {
    load_sound_enabled_from(SETTINGS_KEY)
}

pub fn save_sound_enabled(enabled: bool) -> io::Result<()> {
    save_dword(SETTINGS_KEY, "SoundEnabled", u32::from(enabled))
}

fn load_sound_enabled_from(key: &str) -> io::Result<bool> {
    match load_dword(key, "SoundEnabled", 1)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Saved sound enabled setting must be 0 or 1.",
        )),
    }
}

/// Loads the gesture table. Defaults apply to actions that were never configured; a
/// table that was never configured at all inherits the legacy "ignore middle mouse
/// button" option, which the gesture table replaces.
pub fn load_bindings() -> io::Result<Bindings> {
    load_bindings_from(SETTINGS_KEY)
}

pub fn save_binding(action: Action, binding: Binding) -> io::Result<()> {
    save_dword(
        SETTINGS_KEY,
        action.registry_name(),
        encode_binding(binding),
    )
}

pub fn save_bindings(bindings: &Bindings) -> io::Result<()> {
    save_bindings_to(SETTINGS_KEY, bindings)
}

/// The window to assume when none is configured: the double-click speed the user set
/// in Windows (Mouse Properties), kept inside the slider's range.
pub fn system_interval() -> u32 {
    // SAFETY: this query has no pointer arguments or side effects.
    let system = unsafe { GetDoubleClickTime() };
    bindings::validate_interval(system).unwrap_or(Bindings::DEFAULT_INTERVAL)
}

pub fn save_interval(ms: u32) -> io::Result<()> {
    if bindings::validate_interval(ms).is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Double-click interval must be between 100 and 1000 milliseconds.",
        ));
    }
    save_dword(SETTINGS_KEY, INTERVAL_NAME, ms)
}

fn save_bindings_to(key: &str, bindings: &Bindings) -> io::Result<()> {
    for action in Action::ALL {
        save_dword(
            key,
            action.registry_name(),
            encode_binding(bindings.get(action)),
        )?;
    }
    Ok(())
}

fn load_bindings_from(key: &str) -> io::Result<Bindings> {
    let mut bindings = Bindings::defaults();
    let mut configured = false;
    for action in Action::ALL {
        if let Some(value) = load_dword_opt(key, action.registry_name())? {
            configured = true;
            bindings.set(
                action,
                decode_binding(value)
                    .ok_or_else(|| invalid_data("Saved mouse binding is not a valid gesture."))?,
            );
        }
    }
    // Persist the inherited table so the retired option is read exactly once.
    if !configured && load_ignore_middle_from(key)? {
        bindings.disable_middle_actions();
        save_bindings_to(key, &bindings)?;
    }
    if bindings.conflicts().is_empty() {
        let saved = load_dword(key, INTERVAL_NAME, system_interval())?;
        bindings.interval = bindings::validate_interval(saved).ok_or_else(|| {
            invalid_data("Saved double-click interval must be between 100 and 1000 milliseconds.")
        })?;
        Ok(bindings)
    } else {
        Err(invalid_data(
            "Saved mouse bindings conflict: two actions share a gesture on the same window part.",
        ))
    }
}

pub fn load_minimize_as_menu() -> io::Result<bool> {
    load_minimize_as_menu_from(SETTINGS_KEY)
}

pub fn save_minimize_as_menu(as_menu: bool) -> io::Result<()> {
    save_dword(SETTINGS_KEY, "MinimizeAsMenu", u32::from(as_menu))
}

fn load_minimize_as_menu_from(key: &str) -> io::Result<bool> {
    match load_dword(key, "MinimizeAsMenu", 0)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Saved minimize as menu setting must be 0 or 1.",
        )),
    }
}

fn load_ignore_middle_from(key: &str) -> io::Result<bool> {
    // The option itself was replaced by the gesture table; it is read once so a user
    // who relied on it keeps its effect (see load_bindings_from).
    match load_dword(key, "IgnoreMiddleMouseButton", 0)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Saved ignore middle mouse button setting must be 0 or 1.",
        )),
    }
}

fn load_from(key: &str) -> io::Result<u32> {
    let percent = load_dword(key, "Transparency", 50)?;
    if percent <= 100 && percent.is_multiple_of(10) {
        Ok(percent)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Saved transparency must be between 0 and 100 in steps of 10.",
        ))
    }
}

fn load_dword(key: &str, name: &str, default: u32) -> io::Result<u32> {
    Ok(load_dword_opt(key, name)?.unwrap_or(default))
}

/// `Ok(None)` when the value does not exist, which lets callers tell a never-configured
/// setting apart from one that was saved as zero.
fn load_dword_opt(key: &str, name: &str) -> io::Result<Option<u32>> {
    let key: Vec<u16> = key.encode_utf16().chain(Some(0)).collect();
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let mut value = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: strings are terminated and the DWORD buffer and size are writable.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut bytes,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(None),
        ERROR_SUCCESS => Ok(Some(value)),
        _ => Err(io::Error::from_raw_os_error(status as i32)),
    }
}

fn save_to(key: &str, percent: u32) -> io::Result<()> {
    if percent > 100 || !percent.is_multiple_of(10) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Transparency must be between 0 and 100 in steps of 10.",
        ));
    }
    save_dword(key, "Transparency", percent)
}

fn save_dword(key: &str, name: &str, value: u32) -> io::Result<()> {
    let key: Vec<u16> = key.encode_utf16().chain(Some(0)).collect();
    let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let mut handle = null_mut();
    // SAFETY: strings and DWORD data are valid for these synchronous calls;
    // the created registry handle is closed after writing.
    let status = unsafe {
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            0,
            null_mut(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            std::ptr::null(),
            &mut handle,
            null_mut(),
        );
        if status != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(status as i32));
        }
        let status = RegSetValueExW(
            handle,
            name.as_ptr(),
            0,
            REG_DWORD,
            (&value as *const u32).cast(),
            size_of::<u32>() as u32,
        );
        RegCloseKey(handle);
        status
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

#[cfg(test)]
#[test]
fn transparency_setting_round_trip() {
    // Never change the user's real settings during tests.
    let key = format!(
        "Software\\WinRoll RS Transparency Test {}",
        std::process::id()
    );
    let wide_key: Vec<u16> = key.encode_utf16().chain(Some(0)).collect();
    let result = (|| -> io::Result<()> {
        assert_eq!(load_from(&key)?, 50);
        assert_eq!(load_language_from(&key)?, 0);
        for (language, _) in crate::localization::choices() {
            save_dword(&key, "Language", language)?;
            assert_eq!(load_language_from(&key)?, language);
        }
        save_dword(&key, "Language", u32::MAX)?;
        assert_eq!(load_language_from(&key)?, 1);
        assert_eq!(normalize_preference(u32::MAX), 1);
        assert!(!load_minimize_as_menu_from(&key)?);
        assert!(load_sound_enabled_from(&key)?);
        for enabled in [false, true] {
            save_dword(&key, "SoundEnabled", u32::from(enabled))?;
            assert_eq!(load_sound_enabled_from(&key)?, enabled);
        }
        for invalid in [2, u32::MAX] {
            save_dword(&key, "SoundEnabled", invalid)?;
            assert_eq!(
                load_sound_enabled_from(&key).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
        for as_menu in [true, false] {
            save_dword(&key, "MinimizeAsMenu", u32::from(as_menu))?;
            assert_eq!(load_minimize_as_menu_from(&key)?, as_menu);
        }
        save_dword(&key, "MinimizeAsMenu", 2)?;
        assert_eq!(
            load_minimize_as_menu_from(&key).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert!(!load_ignore_middle_from(&key)?);
        for ignore in [true, false] {
            save_dword(&key, "IgnoreMiddleMouseButton", u32::from(ignore))?;
            assert_eq!(load_ignore_middle_from(&key)?, ignore);
        }
        for invalid in [2, u32::MAX] {
            save_dword(&key, "IgnoreMiddleMouseButton", invalid)?;
            assert_eq!(
                load_ignore_middle_from(&key).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
        // A gesture table that was never saved falls back to the defaults, with the
        // window taken from the Windows double-click speed.
        save_dword(&key, "IgnoreMiddleMouseButton", 0)?;
        let mut defaults = Bindings::defaults();
        defaults.interval = system_interval();
        assert_eq!(load_bindings_from(&key)?, defaults);
        assert_eq!(load_dword_opt(&key, "BindRoll")?, None);
        // ...unless the retired "ignore middle mouse button" option was on, in which
        // case its effect is inherited once and persisted as disabled gestures.
        let legacy = {
            let mut legacy = defaults;
            legacy.disable_middle_actions();
            legacy
        };
        save_dword(&key, "IgnoreMiddleMouseButton", 1)?;
        assert_eq!(load_bindings_from(&key)?, legacy);
        assert_eq!(load_dword_opt(&key, "BindTransparency")?, Some(0));
        save_dword(&key, "IgnoreMiddleMouseButton", 0)?;
        assert_eq!(load_bindings_from(&key)?, legacy);
        // Every gesture round-trips, and unconfigured actions keep their defaults.
        let custom = bindings::Gesture {
            button: bindings::Button::Back,
            click: bindings::Click::Double,
            modifier: bindings::Modifier::Ctrl,
        };
        let mut table = legacy;
        table.set(Action::Roll, Some(custom));
        table.interval = 450;
        save_bindings_to(&key, &table)?;
        assert_eq!(load_bindings_from(&key)?.interval, system_interval());
        save_dword(&key, "DoubleClickInterval", table.interval)?;
        assert_eq!(load_bindings_from(&key)?, table);
        save_dword(&key, "DoubleClickInterval", Bindings::MAX_INTERVAL)?;
        assert_eq!(load_bindings_from(&key)?.interval, Bindings::MAX_INTERVAL);
        save_dword(&key, "DoubleClickInterval", Bindings::MIN_INTERVAL)?;
        assert_eq!(load_bindings_from(&key)?.interval, Bindings::MIN_INTERVAL);
        // Corrupted encodings, colliding gestures and out-of-range intervals are
        // reported instead of silently replaced.
        assert_eq!(
            save_interval(Bindings::MIN_INTERVAL - 1)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(
            save_interval(Bindings::MAX_INTERVAL + 1)
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidInput
        );
        save_dword(&key, "BindRoll", 3)?;
        assert_eq!(
            load_bindings_from(&key).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        let shared = bindings::Gesture {
            button: bindings::Button::Right,
            click: bindings::Click::Single,
            modifier: bindings::Modifier::None,
        };
        save_dword(&key, "BindRoll", encode_binding(Some(shared)))?;
        save_dword(&key, "BindTransparency", encode_binding(Some(shared)))?;
        assert_eq!(
            load_bindings_from(&key).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        save_dword(&key, "BindTransparency", encode_binding(None))?;
        table.set(Action::Roll, Some(shared));
        save_dword(&key, "DoubleClickInterval", 5)?;
        assert_eq!(
            load_bindings_from(&key).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        save_dword(&key, "DoubleClickInterval", table.interval)?;
        assert_eq!(load_bindings_from(&key)?, table);
        for percent in (0..=100).step_by(10) {
            save_to(&key, percent)?;
            assert_eq!(load_from(&key)?, percent);
        }
        for percent in [1, 99, 101, u32::MAX] {
            assert_eq!(
                save_to(&key, percent).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
        assert_eq!(load_from(&key)?, 100);
        Ok(())
    })();
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide_key.as_ptr()) };
    result.unwrap();
}
