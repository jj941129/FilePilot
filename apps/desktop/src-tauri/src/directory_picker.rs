#[cfg(windows)]
pub fn pick_directories(allow_multiple: bool, owner: Option<isize>) -> Result<Vec<String>, String> {
    std::thread::spawn(move || pick_on_current_thread(allow_multiple, owner))
        .join()
        .map_err(|_| "目录选择窗口意外关闭，请重试。".to_string())?
}

#[cfg(windows)]
fn pick_on_current_thread(
    allow_multiple: bool,
    owner: Option<isize>,
) -> Result<Vec<String>, String> {
    use windows::{
        core::{w, HRESULT},
        Win32::{
            Foundation::HWND,
            System::Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
                COINIT_APARTMENTTHREADED,
            },
            UI::Shell::{
                FileOpenDialog, IFileOpenDialog, FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM,
                FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
            },
        },
    };

    struct ComGuard;

    impl Drop for ComGuard {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|error| format!("初始化目录选择窗口失败：{error}"))?;
        let _guard = ComGuard;
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)
            .map_err(|error| format!("创建目录选择窗口失败：{error}"))?;
        let mut options = FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM;
        if allow_multiple {
            options |= FOS_ALLOWMULTISELECT;
            dialog
                .SetTitle(w!("选择一个或多个来源文件夹"))
                .map_err(|error| error.to_string())?;
        } else {
            dialog
                .SetTitle(w!("选择统一输出文件夹"))
                .map_err(|error| error.to_string())?;
        }
        dialog
            .SetOptions(options)
            .map_err(|error| format!("配置目录选择窗口失败：{error}"))?;
        let owner = owner.map(|handle| HWND(handle as *mut core::ffi::c_void));
        if let Err(error) = dialog.Show(owner) {
            if error.code() == HRESULT(0x800704C7_u32 as i32) {
                return Ok(Vec::new());
            }
            return Err(format!("打开目录选择窗口失败：{error}"));
        }
        let results = dialog
            .GetResults()
            .map_err(|error| format!("读取所选目录失败：{error}"))?;
        let count = results.GetCount().map_err(|error| error.to_string())?;
        let mut paths = Vec::with_capacity(count as usize);
        for index in 0..count {
            let item = results
                .GetItemAt(index)
                .map_err(|error| error.to_string())?;
            let display_name = item
                .GetDisplayName(SIGDN_FILESYSPATH)
                .map_err(|error| error.to_string())?;
            let mut length = 0;
            while *display_name.0.add(length) != 0 {
                length += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(display_name.0, length));
            CoTaskMemFree(Some(display_name.0.cast()));
            paths.push(path);
        }
        Ok(paths)
    }
}

#[cfg(not(windows))]
pub fn pick_directories(
    _allow_multiple: bool,
    _owner: Option<isize>,
) -> Result<Vec<String>, String> {
    Err("原生目录选择窗口目前仅支持 Windows。".into())
}
