include $(TOPDIR)/rules.mk

XBOXD_ROOT_DIR := $(shell readlink -f $(CURDIR)/../../..)
PKG_NAME := xboxd
PKG_VERSION := 0.9.0
PKG_RELEASE := 1
PKG_BUILD_DEPENDS := rust/host libubox ubus

include $(INCLUDE_DIR)/package.mk
include $(TOPDIR)/feeds/packages/lang/rust/rust-package.mk

define Package/xboxd
	SECTION := net
	CATEGORY := Network
	TITLE := xboxd
	DEPENDS := $(RUST_ARCH_DEPENDS) +libubox +ubus +kmod-sched-core +rpcd +rpcd-mod-iwinfo +tc-tiny
endef

define Package/xboxd/config
	source "$(SOURCE)/Config.in"
endef

define Package/xboxd/conffiles
	/etc/config/xboxd
endef

define Build/Prepare
	mkdir -p $(PKG_BUILD_DIR)/
	rsync -a --exclude .direnv --exclude .openwrt-sdk --exclude .rustup --exclude target --exclude feed --exclude image-build $(XBOXD_ROOT_DIR)/ $(PKG_BUILD_DIR)/
endef

define Package/xboxd/install
	$(INSTALL_DIR) $(1)/usr/sbin $(1)/etc/init.d $(1)/etc/hotplug.d/net $(1)/etc/uci-defaults
	$(INSTALL_BIN) $(PKG_INSTALL_DIR)/bin/xboxd $(1)/usr/sbin/xboxd
	$(INSTALL_BIN) ./files/bridge-hotplug.sh $(1)/etc/hotplug.d/net/99-xbox-bridge
	$(INSTALL_BIN) ./files/default-config.sh.in $(1)/etc/uci-defaults/99-xboxd
	$(INSTALL_BIN) ./files/xboxd.init $(1)/etc/init.d/xboxd
	$(SED) 's|@@WIRED_IFACE@@|$(call qstrip,$(CONFIG_XBOXD_WIRED_IFACE))|g' \
           -e 's|@@WIRELESS_RADIO@@|$(call qstrip,$(CONFIG_XBOXD_WIRELESS_RADIO))|g' \
	       -e 's|@@WIFI_REGULATORY_DOMAIN@@|$(call qstrip,$(CONFIG_XBOXD_WIFI_REGULATORY_DOMAIN))|g' \
	       -e 's|@@HMAC_KEY@@|$(call qstrip,$(CONFIG_XBOXD_HMAC_KEY))|g' \
	       -e 's|@@HMAC_SALT@@|$(call qstrip,$(CONFIG_XBOXD_HMAC_SALT))|g' \
	       -e 's|@@COPYRIGHT@@|$(call qstrip,$(CONFIG_XBOXD_COPYRIGHT))|g' \
	       $(1)/etc/uci-defaults/99-xboxd
endef

export RUSTC_BOOTSTRAP := 1
export TARGET_DIR := $(STAGING_DIR)
export TARGET_CC_FOR_CCRS := $(TOOLCHAIN_DIR)/bin/$(TARGET_CROSS)gcc
export BINDGEN_EXTRA_CLANG_ARGS := --target=$(subst openwrt,unknown,$(REAL_GNU_TARGET_NAME)) -isystem $(TOOLCHAIN_DIR)/include -I$(STAGING_DIR)/usr/include -I$(STAGING_DIR)/include

$(eval $(call RustBinPackage,xboxd))
$(eval $(call BuildPackage,xboxd))