include $(TOPDIR)/rules.mk

XBOXD_ROOT_DIR := $(shell readlink -f $(CURDIR)/../../..)
PKG_NAME := xboxd
PKG_VERSION := 0.9.0
PKG_RELEASE := 1
PKG_BUILD_DEPENDS := libubox ubus ucode/host

include $(INCLUDE_DIR)/package.mk

define Package/xboxd
	SECTION := net
	CATEGORY := Network
	TITLE := xboxd
	DEPENDS := +libubox +ubus +kmod-sched-core +rpcd +rpcd-mod-iwinfo +tc-tiny
endef

define Package/xboxd/config
	source "$(SOURCE)/Config.in"
endef

define Package/xboxd/conffiles
	/etc/config/xboxd
endef

define Package/xboxd/postinst
#!/bin/sh
[ -n "$${IPKG_INSTROOT}" ] || exit 0
sh $(CURDIR)/files/precompile-ucode.sh "$${IPKG_INSTROOT}" $(STAGING_DIR_HOSTPKG)/bin/ucode
endef

define Build/Prepare
	mkdir -p $(PKG_BUILD_DIR)/
	$(CP) $(XBOXD_ROOT_DIR)/src/. $(PKG_BUILD_DIR)/
endef

define Build/Compile
	$(MAKE) -C $(PKG_BUILD_DIR) \
		CC="$(TARGET_CC)" \
		CFLAGS="$(TARGET_CFLAGS) $(TARGET_CPPFLAGS)" \
		LDFLAGS="$(TARGET_LDFLAGS)"
endef

define Package/xboxd/install
	$(INSTALL_DIR) $(1)/usr/sbin $(1)/etc/init.d $(1)/etc/hotplug.d/net $(1)/etc/uci-defaults
	$(INSTALL_BIN) $(PKG_BUILD_DIR)/xboxd $(1)/usr/sbin/xboxd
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

$(eval $(call BuildPackage,xboxd))