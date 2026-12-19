use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn collect(root: &Path, dir: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            collect(root, &path, files);
        } else if entry.file_type().unwrap().is_file() {
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            files.push(format!(
                "({name:?},include_bytes!({:?}))",
                path.canonicalize().unwrap()
            ));
        }
    }
}
fn main() {
    let root = Path::new("frontend/dist");
    // A source checkout builds from the lockfile. Published crates ship dist only.
    if Path::new("frontend/src").exists() {
        for input in [
            "src",
            "index.html",
            "build.mjs",
            "plant.mjs",
            "vite.config.ts",
            "package.json",
            "package-lock.json",
        ] {
            println!("cargo:rerun-if-changed=frontend/{input}");
        }
        if !Path::new("frontend/node_modules/.bin/vite").exists() {
            assert!(
                Command::new("npm")
                    .args(["ci", "--ignore-scripts"])
                    .current_dir("frontend")
                    .status()
                    .expect("install Node and npm to build MimePad from source")
                    .success()
            );
        }
        assert!(
            Command::new("npm")
                .args(["run", "build"])
                .current_dir("frontend")
                .status()
                .unwrap()
                .success(),
            "frontend build failed"
        );
    } else {
        println!("cargo:rerun-if-changed=frontend/dist");
    }
    assert!(
        root.join("index.html").is_file(),
        "missing production frontend"
    );
    let mut files = vec![];
    collect(root, root, &mut files);
    files.sort();
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("assets.rs");
    fs::write(output, format!("&[{}]", files.join(",\n"))).unwrap();
}
