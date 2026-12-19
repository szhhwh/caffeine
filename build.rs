#[path = "src/icons/resources.rs"]
mod icons;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        for (id, path) in [
            (icons::APP, "src/icons/app.ico"),
            (icons::INACTIVE, "src/icons/inactive.ico"),
        ] {
            println!("cargo:rerun-if-changed={path}");
            resource.set_icon_with_id(path, &id.to_string());
        }
        resource
            .compile()
            .expect("failed to compile Windows resources");
    }
}
