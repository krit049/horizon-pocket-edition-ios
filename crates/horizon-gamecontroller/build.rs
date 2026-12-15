fn main() {
    println!("cargo:rustc-check-cfg=cfg(starling_jvm)");
    println!("cargo:rerun-if-env-changed=STARLING_JVM_HOME");
    println!("cargo:rerun-if-env-changed=STARLING_JNI_INCLUDE");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        if let Some(home) = std::env::var_os("STARLING_JVM_HOME") {
            let home = std::path::PathBuf::from(home);
            assert!(home.is_absolute() && home.join("lib/zero/libjvm.dylib").is_file());
            let include = std::path::PathBuf::from(std::env::var_os("STARLING_JNI_INCLUDE").expect("JDK include directory"));
            println!("cargo:rerun-if-changed=src/jvm_probe.m");
            cc::Build::new().file("src/jvm_probe.m").include(&include).include(include.join("darwin"))
                .flag("-fobjc-arc").compile("starling_jvm_probe");
            println!("cargo:rustc-cfg=starling_jvm");
        }
        println!("cargo:rerun-if-changed=src/pocket.m");
        cc::Build::new().file("src/pocket.m").flag("-fobjc-arc").flag("-fblocks").compile("pocket_ui");
        for framework in ["UIKit", "ImageIO", "AVFoundation", "QuartzCore", "Metal"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
