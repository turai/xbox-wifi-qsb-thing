#include <string.h>

#include "xboxd.h"

static const char *const eu_countries[] = {
	"AT", "BE", "BG", "HR", "CY", "CZ", "DK", "EE", "FI", "DE", "GR", "HU", "IE",
	"IT", "LV", "LT", "LU", "MT", "NL", "PL", "PT", "RO", "SK", "SI", "SE",
};

static bool is_eu(const char *country)
{
	size_t i;

	for (i = 0; i < ARRAY_SIZE(eu_countries); i++)
		if (!strcmp(country, eu_countries[i]))
			return true;
	return false;
}

uint8_t regulatory_domain(const char *c)
{
	if (!strcmp(c, "US"))
		return 0x10;
	if (!strcmp(c, "CA"))
		return 0x20;
	if (!strcmp(c, "ES"))
		return 0x31;
	if (!strcmp(c, "FR"))
		return 0x32;
	if (!strcmp(c, "JP"))
		return 0x41;
	if (is_eu(c))
		return 0x30;
	return 0x00;
}

uint8_t adhoc_channel(const char *c)
{
	if (!strcmp(c, "JP"))
		return 0x01;
	if (!strcmp(c, "AU"))
		return 0x03;
	if (!strcmp(c, "KR"))
		return 0x04;
	if (is_eu(c) || !strcmp(c, "FR") || !strcmp(c, "ES"))
		return 0x02;
	return 0x00;
}

static void read_openwrt_version(char out[32])
{
	char line[128];
	size_t i = 0, n;
	FILE *f;

	memset(out, 0, 32);
	f = fopen("/etc/openwrt_release", "r");
	if (!f)
		die("/etc/openwrt_release is missing");

	while (fgets(line, sizeof(line), f)) {
		size_t len = strlen(line);
		const char *v;

		if (len < 2 || line[len - 1] != '\n' || line[len - 2] != '\'')
			continue;
		line[len - 2] = 0;

		if (!strncmp(line, "DISTRIB_ID='", 12)) {
			v = line + 12;
			n = strlen(v) < 31 ? strlen(v) : 31;
			memcpy(out, v, n);
			out[n] = ' ';
			i = n + 1;
		}
		if (!strncmp(line, "DISTRIB_RELEASE='", 17)) {
			v = line + 17;
			n = strlen(v) < 32 - i ? strlen(v) : 32 - i;
			memcpy(out + i, v, n);
			break;
		}
	}
	fclose(f);
}

void status_init(void)
{
	struct adapter_status *st = &xb.st;

	memset(st, 0, sizeof(*st));
	read_openwrt_version(st->os_name);
	strncpy(st->sw_name, "xboxd " XBOXD_VERSION, sizeof(st->sw_name));
	st->auth_status = AUTH_OPEN_OR_IDLE;
	st->channel = 0x0b;
	st->auth_algorithm = ALG_OPEN;
	st->link_state = LINK_NONE;
	st->avg_rssi = -80;
	st->radio_state = RADIO_IDLE;
	st->regulatory_domain = 0x30;
	st->reconnect_mode = 0x01;
	st->adhoc_channel = 0x02;
}

void settings_load(void)
{
	char v[4];

	if (uci_get_opt("xboxd", "settings", "xdk_mode", v, sizeof(v)) ||
	    (strcmp(v, "0") && strcmp(v, "1")))
		die("error reading user settings from uci");
	xb.xdk_mode = v[0] == '1';
}

void status_apply_event(const struct wpa_event *ev)
{
	struct adapter_status *st = &xb.st;

	switch (ev->type) {
	case WPA_EV_REMOVE:
		st->has_bssid = false;
		st->ssid[0] = 0;
		st->auth_status = AUTH_OPEN_OR_IDLE;
		st->channel = 0x0b;
		st->link_state = LINK_NONE;
		break;
	case WPA_EV_ADD:
		break;
	case WPA_EV_STATE:
		switch (ev->state) {
		case WPA_DISCONNECTED:
		case WPA_INACTIVE:
		case WPA_INTERFACE_DISABLED:
			st->auth_status = AUTH_OPEN_OR_IDLE;
			st->link_state = LINK_NONE;
			break;
		case WPA_AUTHENTICATING:
		case WPA_ASSOCIATING:
		case WPA_ASSOCIATED:
		case WPA_4WAY_HANDSHAKE:
		case WPA_GROUP_HANDSHAKE:
			st->auth_status = AUTH_ASSOCIATING;
			break;
		case WPA_COMPLETED:
			st->auth_status = AUTH_AUTHENTICATED;
			break;
		default:
			break;
		}
		break;
	}
}

