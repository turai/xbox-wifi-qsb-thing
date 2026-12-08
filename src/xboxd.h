#ifndef XBOXD_H
#define XBOXD_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

#include <libubox/blobmsg.h>
#include <libubox/utils.h>
#include <libubus.h>

#ifndef XBOXD_VERSION
#define XBOXD_VERSION "0.9.3"
#endif

#define RADIO "radio0"
#define IFNAME "phy0"
#define FW_PATH "/tmp/firmware.bin"

#define log_err(fmt, ...) fprintf(stderr, "ERROR xboxd: " fmt "\n", ##__VA_ARGS__)
#ifdef DEBUG
#define log_dbg(fmt, ...) fprintf(stderr, "DEBUG xboxd: " fmt "\n", ##__VA_ARGS__)
#else
#define log_dbg(fmt, ...) do {} while (0)
#endif

enum xpp_type {
	XPP_HANDSHAKE_REQ = 0x01,
	XPP_HANDSHAKE_RSP = 0x02,
	XPP_NETWORK_LIST_REQ = 0x03,
	XPP_NETWORK_LIST_RSP = 0x04,
	XPP_ADAPTER_INFO_REQ = 0x05,
	XPP_ADAPTER_INFO_RSP = 0x06,
	XPP_CONNECT_REQ = 0x07,
	XPP_CONNECT_RSP = 0x08,
	XPP_BEACON_REQ = 0x09,
	XPP_BEACON_RSP = 0x0a,
	XPP_FW_START_REQ = 0xfe,
	XPP_FW_START_RSP = 0xfd,
	XPP_FW_CHUNK_REQ = 0xfc,
	XPP_FW_CHUNK_RSP = 0xfb,
	XPP_FW_COMMIT_REQ = 0xfa,
	XPP_FW_COMMIT_RSP = 0xf9,
	XPP_REBOOT_REQ = 0xf8,
	XPP_REBOOT_RSP = 0xf7,
	XPP_RESET_REQ = 0xf6,
	XPP_RESET_RSP = 0xf5,
	XPP_SETTINGS_REQ = 0xf4,
	XPP_SETTINGS_RSP = 0xf3,
	XPP_SETTINGS_UPDATE_REQ = 0xf2,
	XPP_SETTINGS_UPDATE_RSP = 0xf1,
};

enum auth_status {
	AUTH_AUTHENTICATED = 0x00,
	AUTH_ASSOCIATING = 0x01,
	AUTH_OPEN_OR_IDLE = 0x02,
};

enum auth_algorithm {
	ALG_OPEN = 0x00,
	ALG_SHARED_KEY = 0x01,
};

enum link_state {
	LINK_NONE = 0x01,
	LINK_INFRA = 0x02,
	LINK_ADHOC = 0x04,
};

enum radio_state {
	RADIO_IDLE = 0x01,
	RADIO_ASSOCIATED = 0x02,
};

enum {
	CIPHER_NONE = 0x01,
	CIPHER_WEP64 = 0x02,
	CIPHER_WEP128 = 0x04,
	CIPHER_WPA_CCMP = 0x08,
	CIPHER_WPA2_TKIP = 0x10,
	CIPHER_WPA2_CCMP = 0x20,
};

enum {
	AUTHT_OPEN = 0x02,
	AUTHT_WEP = 0x04,
	AUTHT_WPA_INFRA = 0x10,
	AUTHT_WPA_OSA = 0x20,
};

#define SECURITY_CAPS 0x36
#define CIPHER_CAPS (CIPHER_NONE | CIPHER_WEP64 | CIPHER_WEP128 | CIPHER_WPA_CCMP | \
		     CIPHER_WPA2_TKIP | CIPHER_WPA2_CCMP)
#define CHANNEL_ALLOW_LIST 0x7ffe
#define RADIO_MODE_CAPS 0x05
#define OPMODE_MASK 0x16

enum tx_rate {
	RATE_NONE = 0x00,
	RATE_1 = 0x02,
	RATE_2 = 0x04,
	RATE_5_5 = 0x0b,
	RATE_6 = 0x0c,
	RATE_9 = 0x12,
	RATE_11 = 0x16,
	RATE_12 = 0x18,
	RATE_18 = 0x24,
	RATE_24 = 0x30,
	RATE_36 = 0x48,
	RATE_48 = 0x60,
	RATE_54 = 0x6c,
};

enum wpa_state {
	WPA_UNKNOWN,
	WPA_SCANNING,
	WPA_AUTHENTICATING,
	WPA_ASSOCIATING,
	WPA_ASSOCIATED,
	WPA_4WAY_HANDSHAKE,
	WPA_GROUP_HANDSHAKE,
	WPA_COMPLETED,
	WPA_DISCONNECTED,
	WPA_INACTIVE,
	WPA_INTERFACE_DISABLED,
};

enum wpa_event_type {
	WPA_EV_ADD,
	WPA_EV_REMOVE,
	WPA_EV_STATE,
};

