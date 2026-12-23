fn main() {
    if let Err(err) = embed_resource::compile("icon.rc", embed_resource::NONE).manifest_optional() {
        panic!("failed to embed DroidForge icon resource: {err}");
    }
    println!("cargo:rerun-if-changed=icon.rc");
    println!("cargo:rerun-if-changed=icon.ico");
}
