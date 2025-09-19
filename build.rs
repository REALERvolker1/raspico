use ::std::{env, fs::File, io::Write, path::PathBuf};

fn main() {
    let out_dir: PathBuf = env::var_os("OUT_DIR").unwrap().into();
    println!("cargo:rustc-link-search={}", out_dir.display());

    File::create(out_dir.join("memory.x"))
        .unwrap()
        .write_all(include_bytes!("memory.x"))
        .unwrap();

    println!("cargo:rerun-if-changed=memory.x");
}
