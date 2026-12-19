use crate::model;
use serde_json::{json, Value};
use std::path::Path;

fn perm_value(info: Option<&Value>, key: &str) -> Value {
    match info.and_then(|v| v.get(key)).and_then(Value::as_bool) {
        Some(flag) => json!(flag),
        None => json!("unknown"),
    }
}

fn check_local_models(exe_path: Option<&Path>) -> Value {
    let asr_binary = exe_path
        .map(|p| p.with_file_name("KiteDiveASR").is_file())
        .unwrap_or(false);
    let macos_dir = exe_path.and_then(Path::parent);
    let sensevoice_dir = macos_dir.map(|d| d.join("../Resources/sensevoice"));
    let sensevoice_model = sensevoice_dir
        .as_ref()
        .map(|d| d.join("model.int8.onnx").is_file())
        .unwrap_or(false);
    let sensevoice_tokens = sensevoice_dir
        .as_ref()
        .map(|d| d.join("tokens.txt").is_file())
        .unwrap_or(false);
    let silero_vad = sensevoice_dir
        .as_ref()
        .map(|d| d.join("silero_vad.onnx").is_file())
        .unwrap_or(false);
    let speech_gate_dylib = macos_dir
        .map(|d| d.join("../Frameworks/SpeechGate.dylib").is_file())
        .unwrap_or(false);

    json!({
        "asrBinary": asr_binary,
        "sensevoiceModel": sensevoice_model,
        "sensevoiceTokens": sensevoice_tokens,
        "sileroVad": silero_vad,
        "speechGateDylib": speech_gate_dylib,
        "ready": asr_binary && sensevoice_model && sensevoice_tokens
    })
}

fn collect_report_with_gateway(
    exe_path: Option<&Path>,
    native_info: Option<Value>,
    keychain_present: Option<bool>,
    endpoint_result: Result<String, String>,
    env_key_configured: bool,
) -> Value {
    let info_ref = native_info.as_ref();
    let permissions = json!({
        "screen": perm_value(info_ref, "screen"),
        "ax": perm_value(info_ref, "ax"),
        "mic": perm_value(info_ref, "mic"),
        "secureInput": perm_value(info_ref, "secureInput"),
    });

    let offline_voice = check_local_models(exe_path);

    let (endpoint, endpoint_error) = match endpoint_result {
        Ok(ep) => (json!(model::redact_str(&ep)), Value::Null),
        Err(err) => (Value::Null, json!(model::redact_str(&err))),
    };

    let cfg = model::runtime_config();
    let providers: Vec<Value> = model::list_providers()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "name": p.name,
                "baseUrl": model::redact_str(&p.base_url),
                "timeoutSecs": p.timeout_secs,
                "useSystemProxy": p.use_system_proxy,
            })
        })
        .collect();
    let mut gateway = json!({
        "endpoint": endpoint,
        "envKeyConfigured": env_key_configured,
        "keychainKeyConfigured": keychain_present,
        "timeoutSecs": cfg.timeout_secs.unwrap_or(30),
        "useSystemProxy": cfg.use_system_proxy.unwrap_or(true),
        "providers": providers,
        "roleBindings": cfg.role_bindings,
        "models": {
            "main": model::MAIN,
            "backup": model::BACKUP,
            "asr": model::active_asr_model(),
            "rank": model::active_rank_model(),
        }
    });
    if !endpoint_error.is_null() {
        gateway["endpointError"] = endpoint_error;
    }

    let report = json!({
        "mode": "read-only-offline",
        "permissions": permissions,
        "offlineVoice": offline_voice,
        "gateway": gateway,
    });

    model::redact_json(&report, 512)
}

pub fn collect_report(
    exe_path: Option<&Path>,
    native_info: Option<Value>,
    keychain_present: Option<bool>,
) -> Value {
    let endpoint_result = model::endpoint();
    let env_key_configured = match &endpoint_result {
        Ok(ep) => {
            model::env_key_applies_to(ep)
                && std::env::var("OPENAI_API_KEY")
                    .ok()
                    .is_some_and(|k| !k.trim().is_empty())
        }
        Err(_) => false,
    };
    collect_report_with_gateway(
        exe_path,
        native_info,
        keychain_present,
        endpoint_result,
        env_key_configured,
    )
}

fn fmt_status(v: &Value) -> &'static str {
    match v.as_bool() {
        Some(true) => "ok",
        Some(false) => "missing",
        None => "unknown",
    }
}

fn fmt_bool_opt(v: &Value) -> &'static str {
    match v.as_bool() {
        Some(true) => "configured",
        Some(false) => "not configured",
        None => "unknown",
    }
}

