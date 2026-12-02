fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/icon.ico");

        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "ex-icon-changer");
        res.set("FileDescription", "Windows per-extension file icon changer");
        res.set("LegalCopyright", "MIT License");
        res.set("OriginalFilename", "ex-icon-changer.exe");
        res.compile()
            .expect("failed to compile Windows resources (is rc.exe available?)");
    }
}
