fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        println!("cargo:rerun-if-changed=src/pocket.m");
        cc::Build::new().file("src/pocket.m").flag("-fobjc-arc").flag("-fblocks").compile("pocket_ui");
        for framework in ["UIKit", "ImageIO", "AVFoundation", "QuartzCore", "Metal"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
}
