fn main() {
    winresource::WindowsResource::new()
        .set("ProductName", "voyager")
        .set_icon("voyager.ico")
        .set("FileDescription", "voyager")
        .compile()
        .unwrap();
}
