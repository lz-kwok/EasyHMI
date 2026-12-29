fn main() {
    // LVGL Linux DRM driver (Dumb Buffer backend) uses libdrm.
    println!("cargo:rerun-if-env-changed=EASYHMI_SYSROOT");
    let sysroot = std::env::var("EASYHMI_SYSROOT").unwrap_or_else(|_| {
        "/opt/arm-buildroot-linux-gnueabihf_sdk-buildroot/arm-buildroot-linux-gnueabihf/sysroot"
            .to_string()
    });
    println!("cargo:rustc-link-search=native={sysroot}/usr/lib");
    println!("cargo:rustc-link-arg=-ldrm");
}
