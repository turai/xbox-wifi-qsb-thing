#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <string.h>
#include <unistd.h>

#include "xboxd.h"

#define MAX_PAYLOAD 1008
#define CONNECT_TIMEOUT_MS 9500

enum {
	CONNECT_SUCCESS = 0x00,
	CONNECT_REJECTED = 0x01,
	CONNECT_ERROR = 0x04,
	CONNECT_TIMEOUT = 0x05,
};

enum {
	FW_OK = 0x00,
	FW_IN_PROGRESS = 0x01,
	FW_NOT_IN_PROGRESS = 0x02,
	FW_TMPFILE_ERROR = 0x03,
	FW_NO_SPACE = 0x04,
	FW_CHECKSUM_MISMATCH = 0x06,
	FW_WRITE_ERROR = 0x07,
	FW_INVALID_IMAGE = 0x08,
};

enum { OPMODE_ADHOC = 0x00, OPMODE_INFRA = 0x01 };
enum { WPA_AUTH_OPEN = 0x00, WPA_AUTH_INFRA = 0x10, WPA_AUTH_ADHOC = 0x20 };
enum { ENC_UNSPECIFIED = 0x00, ENC_OPEN = 0x01, ENC_WEP64 = 0x02, ENC_WEP128 = 0x04 };

static uint32_t get_be32(const uint8_t *p)
{
	return (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3];
}

static void send_byte(const struct xpp_req *req, uint8_t type, uint8_t value)
{
	uint8_t p[4] = { value };

	xpp_send(req, type, p, sizeof(p));
}

void restart_wireless(void)
{
	ub_call_str("network.wireless", "down", "device", RADIO, NULL);
	ub_call("network", "reload", NULL, NULL);
	ub_call_str("network.wireless", "up", "device", RADIO, NULL);
}

static void handle_handshake(const struct xpp_req *req)
{
	struct adapter_status *st = &xb.st;
	struct hmac_sha1_ctx hmac;
	uint8_t p[256] = { 0 };
	size_t n = 0, ssid_len = strlen(st->ssid);
	char mac[18];

	if (req->len < 16)
		return;

	hmac_sha1_init(&hmac, xb.hmac_key, sizeof(xb.hmac_key));
	hmac_sha1_update(&hmac, req->payload, 16);
	hmac_sha1_update(&hmac, xb.if_mac, sizeof(xb.if_mac));
	hmac_sha1_update(&hmac, xb.hmac_salt, sizeof(xb.hmac_salt));
	hmac_sha1_final(&hmac, p);
	n += 20;
	memcpy(p + n, xb.copyright, 84);
	n += 84;
	memcpy(p + n, st->os_name, 32);
	n += 32;
	memcpy(p + n, st->sw_name, 32);
	n += 32;
	if (st->has_bssid)
		memcpy(p + n, st->bssid, 6);
	n += 6;
	p[n++] = SECURITY_CAPS;
	p[n++] = CIPHER_CAPS;
	p[n++] = CHANNEL_ALLOW_LIST >> 24;
	p[n++] = CHANNEL_ALLOW_LIST >> 16;
	p[n++] = CHANNEL_ALLOW_LIST >> 8;
	p[n++] = CHANNEL_ALLOW_LIST & 0xff;
	n += 28;
	p[n++] = RADIO_MODE_CAPS;
	p[n++] = st->dhcp_state;
	memcpy(p + n, st->current_ip, 4);
	n += 4;
	p[n++] = st->radio_active;
	p[n++] = st->auth_status;
	p[n++] = st->radio_active;
	p[n++] = st->channel;
	p[n++] = st->auth_algorithm;
	p[n++] = ssid_len;
	memcpy(p + n, st->ssid, ssid_len);
	n += 32;
	p[n++] = OPMODE_MASK;
	p[n++] = st->link_state;

	mac_to_str(req->src, mac);
	uci_set("xboxd", "console", &(struct uci_kv){ "mac_addr", mac }, 1);
	uci_commit("xboxd");
	uci_set("wireless", "wifinet0", &(struct uci_kv){ "macaddr", mac }, 1);
	uci_commit("wireless");
	memcpy(xb.paired, req->src, 6);
	xpp_send(req, XPP_HANDSHAKE_RSP, p, sizeof(p));
}

