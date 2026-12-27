fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent".into());
    slint_build::compile_with_config("ui/history.slint", config)
        .expect("failed to compile Slint UI");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=clipboard-net.rc");
        println!("cargo:rerun-if-changed=icons/icon.ico");
        embed_resource::compile("clipboard-net.rc", embed_resource::NONE)
            .manifest_required()
            .expect("failed to embed ClipboardNet icon");
    }
}
