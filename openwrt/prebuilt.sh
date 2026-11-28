#!/bin/bash

set -e

OPENWRT_TAG="v25.12.6"

apt update
DEBIAN_FRONTEND=noninteractive apt -y install srecord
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