static void handle_beacon(const struct xpp_req *req)
{
	uint8_t p[4] = { xb.st.auth_status, xb.st.avg_rssi, xb.st.tx_rate };

	xpp_send(req, XPP_BEACON_RSP, p, sizeof(p));
}

enum {
	N_SSID,
	N_BSSID,
	N_MODE,
	N_CHANNEL,
	N_MHZ,
	N_QUALITY,
	N_QUALITY_MAX,
	N_ENCRYPTION,
	__N_MAX
};

static const struct blobmsg_policy scan_policy[__N_MAX] = {
	[N_SSID] = { "ssid", BLOBMSG_TYPE_STRING },
	[N_BSSID] = { "bssid", BLOBMSG_TYPE_STRING },
	[N_MODE] = { "mode", BLOBMSG_TYPE_STRING },
	[N_CHANNEL] = { "channel", BLOBMSG_TYPE_INT32 },
	[N_MHZ] = { "mhz", BLOBMSG_TYPE_INT32 },
	[N_QUALITY] = { "quality", BLOBMSG_TYPE_INT32 },
	[N_QUALITY_MAX] = { "quality_max", BLOBMSG_TYPE_INT32 },
	[N_ENCRYPTION] = { "encryption", BLOBMSG_TYPE_TABLE },
};

enum { SE_ENABLED, SE_WEP, SE_WPA, SE_CIPHERS, __SE_MAX };

static const struct blobmsg_policy scan_enc_policy[__SE_MAX] = {
	[SE_ENABLED] = { "enabled", BLOBMSG_TYPE_BOOL },
	[SE_WEP] = { "wep", BLOBMSG_TYPE_ARRAY },
	[SE_WPA] = { "wpa", BLOBMSG_TYPE_ARRAY },
	[SE_CIPHERS] = { "ciphers", BLOBMSG_TYPE_ARRAY },
};

#define NETWORK_LEN 61

struct network {
	uint8_t rec[NETWORK_LEN];
	uint8_t signal;
};

static bool has_cipher(struct blob_attr **arrs, size_t n, const char *needle)
{
	struct blob_attr *cur;
	size_t i, rem;

	for (i = 0; i < n; i++) {
		if (!arrs[i])
			continue;
		blobmsg_for_each_attr(cur, arrs[i], rem)
			if (blobmsg_type(cur) == BLOBMSG_TYPE_STRING &&
			    !strcmp(blobmsg_get_string(cur), needle))
				return true;
	}
	return false;
}

static void security_bits(struct blob_attr *enc, uint8_t *sec, uint8_t *cipher)
{
	struct blob_attr *tb[__SE_MAX], *cur;
	size_t rem;

	parse_table(scan_enc_policy, tb, enc);
	*sec = 0x02;
	*cipher = CIPHER_NONE;
	if (!tb[SE_ENABLED] || !blobmsg_get_bool(tb[SE_ENABLED]))
		return;

	if (tb[SE_WPA] && blobmsg_data_len(tb[SE_WPA]) > 0) {
		*sec = 0x10;
		*cipher = 0;
		if (!tb[SE_CIPHERS])
			return;
		blobmsg_for_each_attr(cur, tb[SE_CIPHERS], rem) {
			const char *c;

			if (blobmsg_type(cur) != BLOBMSG_TYPE_STRING)
				continue;
			c = blobmsg_get_string(cur);
			if (!strcmp(c, "tkip"))
				*cipher |= CIPHER_WPA2_TKIP;
			else if (!strcmp(c, "ccmp") || !strcmp(c, "ccmp-256") ||
				 !strcmp(c, "gcmp-256") || !strcmp(c, "aes-ocb"))
				*cipher |= CIPHER_WPA_CCMP | CIPHER_WPA2_CCMP;
		}
		return;
	}

	struct blob_attr *wep[2] = { tb[SE_WEP], tb[SE_CIPHERS] };

	if (has_cipher(wep, 2, "wep-104")) {
		*sec = 0x04;
		*cipher = CIPHER_WEP128;
	} else if (has_cipher(wep, 2, "wep-40")) {
		*sec = 0x04;
		*cipher = CIPHER_WEP64;
	} else {
		*sec = 0;
		*cipher = CIPHER_NONE;
	}
}

