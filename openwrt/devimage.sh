#!/bin/bash

set -e

OPENWRT_TAG="v25.12.6"

apt update
DEBIAN_FRONTEND=noninteractive apt -y install gawk bzip2 make gcc g++ python3 libncurses-dev file git wget unzip rsync curl zlib1g-dev xz-utils libclang1-21 python3-setuptools swig srecord
git clone -b "$OPENWRT_TAG" --single-branch https://github.com/openwrt/openwrt /openwrt
cd /openwrt
cp feeds.conf.default feeds.conf
echo "src-link xboxd /src/feed" >> feeds.conf
./scripts/feeds update -a
./scripts/feeds install -a -p luci luci-ssl htop iperf3 xboxd
cp /src/openwrt/config_1043ndv4 .config
make defconfig
FORCE_UNSAFE_CONFIGURE=1 make -j$(nproc)
cp bin/targets/ath79/generic/openwrt-ath79-generic-tplink_tl-wr1043nd-v4-squashfs-*.bin /dist/