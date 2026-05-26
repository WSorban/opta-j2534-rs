fn main() {
    // On 32-bit Windows (i686) the MSVC linker decorates stdcall symbols as
    // _PassThruOpen@8 in the DLL export table.  J2534 clients load functions
    // by plain name, so we must pass a DEF file to strip the decoration.
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86") {
        let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        let def = std::path::Path::new(&dir)
            .join("src")
            .join("j2534_0404.def");
        println!("cargo:rustc-cdylib-link-arg=/DEF:{}", def.display());
    }
}
