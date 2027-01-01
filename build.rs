fn main() {
    println!("cargo:rerun-if-changed=res");
    for name in ["LUCID_CLIENT_ID", "LUCID_UPDATE_URL"] { println!("cargo:rerun-if-env-changed={name}"); }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("res/lucid.rc", embed_resource::NONE);
    }
}
