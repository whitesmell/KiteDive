use serde_json::Value;
use std::ffi::{c_char, c_void, CStr, CString};

extern "C" {
    fn od_call(data: *const c_char) -> *mut c_char;
    fn od_free(p: *mut c_char);
    fn od_init(p: *mut c_void);
}
pub fn setup(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    unsafe {
        od_init(window.ns_window()?);
    }
    Ok(())
}

// A single narrow native boundary. These functions are never exported as WebView commands.
pub fn call(arg: Value) -> Result<Value, String> {
    let msg = CString::new(arg.to_string()).map_err(|_| "参数编码失败")?;
    let result = unsafe {
        let ptr = od_call(msg.as_ptr());
        if ptr.is_null() {
            return Err("系统未返回结果".into());
        }
        let value = serde_json::from_slice::<Value>(CStr::from_ptr(ptr).to_bytes());
        od_free(ptr);
        value.map_err(|_| "系统返回内容无效")?
    };
    if let Some(why) = result["error"].as_str() {
        return Err(why.into());
    }
    Ok(result)
}
pub async fn run(value: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || match value["op"].as_str() {
        Some("musicLocate" | "musicClock") => crate::vision::recognize(value),
        _ => call(value),
    })
        .await
        .map_err(|_| "无法调用系统服务")?
}
