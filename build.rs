use ::std::{env, fs::File, io::Write, path::PathBuf};

macro_rules! linker_script {
    ($out_dir:expr, $file_name:expr, $relative_path:expr) => {
        File::create($out_dir.join($file_name))
            .unwrap()
            .write_all(include_bytes!($relative_path))
            .unwrap();

        println!(concat!("cargo:rerun-if-changed=", $relative_path));
    };
}

fn main() {
    let out_dir: PathBuf = env::var_os("OUT_DIR").unwrap().into();
    println!("cargo:rustc-link-search={}", out_dir.display());

    linker_script!(out_dir, "memory.x", "./memory.x");
}