static uint8_t tx_rate_code(uint32_t rate)
{
	static const uint8_t codes[] = {
		RATE_54, RATE_48, RATE_36, RATE_24, RATE_18, RATE_12,
		RATE_11, RATE_9, RATE_6, RATE_5_5, RATE_2, RATE_1,
	};
	uint32_t r = rate / 500 < 0x6c ? rate / 500 : 0x6c;
	size_t i;

	for (i = 0; i < ARRAY_SIZE(codes); i++)
		if (codes[i] <= r)
			return codes[i];
	return RATE_1;
}

static int clamp(int v, int lo, int hi)
{
	return v < lo ? lo : v > hi ? hi : v;
}

static bool array_has_str(struct blob_attr *arr, const char *needle)
{
	struct blob_attr *cur;
	size_t rem;

	if (!arr)
		return false;
	blobmsg_for_each_attr(cur, arr, rem)
		if (blobmsg_type(cur) == BLOBMSG_TYPE_STRING &&
		    !strcmp(blobmsg_get_string(cur), needle))
			return true;
	return false;
}

static bool radio_has_iface(bool *up)
{
	static const struct blobmsg_policy radio_policy[] = {
		{ RADIO, BLOBMSG_TYPE_TABLE },
	};
	enum { R_UP, R_INTERFACES, __R_MAX };
	static const struct blobmsg_policy status_policy[__R_MAX] = {
		[R_UP] = { "up", BLOBMSG_TYPE_BOOL },
		[R_INTERFACES] = { "interfaces", BLOBMSG_TYPE_ARRAY },
	};
	static const struct blobmsg_policy iface_policy[] = {
		{ "ifname", BLOBMSG_TYPE_STRING },
	};
	struct blob_attr *reply, *radio[1], *tb[__R_MAX], *ifname[1], *cur;
	bool found = false;
	size_t rem;

	if (ub_call("network.wireless", "status", NULL, &reply))
		return false;
	parse_reply(radio_policy, radio, reply);
	if (!radio[0]) {
		free(reply);
		return false;
	}
	parse_table(status_policy, tb, radio[0]);
	if (tb[R_UP])
		*up = blobmsg_get_bool(tb[R_UP]);
	if (tb[R_INTERFACES]) {
		blobmsg_for_each_attr(cur, tb[R_INTERFACES], rem) {
			if (blobmsg_type(cur) != BLOBMSG_TYPE_TABLE)
				continue;
			parse_table(iface_policy, ifname, cur);
			if (ifname[0] && !strcmp(blobmsg_get_string(ifname[0]), IFNAME))
				found = true;
		}
	}
	free(reply);
	return found;
}

enum {
	I_SSID,
	I_BSSID,
	I_CHANNEL,
	I_QUALITY_MAX,
	I_SIGNAL,
	I_NOISE,
	I_ENCRYPTION,
	__I_MAX
};

static const struct blobmsg_policy info_policy[__I_MAX] = {
	[I_SSID] = { "ssid", BLOBMSG_TYPE_STRING },
	[I_BSSID] = { "bssid", BLOBMSG_TYPE_STRING },
	[I_CHANNEL] = { "channel", BLOBMSG_TYPE_INT32 },
	[I_QUALITY_MAX] = { "quality_max", BLOBMSG_TYPE_INT32 },
	[I_SIGNAL] = { "signal", BLOBMSG_TYPE_INT32 },
	[I_NOISE] = { "noise", BLOBMSG_TYPE_INT32 },
	[I_ENCRYPTION] = { "encryption", BLOBMSG_TYPE_TABLE },
};

enum { E_WPA, E_CIPHERS, __E_MAX };

static const struct blobmsg_policy enc_policy[__E_MAX] = {
	[E_WPA] = { "wpa", BLOBMSG_TYPE_ARRAY },
	[E_CIPHERS] = { "ciphers", BLOBMSG_TYPE_ARRAY },
};

