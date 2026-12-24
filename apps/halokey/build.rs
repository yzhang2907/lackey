fn main() {
    // Recompile when the front-end output changes too: generate_context! packs ui/dist into the
    // binary at compile time, and tauri_build itself does not track that directory.
    println!("cargo:rerun-if-changed=../../ui/dist");
    // The default feature custom-protocol embeds ui/dist; when the directory is missing, tauri's
    // panic is hard to read, so say it plainly here first.
    if cfg!(feature = "custom-protocol")
        && !std::path::Path::new("../../ui/dist/index.html").exists()
    {
        panic!(
            "ui/dist does not exist: run `cd ui && npm install && npm run build` first, \
             or use `cargo run -p halokey-app --no-default-features` during development (loads the Vite dev server)."
        );
    }
    tauri_build::build()
}
