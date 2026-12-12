use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ,
};

const RUN_SUBKEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APP_VALUE_NAME: PCWSTR = w!("AuraWall");

pub fn is_autostart_enabled() -> bool {
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            RUN_SUBKEY,
            Some(0),
            KEY_QUERY_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }

        let mut data_len: u32 = 0;
        let status = RegQueryValueExW(
            hkey,
            APP_VALUE_NAME,
            None,
            None,
            None,
            Some(&mut data_len),
        );
        let _ = RegCloseKey(hkey);
        status.is_ok() && data_len > 2
    }
}

pub fn set_autostart(enable: bool) -> Result<(), String> {
    unsafe {
        let mut hkey = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            RUN_SUBKEY,
            Some(0),
            KEY_SET_VALUE | KEY_QUERY_VALUE,
            &mut hkey,
        )
        .ok()
        .map_err(|e| format!("无法打开注册表启动项: {e}"))?;

        let result = if enable {
            let exe = std::env::current_exe()
                .map_err(|e| format!("获取当前程序路径失败: {e}"))?;
            let command = format!("\"{}\" --autostart", exe.to_string_lossy());
            let wide: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
            let byte_slice =
                std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);

            RegSetValueExW(
                hkey,
                APP_VALUE_NAME,
                Some(0),
                REG_SZ,
                Some(byte_slice),
            )
            .ok()
            .map_err(|e| format!("写入开机自启注册表失败: {e}"))
        } else {
            let status = RegDeleteValueW(hkey, APP_VALUE_NAME);
            if status.is_ok() || status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!("移除开机自启项失败: {:?}", status))
            }
        };

        let _ = RegCloseKey(hkey);
        result
    }
}
