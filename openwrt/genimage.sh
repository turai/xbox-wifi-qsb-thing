#!/bin/bash

set -e

OPENWRT_TAG="v25.12.6"
INCREMENTAL="${1:-0}"

apt update
DEBIAN_FRONTEND=noninteractive apt -y install gawk bzip2 make gcc g++ python3 libncurses-dev file git wget unzip rsync curl zlib1g-dev xz-utils libclang1-21 python3-setuptools swig srecord
if [ "$INCREMENTAL" -eq 0 ]; then
    git clone -b "$OPENWRT_TAG" --single-branch https://github.com/openwrt/openwrt /openwrt
fi
cd /openwrt
if [ "$INCREMENTAL" -eq 0 ]; then
    git apply /src/openwrt/downstream.patch
    cp feeds.conf.default feeds.conf
    echo "src-link xboxd /src/feed" >> feeds.conf
    ./scripts/feeds update -a
    ./scripts/feeds install -a -p xboxd
    cp /src/openwrt/fakemn_defconfig .config
    make defconfig
else
    make package/xboxd/clean
fi
FORCE_UNSAFE_CONFIGURE=1 make -j$(nproc)
cp bin/targets/ramips/mt76x8/openwrt-ramips-mt76x8-hilink_hlk-7628n-squashfs-sysupgrade.bin /dist/
cp bin/targets/ramips/mt76x8/u-boot-mt7628_hilink/u-boot-with-spl.bin /dist/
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