static bool parse_network(struct blob_attr *entry, struct network *net)
{
	static const uint8_t rates[8] = {
		RATE_9, RATE_11, RATE_12, RATE_18, RATE_24, RATE_36, RATE_48, RATE_54
	};
	struct blob_attr *tb[__N_MAX];
	uint32_t mhz, quality, quality_max;
	const char *ssid;
	uint8_t *r = net->rec;
	size_t len;

	parse_table(scan_policy, tb, entry);
	if (!tb[N_SSID] || !tb[N_BSSID] || !tb[N_MODE] || !tb[N_CHANNEL] || !tb[N_MHZ] ||
	    !tb[N_QUALITY] || !tb[N_QUALITY_MAX] || !tb[N_ENCRYPTION])
		return false;

	ssid = blobmsg_get_string(tb[N_SSID]);
	len = strlen(ssid);
	if (len < 1 || len > 32)
		return false;

	mhz = blobmsg_get_u32(tb[N_MHZ]);
	quality = blobmsg_get_u32(tb[N_QUALITY]);
	quality_max = blobmsg_get_u32(tb[N_QUALITY_MAX]);

	memset(r, 0, NETWORK_LEN);
	str_to_mac(blobmsg_get_string(tb[N_BSSID]), r);
	r[6] = !strcmp(blobmsg_get_string(tb[N_MODE]), "Master");
	r[7] = len;
	memcpy(r + 8, ssid, len);
	if (mhz >= 2412 && mhz <= 2484)
		r[40] = 0x02;
	else if (mhz >= 5160 && mhz <= 7125)
		r[40] = 0x01;
	else
		r[40] = 0x00;
	r[41] = blobmsg_get_u32(tb[N_CHANNEL]);
	security_bits(tb[N_ENCRYPTION], &r[42], &r[43]);
	net->signal = 0;
	if (quality_max > 0)
		net->signal = quality * 255 / quality_max > 255 ? 255 : quality * 255 / quality_max;
	r[44] = net->signal;
	memcpy(r + 45, rates, sizeof(rates));
	return true;
}

static void handle_network_list(const struct xpp_req *req)
{
	static const struct blobmsg_policy policy[] = {
		{ "results", BLOBMSG_TYPE_ARRAY },
	};
	struct network nets[16], tmp;
	struct blob_attr *reply = NULL, *tb[1], *cur;
	uint8_t p[1 + 16 * NETWORK_LEN + 3] = { 0 };
	size_t count = 0, seen = 0, rem, i, j;

	if (!ub_call_str("iwinfo", "scan", "device", RADIO, &reply)) {
		parse_reply(policy, tb, reply);
		if (tb[0]) {
			blobmsg_for_each_attr(cur, tb[0], rem) {
				if (seen++ == 16)
					break;
				if (blobmsg_type(cur) == BLOBMSG_TYPE_TABLE &&
				    parse_network(cur, &nets[count]))
					count++;
			}
		}
	}
	free(reply);

	for (i = 1; i < count; i++) {
		tmp = nets[i];
		for (j = i; j > 0 && nets[j - 1].signal > tmp.signal; j--)
			nets[j] = nets[j - 1];
		nets[j] = tmp;
	}

	p[0] = count;
	for (i = 0; i < count; i++)
		memcpy(p + 1 + i * NETWORK_LEN, nets[count - 1 - i].rec, NETWORK_LEN);
	xpp_send(req, XPP_NETWORK_LIST_RSP, p, (1 + count * NETWORK_LEN + 3) & ~3);
}

static bool adapter_info_tlv_valid(uint8_t tag, uint8_t len)
{
	switch (tag) {
	case 0x01:
		return len == 4;
	case 0x03:
		return len >= 1 && len <= 16;
	case 0x06:
	case 0x81:
		return len == 6;
	case 0x07:
		return len >= 1 && len <= 32;
	case 0x0a ... 0x0d:
	case 0x0f:
	case 0x10:
		return len == 0;
	case 0x02:
	case 0x04:
	case 0x05:
	case 0x08:
	case 0x09:
	case 0x0e:
	case 0x11:
	case 0x82 ... 0x85:
		return len == 1;
	default:
		return false;
	}
}

