use super::model::DriveRecord;

#[cfg(windows)]
pub fn list_drives() -> Result<Vec<DriveRecord>, String> {
    use std::{iter, os::windows::ffi::OsStrExt};
    use windows::{
        core::PCWSTR,
        Win32::{
            Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives},
            System::WindowsProgramming::{DRIVE_FIXED, DRIVE_REMOTE, DRIVE_REMOVABLE},
        },
    };

    let mask = unsafe { GetLogicalDrives() };
    if mask == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    let mut drives = Vec::new();
    for index in 0..26 {
        if mask & (1 << index) == 0 {
            continue;
        }
        let letter = char::from(b'A' + index);
        let root_path = format!("{letter}:\\");
        let wide: Vec<u16> = std::ffi::OsStr::new(&root_path)
            .encode_wide()
            .chain(iter::once(0))
            .collect();
        let drive_type = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        let (label, kind) = match drive_type {
            DRIVE_FIXED => ("本地磁盘", "fixed"),
            DRIVE_REMOVABLE => ("可移动磁盘", "removable"),
            DRIVE_REMOTE => ("网络磁盘", "remote"),
            _ => continue,
        };
        let mut free_bytes = 0;
        let mut total_bytes = 0;
        unsafe {
            let _ = GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free_bytes),
                Some(&mut total_bytes),
                None,
            );
        }
        drives.push(DriveRecord {
            root_path,
            label: format!("{letter}: {label}"),
            kind: kind.into(),
            total_bytes,
            free_bytes,
        });
    }
    Ok(drives)
}

#[cfg(not(windows))]
pub fn list_drives() -> Result<Vec<DriveRecord>, String> {
    Ok(vec![DriveRecord {
        root_path: "/".into(),
        label: "/ 文件系统".into(),
        kind: "fixed".into(),
        total_bytes: 0,
        free_bytes: 0,
    }])
}
