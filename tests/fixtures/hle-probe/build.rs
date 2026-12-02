fn main() {
    println!("cargo:rustc-link-arg-cdylib=/DELAYLOAD:donnie-probe-delayed.dll");
    println!("cargo:rustc-link-lib=delayimp");
}
