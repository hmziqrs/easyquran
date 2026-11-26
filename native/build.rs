fn main() {
    // NSH discovers the asset list at compile time, including newly provisioned files.
    println!("cargo:rerun-if-changed=assets");
}
