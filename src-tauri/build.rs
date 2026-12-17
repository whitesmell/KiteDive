fn main() {
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=native/Desktop.m");
        println!("cargo:rerun-if-changed=native/Music.inc");
        println!("cargo:rerun-if-changed=native/Browser.inc");
        println!("cargo:rerun-if-changed=native/WebDocument.inc");
        cc::Build::new()
            .file("native/Desktop.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .flag("-Wno-unused-parameter")
            .flag("-mmacosx-version-min=14.0")
            .compile("desktop");
        for framework in [
            "AppKit",
            "UniformTypeIdentifiers",
            "QuartzCore",
            "ApplicationServices",
            "ScreenCaptureKit",
            "Security",
            "AVFoundation",
            "Speech",
            "Carbon",
            "CoreMedia",
            "CoreImage",
            "Vision",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    let manifest = tauri_build::AppManifest::new().commands(&["request"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest)).unwrap();
}