pub fn format_human(report: &Value) -> String {
    let perms = &report["permissions"];
    let voice = &report["offlineVoice"];
    let gw = &report["gateway"];
    let models = &gw["models"];

    let endpoint = gw["endpoint"]
        .as_str()
        .map(model::redact_str)
        .unwrap_or_else(|| {
            gw["endpointError"]
                .as_str()
                .map(|e| format!("invalid ({})", model::redact_str(e)))
                .unwrap_or_else(|| "unknown".into())
        });

    let secure_input = match perms["secureInput"].as_bool() {
        Some(true) => "active (blocked)",
        Some(false) => "inactive",
        None => "unknown",
    };

    let out = format!(
        "KiteDive Doctor (read-only, offline)\n\
         \n\
         [Permissions]\n\
         - Screen Recording : {}\n\
         - Accessibility    : {}\n\
         - Microphone       : {}\n\
         - Secure Input     : {}\n\
         \n\
         [Offline Voice / Local Models]\n\
         - Ready            : {}\n\
         - KiteDiveASR      : {}\n\
         - SenseVoice Model : {}\n\
         - SenseVoice Tokens: {}\n\
         - Silero VAD       : {}\n\
         - SpeechGate Dylib : {}\n\
         \n\
         [Gateway Config]\n\
         - Endpoint         : {}\n\
         - Env API Key      : {}\n\
         - Keychain API Key : {}\n\
         - Default Main     : {}\n\
         - Default Backup   : {}\n\
         - Default ASR      : {}\n",
        fmt_status(&perms["screen"]),
        fmt_status(&perms["ax"]),
        fmt_status(&perms["mic"]),
        secure_input,
        fmt_status(&voice["ready"]),
        fmt_status(&voice["asrBinary"]),
        fmt_status(&voice["sensevoiceModel"]),
        fmt_status(&voice["sensevoiceTokens"]),
        fmt_status(&voice["sileroVad"]),
        fmt_status(&voice["speechGateDylib"]),
        endpoint,
        fmt_bool_opt(&gw["envKeyConfigured"]),
        fmt_bool_opt(&gw["keychainKeyConfigured"]),
        models["main"].as_str().unwrap_or(model::MAIN),
        models["backup"].as_str().unwrap_or(model::BACKUP),
        models["asr"].as_str().unwrap_or(model::ASR),
    );

    model::redact_str(&out)
}

