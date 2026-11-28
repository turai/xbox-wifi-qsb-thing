use std::{
    env::var,
    fs::{read_to_string, write},
};

const HEADER_CONTENTS: &str = r"
        #include <libubus.h>
        #include <libubox/blobmsg.h>
        ";

fn main() {
    let is_mips_build = var("TARGET").unwrap().starts_with("mips");
    let out_dir = var("OUT_DIR").unwrap();
    let static_wrappers_src = format!("{out_dir}/static_wrappers.c");
    let bindings = bindgen::builder()
        .allowlist_item("ubus.*")
        .allowlist_item("uloop.*")
        .allowlist_item("blob_.*")
        .allowlist_item("blobmsg_.*")
        .generate_inline_functions(true)
        .wrap_static_fns(true)
        .wrap_static_fns_path(&static_wrappers_src)
        .header_contents("ubus.h", HEADER_CONTENTS)
        .generate()
        .expect("error generating ubus bindings");
    write(format!("{out_dir}/ubus.rs"), bindings.to_string()).unwrap();
    if is_mips_build {
        println!(
            "cargo:rustc-link-search=native={}/usr/lib",
            var("TARGET_DIR").unwrap()
        );
    } else {
        let nix_ubus_lib_dirs = var("NIX_UBUS_LIBRARY_DIRS").unwrap();
        for dir in nix_ubus_lib_dirs.split(";") {
            println!("cargo:rustc-link-search=native={dir}");
        }
    }
    println!("cargo:rustc-link-lib=ubox");
    println!("cargo:rustc-link-lib=ubus");
    let mut static_wrappers = read_to_string(&static_wrappers_src).unwrap();
    static_wrappers.insert_str(0, HEADER_CONTENTS);
    write(&static_wrappers_src, static_wrappers).unwrap();
    let target_dir = var("TARGET_DIR").unwrap();
    let target_usrinclude_dir = format!("{target_dir}/usr/include");
    let target_include_dir = format!("{target_dir}/include");
    let mut cc = cc::Build::new();
    cc.include(target_include_dir)
        .include(target_usrinclude_dir)
        .file(static_wrappers_src);
    if is_mips_build {
        cc.compiler(var("TARGET_CC_FOR_CCRS").unwrap());
    }
    cc.compile("static_wrappers");
}
