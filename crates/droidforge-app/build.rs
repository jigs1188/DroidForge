fn main() {
    embed_resource::compile("icon.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("failed to embed DroidForge icon resource");
    println!("cargo:rerun-if-changed=icon.rc");
    println!("cargo:rerun-if-changed=icon.ico");
}