//! API Key 的本地加密存储。
//!
//! Windows 上使用 DPAPI（CryptProtectData），密文只能由当前 Windows 用户在同一台机器上解密；
//! 密钥不会以明文落盘，也不会回传给前端界面。

#[cfg(target_os = "windows")]
mod imp {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    use std::ffi::c_void;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *mut c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hmem: *mut c_void) -> *mut c_void;
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;

    pub fn encrypt(plain: &str) -> Result<String, String> {
        let input = DataBlob {
            cb_data: plain.len() as u32,
            pb_data: plain.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return Err("调用系统加密接口失败，API Key 未保存".to_string());
        }
        let bytes =
            unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) }.to_vec();
        unsafe {
            LocalFree(output.pb_data as *mut c_void);
        }
        Ok(STANDARD.encode(bytes))
    }

    pub fn decrypt(encoded: &str) -> Result<String, String> {
        let raw = STANDARD
            .decode(encoded.trim())
            .map_err(|_| "已保存的 API Key 格式异常".to_string())?;
        let input = DataBlob {
            cb_data: raw.len() as u32,
            pb_data: raw.as_ptr() as *mut u8,
        };
        let mut output = DataBlob {
            cb_data: 0,
            pb_data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return Err("无法解密已保存的 API Key，请重新填写".to_string());
        }
        let bytes =
            unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) }.to_vec();
        unsafe {
            LocalFree(output.pb_data as *mut c_void);
        }
        String::from_utf8(bytes).map_err(|_| "已保存的 API Key 内容异常".to_string())
    }
}

// 非 Windows 平台仅用于开发调试：不做加密。当前产品只面向 Windows。
#[cfg(not(target_os = "windows"))]
mod imp {
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;

    pub fn encrypt(plain: &str) -> Result<String, String> {
        Ok(STANDARD.encode(plain.as_bytes()))
    }

    pub fn decrypt(encoded: &str) -> Result<String, String> {
        let raw = STANDARD
            .decode(encoded.trim())
            .map_err(|_| "已保存的 API Key 格式异常".to_string())?;
        String::from_utf8(raw).map_err(|_| "已保存的 API Key 内容异常".to_string())
    }
}

pub use imp::{decrypt, encrypt};
