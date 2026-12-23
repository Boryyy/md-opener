fn main() {
    println!("cargo:rerun-if-changed=assets/markdown.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/markdown.ico")
        .set("ProductName", "MD Opener")
        .set("FileDescription", "MD Opener")
        .compile()
        .expect("Could not embed the Windows icon");
}
