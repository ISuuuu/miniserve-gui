fn main() {
    println!("cargo:rerun-if-changed=../../packaging/icons/icon.ico");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../packaging/icons/icon.ico");
        res.set("ProductName", "miniserve-gui");
        res.set(
            "FileDescription",
            "A lightweight cross-platform file sharing GUI for miniserve",
        );
        res.compile().expect("failed to embed Windows resources");
    }
}
