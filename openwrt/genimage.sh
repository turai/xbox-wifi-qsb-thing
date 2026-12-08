#!/bin/bash

set -e

OPENWRT_TAG="25.12.6"
INCREMENTAL="${1:-0}"
PREBUILT="${2:-0}"
BOARD="${3:-fakemn}"

apt update
DEBIAN_FRONTEND=noninteractive apt -y install gawk bzip2 make gcc g++ python3 libncurses-dev file git wget unzip rsync curl zlib1g-dev xz-utils zstd libclang1-21 python3-setuptools swig srecord
if [ "$INCREMENTAL" -eq 0 ]; then
    git clone -b "v$OPENWRT_TAG" --single-branch https://github.com/openwrt/openwrt /openwrt
    if [ "$BOARD" = "fakemn" ]; then
        TOOLCHAIN_ARCHIVE="openwrt-toolchain-${OPENWRT_TAG}-ramips-mt76x8_gcc-14.3.0_musl.Linux-x86_64.tar.zst"
        if [ ! -f "/dist/${TOOLCHAIN_ARCHIVE}" ]; then
            wget -O "/dist/${TOOLCHAIN_ARCHIVE}.part" "https://downloads.openwrt.org/releases/${OPENWRT_TAG}/targets/ramips/mt76x8/${TOOLCHAIN_ARCHIVE}"
            mv "/dist/${TOOLCHAIN_ARCHIVE}.part" "/dist/${TOOLCHAIN_ARCHIVE}"
        fi
        mkdir -p /openwrt/ext-toolchain
        tar --zstd -xf "/dist/${TOOLCHAIN_ARCHIVE}" -C /openwrt/ext-toolchain --strip-components=2
    fi
fi
cd /openwrt
FEED_PKGS="xboxd"
if [ "$BOARD" = "1043ndv4" ]; then
    FEED_PKGS="$FEED_PKGS luci luci-ssl htop iperf3"
fi
if [ "$PREBUILT" -eq 0 ]; then
    if [ "$INCREMENTAL" -eq 0 ]; then
        git apply /src/openwrt/downstream.patch
        git apply /src/openwrt/fix-adhoc-wep.patch
        cp feeds.conf.default feeds.conf
        echo "src-link xboxd /src/feed" >> feeds.conf
        ./scripts/feeds update -a
        ./scripts/feeds install -a -p ${FEED_PKGS}
        cp /src/openwrt/${BOARD}_defconfig .config
        make defconfig
    else
        make package/xboxd/clean
    fi
    FORCE_UNSAFE_CONFIGURE=1 make -j$(nproc)
    find bin/targets -name "*squashfs-sysupgrade*.bin" -exec cp {} /dist/ \;
    find bin/targets -name "*u-boot-with-spl*.bin" -exec cp {} /dist/ \;
fi
if [ "$BOARD" == "fakemn" ]; then
    read -r -a MAC_BYTES <<< "$(od -An -tx1 -j 0x40004 -N 6 /src/factory.bin)"
    if [ "${#MAC_BYTES[@]}" -ne 6 ]; then
        echo "error reading mac address from factory.bin"
        exit 1
    fi
    MAC_ADDRESS=$(printf '%s-' "${MAC_BYTES[@]}")
    MAC_ADDRESS=${MAC_ADDRESS%-}
    srec_cat \
        /dist/u-boot-with-spl.bin -binary -crop 0 0x40000 \
        -fill 0xff 0x00000 0x40000 \
        /src/factory.bin -binary -crop 0x40000 0x50000 \
        /dist/openwrt-ramips-mt76x8-hilink_hlk-7628n-squashfs-sysupgrade.bin -binary -offset 0x50000 \
        -fill 0xff 0x50000 0x500000 \
        -o "/dist/openwrt-ramips-mt76x8-hilink_hlk-7628n-xboxd-${MAC_ADDRESS}.bin" -binary
fi