enum { A_SIGNAL, A_SIGNAL_AVG, A_TX, __A_MAX };

static const struct blobmsg_policy assoc_policy[__A_MAX] = {
	[A_SIGNAL] = { "signal", BLOBMSG_TYPE_INT32 },
	[A_SIGNAL_AVG] = { "signal_avg", BLOBMSG_TYPE_INT32 },
	[A_TX] = { "tx", BLOBMSG_TYPE_TABLE },
};

static struct blob_attr *first_assoc(struct blob_attr *reply)
{
	static const struct blobmsg_policy policy[] = {
		{ "results", BLOBMSG_TYPE_ARRAY },
	};
	struct blob_attr *tb[1], *cur;
	size_t rem;

	parse_reply(policy, tb, reply);
	if (!tb[0])
		return NULL;
	blobmsg_for_each_attr(cur, tb[0], rem)
		return blobmsg_type(cur) == BLOBMSG_TYPE_TABLE ? cur : NULL;
	return NULL;
}

static void apply_completed(struct blob_attr *enc, bool is_adhoc)
{
	struct adapter_status *st = &xb.st;
	struct blob_attr *tb[__E_MAX] = { 0 };
	bool is_wpa, is_wep;

	if (enc)
		parse_table(enc_policy, tb, enc);
	is_wpa = tb[E_WPA] && blobmsg_data_len(tb[E_WPA]) > 0;
	is_wep = !is_wpa && (array_has_str(tb[E_CIPHERS], "wep-40") ||
			     array_has_str(tb[E_CIPHERS], "wep-104"));

	if (is_wpa) {
		st->auth_type = is_adhoc ? AUTHT_WPA_OSA : AUTHT_WPA_INFRA;
		st->auth_cipher = array_has_str(tb[E_CIPHERS], "tkip") ?
				  CIPHER_WPA2_TKIP : CIPHER_WPA2_CCMP;
		st->auth_algorithm = ALG_SHARED_KEY;
	} else if (is_wep) {
		st->auth_type = AUTHT_WEP;
		st->auth_cipher = array_has_str(tb[E_CIPHERS], "wep-104") ?
				  CIPHER_WEP128 : CIPHER_WEP64;
		st->auth_algorithm = ALG_SHARED_KEY;
	} else {
		st->auth_type = AUTHT_OPEN;
		st->auth_algorithm = ALG_OPEN;
		st->auth_cipher = CIPHER_NONE;
	}
}

static void apply_info(struct blob_attr *info, struct blob_attr *assoc_reply,
		       enum wpa_state wpa, const struct wifi_iface *cfg, bool is_adhoc)
{
	struct adapter_status *st = &xb.st;
	struct blob_attr *tb[__I_MAX], *assoc, *at[__A_MAX], *tx[1];
	static const struct blobmsg_policy rate_policy[] = {
		{ "rate", BLOBMSG_TYPE_INT32 },
	};
	bool has_adhoc_signal;
	int adhoc_signal = 0;
	int8_t quality;

	parse_reply(info_policy, tb, info);

	st->has_bssid = true;
	if (tb[I_BSSID])
		str_to_mac(blobmsg_get_string(tb[I_BSSID]), st->bssid);
	else if (cfg && cfg->bssid)
		str_to_mac(cfg->bssid, st->bssid);
	else
		st->has_bssid = false;

	if (tb[I_SSID])
		snprintf(st->ssid, sizeof(st->ssid), "%s", blobmsg_get_string(tb[I_SSID]));
	else if (cfg && cfg->ssid)
		snprintf(st->ssid, sizeof(st->ssid), "%s", cfg->ssid);

	quality = clamp(tb[I_SIGNAL] ? (int32_t)blobmsg_get_u32(tb[I_SIGNAL]) : -91, -91, 0);

