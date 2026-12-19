fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/app.ico");
        println!("cargo:rerun-if-changed=assets/inactive.ico");
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("assets/app.ico")
            .set_icon_with_id("assets/inactive.ico", "2");
        resource
            .compile()
            .expect("failed to compile Windows resources");
    }
}
