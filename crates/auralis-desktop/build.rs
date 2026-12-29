fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/main.slint", config).expect("erro na interface .slint");

    #[cfg(windows)] // o winresource só existe no Windows
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=assets/prelude.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/prelude.ico")
            .set("ProductName", "Prelude Player")
            .set("FileDescription", "Prelude Player")
            .compile()
            .expect("erro ao gravar o ícone no executável");
    }
}
