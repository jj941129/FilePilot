use std::path::Path;

#[cfg(windows)]
pub fn reveal_file(path: &Path) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg("/select,")
        .arg(shell_path(path))
        .spawn()
        .map_err(|error| format!("无法打开文件所在文件夹：{error}"))?;
    Ok(())
}

#[cfg(windows)]
pub fn recycle_file(path: &Path, owner: Option<isize>) -> Result<(), String> {
    use std::{iter, os::windows::ffi::OsStrExt};
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::HWND,
            UI::Shell::{
                SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
                FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW,
            },
        },
    };

    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| format!("无法读取待删除文件信息：{error}"))?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err("待删除路径已不是普通文件，已阻止操作。".into());
    }
    let path = shell_path(path);
    let wide: Vec<u16> = std::ffi::OsStr::new(&path)
        .encode_wide()
        .chain(iter::once(0))
        .chain(iter::once(0))
        .collect();
    let flags =
        FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING;
    let mut operation = SHFILEOPSTRUCTW {
        hwnd: owner.map_or(HWND::default(), |handle| {
            HWND(handle as *mut core::ffi::c_void)
        }),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        fFlags: flags.0 as u16,
        ..Default::default()
    };
    let result = unsafe { SHFileOperationW(&mut operation) };
    if operation.fAnyOperationsAborted.as_bool() {
        return Err("Windows 回收站操作已取消。".into());
    }
    if result != 0 {
        return Err(format!("Windows 回收站操作失败，错误代码 {result}。"));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn reveal_file(_path: &Path) -> Result<(), String> {
    Err("打开所在文件夹目前仅支持 Windows。".into())
}

#[cfg(not(windows))]
pub fn recycle_file(_path: &Path, _owner: Option<isize>) -> Result<(), String> {
    Err("回收站清理目前仅支持 Windows。".into())
}

fn shell_path(path: &Path) -> String {
    let path = path.to_string_lossy();
    if let Some(path) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{path}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(&path).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::shell_path;
    use std::path::Path;

    #[test]
    fn converts_verbatim_paths_for_windows_shell() {
        assert_eq!(
            shell_path(Path::new(r"\\?\C:\Temp\a.txt")),
            r"C:\Temp\a.txt"
        );
        assert_eq!(
            shell_path(Path::new(r"\\?\UNC\server\share\a.txt")),
            r"\\server\share\a.txt"
        );
    }
}
