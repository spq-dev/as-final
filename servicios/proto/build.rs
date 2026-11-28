fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Evita depender de una instalación manual de protoc en Windows/Linux/macOS.
    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    // SAFETY: build.rs se ejecuta de forma single-threaded antes de compilar el crate.
    unsafe {
        std::env::set_var("PROTOC", protoc);
    }

    println!("cargo:rerun-if-changed=../../proto/biblioteca.proto");
    tonic_prost_build::configure()
        .build_client(true)
        .build_server(true)
        .compile_protos(&["../../proto/biblioteca.proto"], &["../../proto"])?;

    Ok(())
}