static void handle_adapter_info(const struct xpp_req *req)
{
	struct adapter_status *st = &xb.st;
	uint8_t tags[255], p[MAX_PAYLOAD] = { 0 };
	size_t num, i, n = 2, pos = 1;

	if (req->len < 1)
		return;
	num = req->payload[0];
	for (i = 0; i < num; i++, pos += 2) {
		if (pos + 2 > req->len ||
		    !adapter_info_tlv_valid(req->payload[pos], req->payload[pos + 1]))
			return;
		tags[i] = req->payload[pos];
	}

	for (i = 0; i < num; i++) {
		uint8_t v[32] = { 0 };
		size_t len = 1;

		switch (tags[i]) {
		case 0x01:
			memcpy(v, st->current_ip, 4);
			len = 4;
			break;
		case 0x02:
			v[0] = st->dhcp_state;
			break;
		case 0x03:
			memcpy(v, "admin", 5);
			len = 16;
			break;
		case 0x04:
			v[0] = st->link_state == LINK_INFRA;
			break;
		case 0x05:
		case 0x84:
			v[0] = st->channel;
			break;
		case 0x06:
			if (st->has_bssid)
				memcpy(v, st->bssid, 6);
			len = 6;
			break;
		case 0x07:
			memcpy(v, st->ssid, strlen(st->ssid));
			len = 32;
			break;
		case 0x08:
			v[0] = st->auth_type;
			break;
		case 0x09:
			v[0] = st->auth_cipher;
			break;
		case 0x0e:
			v[0] = st->adhoc_channel;
			break;
		case 0x11:
			v[0] = st->radio_state;
			break;
		case 0x81:
			memcpy(v, xb.if_mac, 6);
			len = 6;
			break;
		case 0x82:
			v[0] = st->regulatory_domain;
			break;
		case 0x83:
			v[0] = st->reconnect_mode;
			break;
		case 0x85:
			v[0] = st->tx_rate;
			break;
		default:
			continue;
		}
		if (n + 2 + len > sizeof(p))
			break;
		p[n++] = tags[i];
		p[n++] = len;
		memcpy(p + n, v, len);
		n += len;
		p[1]++;
	}
	xpp_send(req, XPP_ADAPTER_INFO_RSP, p, (n + 3) & ~3);
}

struct connect_req {
	bool has_mode, has_channel, has_bssid, has_ssid, has_auth, has_enc;
	bool has_wep64, has_wep128, has_psk;
	uint8_t mode, channel, bssid[6], auth, enc, wep64[5], wep128[13];
	char ssid[33], psk[64];
};

static bool parse_connect(const struct xpp_req *req, struct connect_req *c)
{
	const uint8_t *p = req->payload;
	size_t pos = 1, i;

	memset(c, 0, sizeof(*c));
	if (req->len < 1)
		return false;

	for (i = 0; i < p[0]; i++) {
		uint8_t tag, len;
		const uint8_t *v;

		if (pos + 2 > req->len)
			return false;
		tag = p[pos];
		len = p[pos + 1];
		v = p + pos + 2;
		if (pos + 2 + len > req->len)
			return false;
		pos += 2 + len;

		switch (tag) {
		case 0x00:
			if (len != 0)
				return false;
			break;
		case 0x01:
			if (len != 4)
				return false;
			break;
		case 0x02:
			if (len != 1 || v[0] > 2)
				return false;
			break;
		case 0x03:
			if (len > 16)
				return false;
			break;
		case 0x04:
			if (len != 1 || v[0] > 1)
				return false;
			if (!c->has_mode) {
				c->has_mode = true;
				c->mode = v[0];
			}
			break;
		case 0x05:
			if (len != 1)
				return false;
			if (!c->has_channel) {
				c->has_channel = true;
				c->channel = v[0];
			}
			break;
		case 0x06:
			if (len != 6)
				return false;
			if (!c->has_bssid) {
				c->has_bssid = true;
				memcpy(c->bssid, v, 6);
			}
			break;
		case 0x07:
			if (len < 1 || len > 32)
				return false;
			if (!c->has_ssid) {
				c->has_ssid = true;
				memcpy(c->ssid, v, len);
			}
			break;
		case 0x08:
			if (len != 1 || (v[0] != WPA_AUTH_OPEN && v[0] != WPA_AUTH_INFRA &&
					 v[0] != WPA_AUTH_ADHOC))
				return false;
			if (!c->has_auth) {
				c->has_auth = true;
				c->auth = v[0];
			}
			break;
		case 0x09:
			if (len != 1 || (v[0] != ENC_UNSPECIFIED && v[0] != ENC_OPEN &&
					 v[0] != ENC_WEP64 && v[0] != ENC_WEP128))
				return false;
			if (!c->has_enc) {
				c->has_enc = true;
				c->enc = v[0];
			}
			break;
		case 0x0a:
			if (len != 5)
				return false;
			if (!c->has_wep64) {
				c->has_wep64 = true;
				memcpy(c->wep64, v, 5);
			}
			break;
		case 0x0b ... 0x0d:
			if (len != 5)
				return false;
			break;
		case 0x0e:
		case 0x11:
			if (len != 1)
				return false;
			break;
		case 0x0f:
			if (len != 13)
				return false;
			if (!c->has_wep128) {
				c->has_wep128 = true;
				memcpy(c->wep128, v, 13);
			}
			break;
		case 0x10:
			if (len != 32)
				return false;
			break;
		case 0x12:
			if (len > 63)
				return false;
			if (!c->has_psk) {
				c->has_psk = true;
				memcpy(c->psk, v, len);
			}
			break;
		default:
			return false;
		}
	}
	return true;
}

