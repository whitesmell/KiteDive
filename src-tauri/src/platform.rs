use serde_json::{json, Value};

#[cfg(target_os = "macos")]
use std::ffi::{c_char, c_void, CStr, CString};

/// Pure-Rust abstraction over the host desktop automation / capture bridge.
///
/// Business logic should depend on this trait (or the top-level facade functions
/// backed by [`default_platform`]) rather than calling OS-specific FFI directly.
#[allow(dead_code)]
pub trait DesktopPlatform: Send + Sync {
    /// Short identifier for the active platform backend (e.g. `"macos"`, `"windows"`).
    fn name(&self) -> &'static str;

    /// Execute a single JSON-encoded platform operation against the native bridge.
    fn call(&self, arg: Value) -> Result<Value, String>;

    fn info(&self) -> Result<Value, String> {
        self.call(json!({"op": "info"}))
    }

    fn list_windows(&self) -> Result<Value, String> {
        self.call(json!({"op": "list"}))
    }

    fn capture(&self, target: &Value, epoch: u64) -> Result<Value, String> {
        self.call(json!({"op": "capture", "target": target, "epoch": epoch}))
    }

    fn act(&self, req: &Value) -> Result<Value, String> {
        self.call(req.clone())
    }

    fn release_keys(&self, keys: &[&str]) -> Result<(), String> {
        self.call(json!({"op": "releaseKeys", "keys": keys}))?;
        Ok(())
    }
}

#[cfg(target_os = "macos")]
extern "C" {
    fn od_call(data: *const c_char) -> *mut c_char;
    fn od_free(p: *mut c_char);
    fn od_init(p: *mut c_void);
}

#[cfg(target_os = "macos")]
pub struct MacOsPlatform;

#[cfg(target_os = "macos")]
impl DesktopPlatform for MacOsPlatform {
    fn name(&self) -> &'static str {
        "macos"
    }

    fn call(&self, arg: Value) -> Result<Value, String> {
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
}

#[cfg(target_os = "windows")]
pub struct WindowsPlatform;

#[cfg(target_os = "windows")]
impl DesktopPlatform for WindowsPlatform {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn call(&self, _arg: Value) -> Result<Value, String> {
        Err("当前平台暂未实现原生桌面桥接".into())
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub struct UnsupportedPlatform;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
impl DesktopPlatform for UnsupportedPlatform {
    fn name(&self) -> &'static str {
        "unsupported"
    }

    fn call(&self, _arg: Value) -> Result<Value, String> {
        Err("当前平台暂未实现原生桌面桥接".into())
    }
}

/// Returns the default [`DesktopPlatform`] implementation for the current OS.
pub fn default_platform() -> &'static dyn DesktopPlatform {
    #[cfg(target_os = "macos")]
    {
        static PLATFORM: MacOsPlatform = MacOsPlatform;
        &PLATFORM
    }
    #[cfg(target_os = "windows")]
    {
        static PLATFORM: WindowsPlatform = WindowsPlatform;
        &PLATFORM
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        static PLATFORM: UnsupportedPlatform = UnsupportedPlatform;
        &PLATFORM
    }
}

pub fn setup(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    #[cfg(target_os = "macos")]
    unsafe {
        od_init(window.ns_window()?);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
    Ok(())
}

// A single narrow native boundary. These functions are never exported as WebView commands.
pub fn call(arg: Value) -> Result<Value, String> {
    default_platform().call(arg)
}

pub async fn run(value: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || match value["op"].as_str() {
        Some("musicLocate" | "musicClock") => crate::vision::recognize(value),
        _ => call(value),
    })
    .await
    .map_err(|_| "无法调用系统服务")?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockPlatform {
        calls: Mutex<Vec<Value>>,
        fail_with: Option<String>,
    }

    impl MockPlatform {
        fn new() -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                fail_with: None,
            }
        }

        fn failing(message: &str) -> Self {
            Self {
                calls: Mutex::new(Vec::new()),
                fail_with: Some(message.to_string()),
            }
        }

        fn recorded_calls(&self) -> Vec<Value> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl DesktopPlatform for MockPlatform {
        fn name(&self) -> &'static str {
            "mock"
        }

        fn call(&self, arg: Value) -> Result<Value, String> {
            self.calls.lock().unwrap().push(arg.clone());
            if let Some(err) = &self.fail_with {
                return Err(err.clone());
            }
            match arg["op"].as_str() {
                Some("info") => Ok(json!({"ok": true, "platform": "mock"})),
                Some("list") => Ok(json!({"windows": [{"id": 42, "title": "Demo"}]})),
                Some("capture") => Ok(json!({
                    "image": "base64-stub",
                    "epoch": arg["epoch"],
                    "target": arg["target"],
                })),
                Some("releaseKeys") => Ok(json!({"released": arg["keys"]})),
                _ => Ok(json!({"echo": arg})),
            }
        }
    }

    #[test]
    fn trait_convenience_methods_dispatch_without_ffi() {
        let mock = MockPlatform::new();
        let platform: &dyn DesktopPlatform = &mock;

        assert_eq!(platform.name(), "mock");

        let info = platform.info().expect("info should succeed");
        assert_eq!(info["ok"], true);
        assert_eq!(info["platform"], "mock");

        let list = platform.list_windows().expect("list_windows should succeed");
        assert_eq!(list["windows"][0]["id"], 42);

        let target = json!({"windowId": 42, "bundleId": "com.example.demo"});
        let cap = platform
            .capture(&target, 7)
            .expect("capture should succeed");
        assert_eq!(cap["epoch"], 7);
        assert_eq!(cap["target"], target);

        let action = json!({"op": "click", "x": 120, "y": 240});
        let acted = platform.act(&action).expect("act should succeed");
        assert_eq!(acted["echo"], action);

        platform
            .release_keys(&["shift", "command"])
            .expect("release_keys should succeed");

        let calls = mock.recorded_calls();
        assert_eq!(calls.len(), 5);
        assert_eq!(calls[0], json!({"op": "info"}));
        assert_eq!(calls[1], json!({"op": "list"}));
        assert_eq!(
            calls[2],
            json!({"op": "capture", "target": target, "epoch": 7})
        );
        assert_eq!(calls[3], action);
        assert_eq!(
            calls[4],
            json!({"op": "releaseKeys", "keys": ["shift", "command"]})
        );
    }

    #[test]
    fn trait_convenience_methods_propagate_errors() {
        let mock = MockPlatform::failing("模拟平台错误");
        let platform: &dyn DesktopPlatform = &mock;

        assert_eq!(platform.info().unwrap_err(), "模拟平台错误");
        assert_eq!(platform.list_windows().unwrap_err(), "模拟平台错误");
        assert_eq!(
            platform.capture(&json!({"windowId": 1}), 3).unwrap_err(),
            "模拟平台错误"
        );
        assert_eq!(
            platform.act(&json!({"op": "key", "key": "enter"})).unwrap_err(),
            "模拟平台错误"
        );
        assert_eq!(
            platform.release_keys(&["control"]).unwrap_err(),
            "模拟平台错误"
        );

        assert_eq!(mock.recorded_calls().len(), 5);
    }

    #[test]
    fn default_platform_matches_current_target_os() {
        let platform = default_platform();
        #[cfg(target_os = "macos")]
        assert_eq!(platform.name(), "macos");
        #[cfg(target_os = "windows")]
        assert_eq!(platform.name(), "windows");
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        assert_eq!(platform.name(), "unsupported");
    }
}
