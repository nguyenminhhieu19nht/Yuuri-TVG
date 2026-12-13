fn main() {
    println!("cargo:rerun-if-changed=../../ui/yuuri.ico");
    winresource::WindowsResource::new()
        .set_icon("../../ui/yuuri.ico")
        .set("ProductName", "YuuriTVG")
        .set("FileDescription", "YuuriTVG")
        .compile()
        .expect("Windows icon resource");
}