struct security {
	const char *encryption;
	const char *key;
	const char *key1;
	char hex[27];
};

static bool wep_key(const uint8_t *req_key, size_t len, const struct wifi_iface *cur,
		    struct security *s)
{
	if (req_key) {
		bytes_to_hex(req_key, len, s->hex);
		s->key1 = s->hex;
	} else if (starts_with(cur->encryption, "wep") && cur->key1 &&
		   strlen(cur->key1) == len * 2) {
		s->key1 = cur->key1;
	} else {
		return false;
	}
	s->encryption = "wep-open";
	s->key = "1";
	return true;
}

static bool resolve_security(const struct connect_req *c, const struct wifi_iface *cur,
			     bool infra, struct security *s)
{
	s->key = NULL;
	s->key1 = NULL;

	if (!c->has_auth && !c->has_enc) {
		s->encryption = cur->encryption;
		s->key = cur->key;
		s->key1 = cur->key1;
		return true;
	}
	if (!c->has_auth || !c->has_enc)
		return false;

	if (c->auth == WPA_AUTH_OPEN) {
		switch (c->enc) {
		case ENC_OPEN:
		case ENC_UNSPECIFIED:
			s->encryption = "none";
			return true;
		case ENC_WEP64:
			return wep_key(c->has_wep64 ? c->wep64 : NULL, 5, cur, s);
		case ENC_WEP128:
			return wep_key(c->has_wep128 ? c->wep128 : NULL, 13, cur, s);
		}
		return false;
	}

	if (infra && c->auth == WPA_AUTH_INFRA &&
	    (c->enc == ENC_OPEN || c->enc == ENC_UNSPECIFIED)) {
		if (c->has_psk)
			s->key = c->psk;
		else if (starts_with(cur->encryption, "psk"))
			s->key = cur->key;
		s->encryption = "psk2+sae";
		return s->key != NULL;
	}
	return false;
}

static int wifi_iface_set(const char *section, const struct wifi_iface *w)
{
	const struct uci_kv kv[] = {
		{ "mode", w->mode },
		{ "macaddr", w->macaddr },
		{ "bssid", w->bssid },
		{ "ssid", w->ssid },
		{ "key", w->key },
		{ "key1", w->key1 },
		{ "encryption", w->encryption },
		{ "disabled", w->disabled ? "1" : "0" },
	};

	return uci_set("wireless", section, kv, ARRAY_SIZE(kv));
}

static bool opt_eq(const char *a, const char *b)
{
	return a == b || (a && b && !strcmp(a, b));
}

static bool wifi_iface_eq(const struct wifi_iface *a, const struct wifi_iface *b)
{
	return opt_eq(a->mode, b->mode) && opt_eq(a->macaddr, b->macaddr) &&
	       opt_eq(a->bssid, b->bssid) && opt_eq(a->ssid, b->ssid) &&
	       opt_eq(a->key, b->key) && opt_eq(a->key1, b->key1) &&
	       opt_eq(a->encryption, b->encryption) && a->disabled == b->disabled;
}

static uint8_t wait_for_completion(uint64_t deadline)
{
	struct pollfd pfd = { .fd = xb.ubus->sock.fd, .events = POLLIN };
	struct wpa_event ev;
	uint64_t now;

	for (;;) {
		while (wpa_event_pop(&ev)) {
			status_apply_event(&ev);
			if (ev.type == WPA_EV_STATE && ev.state == WPA_COMPLETED &&
			    !strcmp(ev.name, IFNAME))
				return CONNECT_SUCCESS;
		}
		now = now_ms();
		if (now >= deadline)
			break;
		if (poll(&pfd, 1, deadline - now) > 0)
			ub_handle();
	}
	return wpa_iface_state() == WPA_COMPLETED ? CONNECT_SUCCESS : CONNECT_TIMEOUT;
}