pub fn run() {
    let json_mode = std::env::args_os()
        .nth(2)
        .as_deref()
        == Some(std::ffi::OsStr::new("--json"));
    let exe_path = std::env::current_exe().ok();
    let native_info = crate::platform::call(json!({"op": "info"})).ok();
    let keychain_present = model::endpoint().ok().and_then(|base| {
        crate::platform::call(json!({"op": "key", "base": base}))
            .ok()
            .map(|v| v["key"].as_str().is_some_and(|k| !k.trim().is_empty()))
    });

    let report = collect_report(exe_path.as_deref(), native_info, keychain_present);
    if json_mode {
        let serialized = serde_json::to_string_pretty(&report)
            .unwrap_or_else(|_| "{}".into());
        println!("{}", model::redact_str(&serialized));
    } else {
        print!("{}", format_human(&report));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn offline_report_detects_missing_and_present_local_models() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!(
            "kitedive-doctor-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);

        let macos = root.join("Contents/MacOS");
        let sv = root.join("Contents/Resources/sensevoice");
        let fw = root.join("Contents/Frameworks");
        std::fs::create_dir_all(&macos).unwrap();
        let fake_exe = macos.join("KiteDive");
        std::fs::write(&fake_exe, b"").unwrap();

        // Missing all local model files + unavailable native_info
        let missing = collect_report(Some(&fake_exe), None, None);
        assert_eq!(missing["permissions"]["screen"], "unknown");
        assert_eq!(missing["permissions"]["ax"], "unknown");
        assert_eq!(missing["permissions"]["mic"], "unknown");
        assert_eq!(missing["permissions"]["secureInput"], "unknown");
        assert_eq!(missing["offlineVoice"]["asrBinary"], false);
        assert_eq!(missing["offlineVoice"]["sensevoiceModel"], false);
        assert_eq!(missing["offlineVoice"]["sensevoiceTokens"], false);
        assert_eq!(missing["offlineVoice"]["sileroVad"], false);
        assert_eq!(missing["offlineVoice"]["speechGateDylib"], false);
        assert_eq!(missing["offlineVoice"]["ready"], false);
        assert_eq!(missing["gateway"]["models"]["main"], model::MAIN);
        assert_eq!(missing["gateway"]["models"]["backup"], model::BACKUP);
        assert_eq!(missing["gateway"]["models"]["asr"], model::ASR);

        // Create all local model files + provide native_info
        std::fs::create_dir_all(&sv).unwrap();
        std::fs::create_dir_all(&fw).unwrap();
        std::fs::write(macos.join("KiteDiveASR"), b"bin").unwrap();
        std::fs::write(sv.join("model.int8.onnx"), b"model").unwrap();
        std::fs::write(sv.join("tokens.txt"), b"tokens").unwrap();
        std::fs::write(sv.join("silero_vad.onnx"), b"vad").unwrap();
        std::fs::write(fw.join("SpeechGate.dylib"), b"dylib").unwrap();

        let present = collect_report(
            Some(&fake_exe),
            Some(json!({
                "screen": true,
                "ax": true,
                "mic": false,
                "secureInput": false
            })),
            Some(true),
        );
        assert_eq!(present["permissions"]["screen"], true);
        assert_eq!(present["permissions"]["ax"], true);
        assert_eq!(present["permissions"]["mic"], false);
        assert_eq!(present["permissions"]["secureInput"], false);
        assert_eq!(present["offlineVoice"]["asrBinary"], true);
        assert_eq!(present["offlineVoice"]["sensevoiceModel"], true);
        assert_eq!(present["offlineVoice"]["sensevoiceTokens"], true);
        assert_eq!(present["offlineVoice"]["sileroVad"], true);
        assert_eq!(present["offlineVoice"]["speechGateDylib"], true);
        assert_eq!(present["offlineVoice"]["ready"], true);
        assert_eq!(present["gateway"]["keychainKeyConfigured"], true);

        let human = format_human(&present);
        assert!(human.contains("KiteDive Doctor"));
        assert!(human.contains("Screen Recording : ok"));
        assert!(human.contains("Microphone       : missing"));
        assert!(human.contains("Ready            : ok"));
        assert!(human.contains("Keychain API Key : configured"));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn zero_credential_guarantee_never_leaks_secrets() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let secret_key = "sk-live-secret1234567890";
        let secret_bearer = "Bearer eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTYifQ.sig987654";
        let secret_gh = "ghp_secretToken987654321";

        let report = collect_report_with_gateway(
            None,
            Some(json!({
                "screen": true,
                "ax": false,
                "mic": true,
                "secureInput": false,
                "extra": format!("{secret_key} {secret_bearer} {secret_gh} api_key=mysecretval")
            })),
            Some(true),
            Ok(format!(
                "https://gw.example.com/v1?api_key=leaked999 {secret_key} {secret_bearer}"
            )),
            true,
        );

        assert_eq!(report["gateway"]["envKeyConfigured"], true);
        assert_eq!(report["gateway"]["keychainKeyConfigured"], true);

        let report_json = serde_json::to_string(&report).unwrap();
        let human = format_human(&report);
        for output in [&report_json, &human] {
            assert!(!output.contains(secret_key), "leaked secret_key: {output}");
            assert!(!output.contains("secret123456"), "leaked secret fragment: {output}");
            assert!(!output.contains("eyJhbGciOiJIUzI1NiJ9"), "leaked jwt: {output}");
            assert!(!output.contains(secret_gh), "leaked gh token: {output}");
            assert!(!output.contains("mysecretval"), "leaked api_key: {output}");
            assert!(!output.contains("leaked999"), "leaked endpoint api_key: {output}");
        }

        // Also verify collect_report() public API never leaks secrets and exposes only booleans.
        let live_report = collect_report(
            None,
            Some(json!({
                "screen": true,
                "ax": true,
                "mic": true,
                "secureInput": false,
                "note": format!("{secret_key} {secret_bearer}")
            })),
            Some(false),
        );
        assert!(live_report["gateway"]["envKeyConfigured"].is_boolean());
        assert_eq!(live_report["gateway"]["keychainKeyConfigured"], false);
        let live_json = serde_json::to_string(&live_report).unwrap();
        let live_human = format_human(&live_report);
        for output in [&live_json, &live_human] {
            assert!(!output.contains(secret_key));
            assert!(!output.contains("eyJhbGciOiJIUzI1NiJ9"));
        }

        // Also verify format_human redacts even if a mutated report contains raw secrets.
        let mut tainted = report.clone();
        tainted["gateway"]["endpoint"] = json!(format!(
            "https://gw.example.com/v1?api_key=leaked999 {secret_key} {secret_bearer}"
        ));
        let sanitized_human = format_human(&tainted);
        assert!(!sanitized_human.contains(secret_key));
        assert!(!sanitized_human.contains("leaked999"));
        assert!(!sanitized_human.contains("eyJhbGciOiJIUzI1NiJ9"));
        assert!(sanitized_human.contains("[REDACTED]"));
    }
}