	switch (wpa) {
	case WPA_UNKNOWN:
		st->auth_status = is_adhoc ? AUTH_AUTHENTICATED : AUTH_OPEN_OR_IDLE;
		st->auth_algorithm = ALG_OPEN;
		st->auth_cipher = CIPHER_NONE;
		break;
	case WPA_SCANNING:
	case WPA_DISCONNECTED:
	case WPA_INACTIVE:
	case WPA_INTERFACE_DISABLED:
		st->auth_status = is_adhoc ? AUTH_AUTHENTICATED : AUTH_OPEN_OR_IDLE;
		break;
	case WPA_AUTHENTICATING:
	case WPA_ASSOCIATING:
	case WPA_ASSOCIATED:
	case WPA_4WAY_HANDSHAKE:
	case WPA_GROUP_HANDSHAKE:
		if (is_adhoc) {
			st->auth_status = AUTH_AUTHENTICATED;
		} else {
			st->auth_status = AUTH_ASSOCIATING;
			st->avg_rssi = 0;
		}
		break;
	case WPA_COMPLETED:
		st->auth_status = AUTH_AUTHENTICATED;
		st->avg_rssi = quality;
		apply_completed(tb[I_ENCRYPTION], is_adhoc);
		break;
	}

	st->channel = tb[I_CHANNEL] ? blobmsg_get_u32(tb[I_CHANNEL]) : 0x0b;
	st->link_state = is_adhoc ? LINK_ADHOC : LINK_INFRA;

	has_adhoc_signal = tb[I_QUALITY_MAX] && tb[I_NOISE];
	if (has_adhoc_signal)
		adhoc_signal = (int32_t)blobmsg_get_u32(tb[I_QUALITY_MAX]) +
			       (int32_t)blobmsg_get_u32(tb[I_NOISE]);

	assoc = assoc_reply ? first_assoc(assoc_reply) : NULL;
	if (assoc) {
		parse_table(assoc_policy, at, assoc);
		if (is_adhoc) {
			int sig = has_adhoc_signal ? adhoc_signal : quality;

			if (at[A_SIGNAL_AVG])
				sig = (int32_t)blobmsg_get_u32(at[A_SIGNAL_AVG]);
			else if (at[A_SIGNAL])
				sig = (int32_t)blobmsg_get_u32(at[A_SIGNAL]);
			st->avg_rssi = clamp(sig, -71, -1);
		} else {
			st->avg_rssi = quality;
		}
		tx[0] = NULL;
		if (at[A_TX])
			parse_table(rate_policy, tx, at[A_TX]);
		st->tx_rate = tx[0] ? tx_rate_code(blobmsg_get_u32(tx[0])) : RATE_1;
	} else if (is_adhoc) {
		st->avg_rssi = clamp(has_adhoc_signal ? adhoc_signal : quality, -71, -1);
	}
	st->radio_state = RADIO_ASSOCIATED;
}

void status_update(void)
{
	struct adapter_status *st = &xb.st;
	struct blob_attr *info = NULL, *assoc = NULL, *cfg_blob;
	enum wpa_state wpa = WPA_UNKNOWN;
	struct wifi_iface cfg;
	bool up = false, has_iface, is_adhoc;
	char mode[16] = "";

	has_iface = radio_has_iface(&up);
	st->radio_active = up;

	uci_get_opt("wireless", "wifinet0", "mode", mode, sizeof(mode));
	is_adhoc = !strcmp(mode, "adhoc");
	cfg_blob = wifi_iface_get("wifinet0", &cfg);

	if (has_iface) {
		st->radio_state = RADIO_ASSOCIATED;
		ub_call_str("iwinfo", "info", "device", IFNAME, &info);
		ub_call_str("iwinfo", "assoclist", "device", IFNAME, &assoc);
		wpa = wpa_iface_state();
	} else {
		st->radio_state = RADIO_IDLE;
	}

	if (info) {
		apply_info(info, assoc, wpa, cfg_blob ? &cfg : NULL, is_adhoc);
	} else if (is_adhoc) {
		st->has_bssid = false;
		st->auth_status = AUTH_AUTHENTICATED;
		st->link_state = LINK_ADHOC;
		st->avg_rssi = clamp(st->avg_rssi, -71, -1);
		st->radio_state = RADIO_ASSOCIATED;
	} else {
		st->has_bssid = false;
		st->ssid[0] = 0;
		st->auth_status = AUTH_OPEN_OR_IDLE;
		st->channel = 0x0b;
		st->link_state = LINK_NONE;
		st->auth_algorithm = ALG_OPEN;
		st->avg_rssi = 0;
		st->auth_type = AUTHT_OPEN;
		st->tx_rate = RATE_NONE;
		st->radio_state = RADIO_IDLE;
	}

	free(info);
	free(assoc);
	free(cfg_blob);
}
