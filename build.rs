//! Build script that embeds the FerriVault application icon and version metadata
//! into Windows executables (`ferrivault.exe`).

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/icon.ico");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icons/icon.ico");
        res.set("ProductName", "FerriVault");
        res.set(
            "FileDescription",
            "FerriVault — Pure-Rust Bitwarden, Vaultwarden & KeePass Client",
        );
        if let Err(err) = res.compile() {
            eprintln!("cargo:warning=Failed to embed Windows icon resource: {err}");
        }
    }
}
