fn main() {
    // include_dir sees edits but not added or deleted files on stable
    println!("cargo:rerun-if-changed=lua/stock");
}