static uint8_t connect_adhoc(const struct connect_req *c)
{
	struct adapter_status *st = &xb.st;
	struct wifi_iface cur, w;
	struct blob_attr *blob;
	struct security sec;
	uint8_t ret = CONNECT_ERROR;
	char mac[18], chan[4];

	blob = wifi_iface_get("wifinet0", &cur);
	if (!blob)
		return CONNECT_ERROR;

	w = (struct wifi_iface){ .mode = "adhoc", .macaddr = mac };
	w.ssid = c->has_ssid ? c->ssid : cur.ssid;
	if (!w.ssid || !resolve_security(c, &cur, false, &sec))
		goto out;
	if (strcmp(sec.encryption, "none") && !sec.key)
		goto out;
	w.encryption = sec.encryption;
	w.key = sec.key;
	w.key1 = sec.key1;

	if (c->has_channel) {
		snprintf(chan, sizeof(chan), "%u", c->channel);
		if (uci_set("wireless", "radio0", &(struct uci_kv){ "channel", chan }, 1))
			goto out;
	}
	uci_delete("wireless", "wifinet0", "bssid");
	uci_set("wireless", "wifinet1", &(struct uci_kv){ "disabled", "1" }, 1);
	mac_to_str(xb.paired, mac);
	if (wifi_iface_set("wifinet0", &w))
		goto out;
	uci_commit("wireless");
	restart_wireless();

	snprintf(st->ssid, sizeof(st->ssid), "%s", w.ssid);
	st->has_bssid = false;
	if (c->has_channel)
		st->channel = c->channel;
	st->auth_status = AUTH_AUTHENTICATED;
	st->avg_rssi = -71;
	st->link_state = LINK_ADHOC;
	ret = CONNECT_SUCCESS;
out:
	free(blob);
	return ret;
}

static uint8_t connect_infra(const struct connect_req *c, uint64_t deadline)
{
	struct wifi_iface cur, w;
	struct blob_attr *blob;
	struct security sec;
	uint8_t ret = CONNECT_ERROR, xdk_mac[6];
	char mac[18], bssid[18], xdk_mac_str[18];
	bool changed;

	blob = wifi_iface_get("wifinet0", &cur);
	if (!blob)
		return CONNECT_ERROR;

	w = (struct wifi_iface){ .mode = "sta", .macaddr = mac };
	w.ssid = c->has_ssid ? c->ssid : cur.ssid;
	if (!w.ssid || !resolve_security(c, &cur, true, &sec))
		goto out;
	if (strcmp(sec.encryption, "none") && !sec.key)
		goto out;
	w.encryption = sec.encryption;
	w.key = sec.key;
	w.key1 = sec.key1;
	mac_to_str(xb.paired, mac);

	if (c->has_bssid) {
		mac_to_str(c->bssid, bssid);
		w.bssid = bssid;
	} else if (!cur.ssid || strcmp(cur.ssid, w.ssid)) {
		uci_delete("wireless", "wifinet0", "bssid");
		uci_delete("wireless", "wifinet1", "bssid");
	} else {
		w.bssid = cur.bssid;
	}

	changed = !wifi_iface_eq(&cur, &w);
	if (wifi_iface_set("wifinet0", &w))
		goto out;

	memcpy(xdk_mac, xb.paired, 6);
	xdk_mac[5]++;
	mac_to_str(xdk_mac, xdk_mac_str);
	w.macaddr = xdk_mac_str;
	w.disabled = !xb.xdk_mode;
	if (wifi_iface_set("wifinet1", &w))
		goto out;

	if (!changed && wpa_iface_state() == WPA_COMPLETED) {
		ret = CONNECT_SUCCESS;
		goto out;
	}

	uci_commit("wireless");
	wpa_events_clear();
	restart_wireless();
	ret = wait_for_completion(deadline);
out:
	free(blob);
	return ret;
}