struct wpa_event {
	enum wpa_event_type type;
	enum wpa_state state;
	char name[32];
};

struct adapter_status {
	char os_name[32];
	char sw_name[32];
	bool has_bssid;
	uint8_t bssid[6];
	char ssid[33];
	uint8_t dhcp_state;
	uint8_t current_ip[4];
	bool radio_active;
	uint8_t auth_status;
	uint8_t channel;
	uint8_t auth_algorithm;
	uint8_t link_state;
	int8_t avg_rssi;
	uint8_t tx_rate;
	uint8_t auth_type;
	uint8_t auth_cipher;
	uint8_t radio_state;
	uint8_t regulatory_domain;
	uint8_t reconnect_mode;
	uint8_t adhoc_channel;
};

struct xboxd {
	struct ubus_context *ubus;
	int xpp_fd;
	int if_index;
	uint8_t if_mac[6];
	uint8_t paired[6];
	uint8_t hmac_key[16];
	uint8_t hmac_salt[117];
	uint8_t copyright[84];
	bool xdk_mode;
	struct adapter_status st;
	int fw_fd;
	uint8_t fw_sha1[20];
	uint16_t scan_freq;
	uint64_t unlinked_since;
};

extern struct xboxd xb;

struct xpp_req {
	uint8_t src[6];
	uint8_t version;
	uint8_t subversion;
	uint8_t type;
	uint16_t xid;
	const uint8_t *payload;
	size_t len;
};

struct wifi_iface {
	const char *mode;
	const char *macaddr;
	const char *bssid;
	const char *ssid;
	const char *key;
	const char *key1;
	const char *encryption;
	bool disabled;
};

struct uci_kv {
	const char *key;
	const char *value;
};

#define parse_reply(pol, tb, msg) \
	blobmsg_parse(pol, ARRAY_SIZE(pol), tb, blob_data(msg), blob_len(msg))
#define parse_table(pol, tb, attr) \
	blobmsg_parse(pol, ARRAY_SIZE(pol), tb, blobmsg_data(attr), blobmsg_data_len(attr))

void __attribute__((noreturn, format(printf, 1, 2))) die(const char *fmt, ...);
uint64_t now_ms(void);
void mac_to_str(const uint8_t mac[6], char out[18]);
void str_to_mac(const char *s, uint8_t mac[6]);
bool mac_is_zero(const uint8_t mac[6]);
void bytes_to_hex(const uint8_t *in, size_t len, char *out);
bool hex_decode(const char *hex, uint8_t *out, size_t len);
bool starts_with(const char *s, const char *prefix);

void ub_init(void);
void ub_subscribe_wpa(void);
void ub_handle(void);
int ub_call(const char *obj, const char *method, struct blob_attr *args, struct blob_attr **reply);
int ub_call_str(const char *obj, const char *method, const char *key, const char *value,
		struct blob_attr **reply);
struct blob_attr *uci_get(const char *config, const char *section);
int uci_get_opt(const char *config, const char *section, const char *option, char *buf, size_t len);
int uci_set(const char *config, const char *section, const struct uci_kv *kv, size_t n);
int uci_delete(const char *config, const char *section, const char *option);
int uci_commit(const char *config);
struct blob_attr *wifi_iface_get(const char *section, struct wifi_iface *w);
bool wpa_event_pop(struct wpa_event *ev);
void wpa_events_clear(void);
enum wpa_state wpa_state_parse(const char *s);
enum wpa_state wpa_iface_state(void);

int xpp_open(int if_index);
int xpp_recv(uint8_t *buf, size_t size, struct xpp_req *req);
void xpp_send(const struct xpp_req *req, uint8_t type, const uint8_t *payload, size_t len);

void status_init(void);
void status_update(void);
void scan_list_load(void);
void status_apply_event(const struct wpa_event *ev);
uint8_t regulatory_domain(const char *country);
uint8_t adhoc_channel(const char *country);
void settings_load(void);

void handle_packet(const struct xpp_req *req);
void handle_settings(const struct xpp_req *req);
void handle_settings_update(const struct xpp_req *req);
void restart_wireless(void);

struct sha1_ctx {
	uint32_t h[5];
	uint64_t len;
	uint8_t buf[64];
};

struct hmac_sha1_ctx {
	struct sha1_ctx inner;
	struct sha1_ctx outer;
};

void sha1_init(struct sha1_ctx *c);
void sha1_update(struct sha1_ctx *c, const void *data, size_t len);
void sha1_final(struct sha1_ctx *c, uint8_t out[20]);
void hmac_sha1_init(struct hmac_sha1_ctx *c, const uint8_t *key, size_t len);
void hmac_sha1_update(struct hmac_sha1_ctx *c, const void *data, size_t len);
void hmac_sha1_final(struct hmac_sha1_ctx *c, uint8_t out[20]);

#endif
