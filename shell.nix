{
  pkgs ? import <nixpkgs> { },
}:
let
  sdk = pkgs.fetchurl {
    url = "https://downloads.openwrt.org/releases/25.12.6/targets/ath79/generic/openwrt-sdk-25.12.6-ath79-generic_gcc-14.3.0_musl.Linux-x86_64.tar.zst";
    sha256 = "941c19d4787944e569bc0ca7fb4b6d0f4387ba24d188900bf0ffb6787fee31c6";
  };
  sdk-packages = pkgs.lib.escapeShellArgs [
    "libubox"
    "ubus"
  ];
in
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [
    rustup
    gnumake
    git
    zstd
    gnutar
    gawk
    perl
    python3
    rsync
    unzip
    wget
    which
    file
    ncurses
    ncurses.dev
    pkg-config
    gettext
    getopt
    argp-standalone
    musl-fts
    musl-obstack
    gcc
    binutils
    glibc
  ];
  shellHook = ''
    export SDK="$PWD/.openwrt-sdk"
    export RUSTUP_HOME="$PWD/.rustup"
    if [ ! -d "$SDK" ]; then
      mkdir -p "$SDK"
      tar --zstd -xf ${sdk} -C "$SDK" --strip-components=1
      cd "$SDK"
      patchShebangs scripts
      ./scripts/feeds update base packages
      make defconfig
      for package in ${sdk-packages}; do
        ./scripts/feeds install $package
        make "package/$package/compile" -j"$(nproc)" V=s || exit 1
      done
    fi
    export TOOLCHAIN_DIR="$SDK/staging_dir/toolchain-mips_24kc_gcc-14.3.0_musl"
    export TARGET_DIR="$SDK/staging_dir/target-mips_24kc_musl"
    export STAGING_DIR="$SDK/staging_dir"
    export PATH="$TOOLCHAIN_DIR/bin:$PATH"
    export CARGO_TARGET_MIPS_UNKNOWN_LINUX_MUSL_LINKER=mips-openwrt-linux-musl-gcc
    export LIBCLANG_PATH="${pkgs.llvmPackages.libclang.lib}/lib"
    export BINDGEN_EXTRA_CLANG_ARGS_mips_unknown_linux_musl="--target=mips-unknown-linux-musl -isystem $TOOLCHAIN_DIR/include -I$TARGET_DIR/usr/include -I$TARGET_DIR/include"
    # To make tests work
    export BINDGEN_EXTRA_CLANG_ARGS_x86_64_unknown_linux_gnu="-I${pkgs.libubox}/include -I${pkgs.ubus}/include"
    export NIX_UBUS_LIBRARY_DIRS="${pkgs.libubox}/lib;${pkgs.ubus}/lib"
    export TARGET_CC_FOR_CCRS=mips-openwrt-linux-musl-gcc
    if [ ! -d "$RUSTUP_HOME" ]; then
      rustup toolchain install nightly
      rustup component add rust-src --toolchain nightly
    fi
  ''; 
}
