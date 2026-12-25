#[cfg(windows)]
const RUN_KEY_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const RUN_VALUE_NAME: &str = "ear-pc";

pub fn is_enabled() -> bool {
    #[cfg(windows)]
    {
        win32::is_enabled()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn set_enabled(enable: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        win32::set_enabled(enable)
    }
    #[cfg(not(windows))]
    {
        let _ = enable;
        Err("Startup registration is only supported on Windows".to_string())
    }
}

#[cfg(windows)]
mod win32 {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
    };

    use super::{RUN_KEY_SUBKEY, RUN_VALUE_NAME};

    pub fn is_enabled() -> bool {
        let subkey = HSTRING::from(RUN_KEY_SUBKEY);
        let value_name = HSTRING::from(RUN_VALUE_NAME);
        let mut hkey = HKEY::default();

        unsafe {
            let status = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            );
            if status.is_err() {
                return false;
            }

            let mut data_len: u32 = 0;
            let exists = RegQueryValueExW(
                hkey,
                PCWSTR(value_name.as_ptr()),
                None,
                None,
                None,
                Some(&mut data_len),
            )
            .is_ok();

            let _ = RegCloseKey(hkey);
            exists
        }
    }

    pub fn set_enabled(enable: bool) -> Result<(), String> {
        let subkey = HSTRING::from(RUN_KEY_SUBKEY);
        let value_name = HSTRING::from(RUN_VALUE_NAME);
        let mut hkey = HKEY::default();

        unsafe {
            let status = RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(subkey.as_ptr()),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            );
            if status.is_err() {
                return Err(format!(
                    "Failed to open Run registry key: {}",
                    status.to_hresult()
                ));
            }

            let result = if enable {
                match std::env::current_exe() {
                    Ok(exe_path) => {
                        let quoted = format!("\"{}\" --minimized", exe_path.display());
                        let utf16: Vec<u16> = quoted.encode_utf16().chain(Some(0)).collect();
                        let bytes = std::slice::from_raw_parts(
                            utf16.as_ptr() as *const u8,
                            utf16.len() * 2,
                        );
                        let write_status = RegSetValueExW(
                            hkey,
                            PCWSTR(value_name.as_ptr()),
                            0,
                            REG_SZ,
                            Some(bytes),
                        );
                        if write_status.is_ok() {
                            Ok(())
                        } else {
                            Err(format!(
                                "Failed to write Run registry value: {}",
                                write_status.to_hresult()
                            ))
                        }
                    }
                    Err(e) => Err(format!("Failed to resolve current executable path: {e}")),
                }
            } else {
                let del_status = RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr()));
                if del_status.is_ok() || del_status == ERROR_FILE_NOT_FOUND {
                    Ok(())
                } else {
                    Err(format!(
                        "Failed to delete Run registry value: {}",
                        del_status.to_hresult()
                    ))
                }
            };

            let _ = RegCloseKey(hkey);
            result
        }
    }
}