static void handle_connect(const struct xpp_req *req)
{
	uint64_t deadline = now_ms() + CONNECT_TIMEOUT_MS;
	struct connect_req c;
	uint8_t mode, result;
	char cur[16];

	if (!parse_connect(req, &c))
		return;

	if (uci_get_opt("wireless", "wifinet0", "mode", cur, sizeof(cur))) {
		send_byte(req, XPP_CONNECT_RSP, CONNECT_REJECTED);
		return;
	}
	if (!strcmp(cur, "adhoc")) {
		mode = OPMODE_ADHOC;
	} else if (!strcmp(cur, "sta")) {
		mode = OPMODE_INFRA;
	} else {
		send_byte(req, XPP_CONNECT_RSP, CONNECT_REJECTED);
		return;
	}
	if (c.has_mode)
		mode = c.mode;

	if (mode == OPMODE_ADHOC)
		result = connect_adhoc(&c);
	else
		result = connect_infra(&c, deadline);
	send_byte(req, XPP_CONNECT_RSP, result);
}

static void fw_reset(void)
{
	if (xb.fw_fd >= 0)
		close(xb.fw_fd);
	xb.fw_fd = -1;
	unlink(FW_PATH);
}

static void handle_fw_start(const struct xpp_req *req)
{
	const uint8_t *p = req->payload;
	int fd;

	if (req->len < 25)
		return;

	if (xb.fw_fd >= 0) {
		if (!p[0]) {
			send_byte(req, XPP_FW_START_RSP, FW_IN_PROGRESS);
			return;
		}
		fw_reset();
	}

	fd = open(FW_PATH, O_RDWR | O_CREAT | O_TRUNC | O_CLOEXEC, 0666);
	if (fd < 0) {
		send_byte(req, XPP_FW_START_RSP, FW_TMPFILE_ERROR);
		return;
	}
	if (posix_fallocate(fd, 0, get_be32(p + 1))) {
		close(fd);
		send_byte(req, XPP_FW_START_RSP, FW_NO_SPACE);
		return;
	}
	xb.fw_fd = fd;
	memcpy(xb.fw_sha1, p + 5, 20);
	send_byte(req, XPP_FW_START_RSP, FW_OK);
}

static void handle_fw_chunk(const struct xpp_req *req)
{
	const uint8_t *p = req->payload, *data = p + 6;
	struct sha1_ctx sha;
	uint8_t digest[20];
	uint32_t offset;
	size_t size, done = 0;
	ssize_t n;

	if (req->len < 6)
		return;
	offset = get_be32(p);
	size = p[4] << 8 | p[5];
	if (size > 982 || 6 + size + 20 > req->len)
		return;

	if (xb.fw_fd < 0) {
		send_byte(req, XPP_FW_CHUNK_RSP, FW_NOT_IN_PROGRESS);
		return;
	}

	sha1_init(&sha);
	sha1_update(&sha, data, size);
	sha1_final(&sha, digest);
	if (memcmp(digest, data + size, 20)) {
		send_byte(req, XPP_FW_CHUNK_RSP, FW_CHECKSUM_MISMATCH);
		return;
	}

	while (done < size) {
		n = pwrite(xb.fw_fd, data + done, size - done, (off_t)offset + done);
		if (n < 0 && errno == EINTR)
			continue;
		if (n <= 0) {
			send_byte(req, XPP_FW_CHUNK_RSP, FW_WRITE_ERROR);
			return;
		}
		done += n;
	}
	send_byte(req, XPP_FW_CHUNK_RSP, FW_OK);
}

static void handle_fw_commit(const struct xpp_req *req)
{
	static const struct blobmsg_policy policy[] = {
		{ "valid", BLOBMSG_TYPE_BOOL },
	};
	struct blob_attr *reply, *tb[1];
	struct blob_buf b = { 0 };
	struct sha1_ctx sha;
	uint8_t chunk[8192], digest[20];
	bool valid = false;
	ssize_t n;

	if (xb.fw_fd < 0) {
		send_byte(req, XPP_FW_COMMIT_RSP, FW_NOT_IN_PROGRESS);
		return;
	}

	sha1_init(&sha);
	lseek(xb.fw_fd, 0, SEEK_SET);
	while ((n = read(xb.fw_fd, chunk, sizeof(chunk))) > 0)
		sha1_update(&sha, chunk, n);
	sha1_final(&sha, digest);
	if (memcmp(digest, xb.fw_sha1, 20)) {
		send_byte(req, XPP_FW_COMMIT_RSP, FW_CHECKSUM_MISMATCH);
		fw_reset();
		return;
	}

	if (!ub_call_str("system", "validate_firmware_image", "path", FW_PATH, &reply)) {
		parse_reply(policy, tb, reply);
		valid = tb[0] && blobmsg_get_bool(tb[0]);
		free(reply);
	}
	if (!valid) {
		send_byte(req, XPP_FW_COMMIT_RSP, FW_INVALID_IMAGE);
		fw_reset();
		return;
	}

	send_byte(req, XPP_FW_COMMIT_RSP, FW_OK);
	blob_buf_init(&b, 0);
	blobmsg_add_u8(&b, "keep", 1);
	ub_call("rpc-sys", "upgrade_start", b.head, NULL);
	blob_buf_free(&b);
}

