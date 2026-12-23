use crate::{AppDiagnostics, CommandError};

fn command_error(
    diagnostics: &AppDiagnostics,
    message: &'static str,
    detail: String,
) -> CommandError {
    log::error!(target: "filepilot::preferences", "{detail}");
    CommandError {
        code: "PREFERENCES_FAILED",
        message,
        detail,
        log_path: diagnostics.log_path.display().to_string(),
    }
}

#[tauri::command]
pub fn auto_launch_enabled(
    diagnostics: tauri::State<'_, AppDiagnostics>,
) -> Result<bool, CommandError> {
    platform::is_enabled().map_err(|error| {
        command_error(
            &diagnostics,
            "无法读取开机启动设置，请查看日志后重试。",
            error,
        )
    })
}

#[tauri::command]
pub fn set_auto_launch(
    enabled: bool,
    diagnostics: tauri::State<'_, AppDiagnostics>,
) -> Result<bool, CommandError> {
    set_and_verify(enabled).map_err(|error| {
        command_error(
            &diagnostics,
            "无法更改开机启动设置，请检查系统权限后重试。",
            error,
        )
    })
}

fn set_and_verify(enabled: bool) -> Result<bool, String> {
    platform::set_enabled(enabled)?;
    let actual = platform::is_enabled()?;
    if actual != enabled {
        return Err("Windows startup setting verification failed.".into());
    }
    log::info!(target: "filepilot::preferences", "automatic launch {}", if enabled { "enabled" } else { "disabled" });
    Ok(actual)
}

#[cfg(windows)]
mod platform {
    use std::{
        ffi::{OsStr, OsString},
        iter,
        mem::size_of,
        os::windows::ffi::OsStrExt,
        path::Path,
        slice,
    };
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR},
            System::Registry::{
                RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
                RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE,
                REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_SZ,
            },
        },
    };

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "FilePilot";

    struct RunKey(HKEY);

    impl Drop for RunKey {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn wide(value: &str) -> Vec<u16> {
        OsStr::new(value)
            .encode_wide()
            .chain(iter::once(0))
            .collect()
    }

    fn status_error(operation: &str, status: WIN32_ERROR) -> String {
        format!("{operation} failed with Windows error {}", status.0)
    }

    fn open_run_key(access: REG_SAM_FLAGS) -> Result<Option<RunKey>, String> {
        let subkey = wide(RUN_KEY);
        let mut handle = HKEY::default();
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                None,
                access,
                &mut handle,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if status != ERROR_SUCCESS {
            return Err(status_error("RegOpenKeyExW", status));
        }
        Ok(Some(RunKey(handle)))
    }

    fn create_run_key() -> Result<RunKey, String> {
        let subkey = wide(RUN_KEY);
        let mut handle = HKEY::default();
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut handle,
                None,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(status_error("RegCreateKeyExW", status));
        }
        Ok(RunKey(handle))
    }

    fn startup_command(path: &Path) -> OsString {
        let mut command = OsString::from("\u{22}");
        command.push(path.as_os_str());
        command.push("\u{22}");
        command
    }

    pub fn is_enabled() -> Result<bool, String> {
        let Some(key) = open_run_key(KEY_QUERY_VALUE)? else {
            return Ok(false);
        };
        let value_name = wide(VALUE_NAME);
        let mut byte_count = 0;
        let status = unsafe {
            RegQueryValueExW(
                key.0,
                PCWSTR(value_name.as_ptr()),
                None,
                None,
                None,
                Some(&mut byte_count),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        if status != ERROR_SUCCESS {
            return Err(status_error("RegQueryValueExW", status));
        }
        Ok(true)
    }

    pub fn set_enabled(enabled: bool) -> Result<(), String> {
        if !enabled {
            let Some(key) = open_run_key(KEY_SET_VALUE)? else {
                return Ok(());
            };
            let value_name = wide(VALUE_NAME);
            let status = unsafe { RegDeleteValueW(key.0, PCWSTR(value_name.as_ptr())) };
            if status != ERROR_SUCCESS && status != ERROR_FILE_NOT_FOUND {
                return Err(status_error("RegDeleteValueW", status));
            }
            return Ok(());
        }

        let key = create_run_key()?;
        let value_name = wide(VALUE_NAME);
        let executable = std::env::current_exe()
            .map_err(|error| format!("Cannot locate the running executable: {error}"))?;
        let command = startup_command(&executable);
        let command: Vec<u16> = command.encode_wide().chain(iter::once(0)).collect();
        let bytes = unsafe {
            slice::from_raw_parts(
                command.as_ptr().cast::<u8>(),
                command.len() * size_of::<u16>(),
            )
        };
        let status = unsafe {
            RegSetValueExW(
                key.0,
                PCWSTR(value_name.as_ptr()),
                None,
                REG_SZ,
                Some(bytes),
            )
        };
        if status != ERROR_SUCCESS {
            return Err(status_error("RegSetValueExW", status));
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn startup_command_quotes_the_executable_path() {
            let command = startup_command(Path::new(r"C:\Program Files\FilePilot\FilePilot.exe"));
            assert_eq!(
                command.to_string_lossy(),
                "\u{22}C:\\Program Files\\FilePilot\\FilePilot.exe\u{22}"
            );
        }
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn is_enabled() -> Result<bool, String> {
        Err("Automatic launch settings are only available on Windows.".into())
    }

    pub fn set_enabled(_enabled: bool) -> Result<(), String> {
        Err("Automatic launch settings are only available on Windows.".into())
    }
}