static bool parse_settings(const struct xpp_req *req, size_t *num)
{
	const uint8_t *p = req->payload;
	size_t i, pos = 1;

	if (req->len < 1)
		return false;
	*num = p[0];
	for (i = 0; i < *num; i++, pos += 3)
		if (pos + 3 > req->len || p[pos] != 0x01 || p[pos + 1] != 1)
			return false;
	return true;
}

static void send_settings(const struct xpp_req *req, uint8_t type, size_t num)
{
	uint8_t p[1 + 255 * 3 + 3] = { 0 };
	size_t i;

	p[0] = num;
	for (i = 0; i < num; i++) {
		p[1 + i * 3] = 0x01;
		p[2 + i * 3] = 1;
		p[3 + i * 3] = xb.xdk_mode;
	}
	xpp_send(req, type, p, (1 + num * 3 + 3) & ~3);
}

static void handle_settings(const struct xpp_req *req)
{
	size_t num;

	if (parse_settings(req, &num))
		send_settings(req, XPP_SETTINGS_RSP, num);
}

static void handle_settings_update(const struct xpp_req *req)
{
	bool restart = false, enabled;
	size_t num, i;

	if (!parse_settings(req, &num))
		return;

	for (i = 0; i < num; i++) {
		enabled = req->payload[3 + i * 3] == 1;
		if (xb.xdk_mode == enabled || xb.st.link_state == LINK_ADHOC)
			continue;
		uci_set("xboxd", "settings", &(struct uci_kv){ "xdk_mode", enabled ? "1" : "0" }, 1);
		if (xb.st.link_state == LINK_INFRA) {
			uci_set("wireless", "wifinet1",
				&(struct uci_kv){ "disabled", enabled ? "0" : "1" }, 1);
			restart = true;
		}
	}
	uci_commit("xboxd");
	if (restart) {
		uci_commit("wireless");
		restart_wireless();
	}
	settings_load();
	send_settings(req, XPP_SETTINGS_UPDATE_RSP, num);
}

static void handle_reboot(const struct xpp_req *req)
{
	send_byte(req, XPP_REBOOT_RSP, 1);
	ub_call("rpc-sys", "reboot", NULL, NULL);
}

static void handle_reset(const struct xpp_req *req)
{
	send_byte(req, XPP_RESET_RSP, 1);
	ub_call("rpc-sys", "factory", NULL, NULL);
}

void handle_packet(const struct xpp_req *req)
{
	if (req->type == XPP_HANDSHAKE_REQ) {
		handle_handshake(req);
		return;
	}
	if (mac_is_zero(xb.paired) || memcmp(req->src, xb.paired, 6))
		return;

	switch (req->type) {
	case XPP_BEACON_REQ:
		handle_beacon(req);
		break;
	case XPP_NETWORK_LIST_REQ:
		handle_network_list(req);
		break;
	case XPP_ADAPTER_INFO_REQ:
		handle_adapter_info(req);
		break;
	case XPP_CONNECT_REQ:
		handle_connect(req);
		break;
	case XPP_FW_START_REQ:
		handle_fw_start(req);
		break;
	case XPP_FW_CHUNK_REQ:
		handle_fw_chunk(req);
		break;
	case XPP_FW_COMMIT_REQ:
		handle_fw_commit(req);
		break;
	case XPP_REBOOT_REQ:
		handle_reboot(req);
		break;
	case XPP_RESET_REQ:
		handle_reset(req);
		break;
	case XPP_SETTINGS_REQ:
		handle_settings(req);
		break;
	case XPP_SETTINGS_UPDATE_REQ:
		handle_settings_update(req);
		break;
	}
}
