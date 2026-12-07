#include <string.h>

#include "xboxd.h"

#define SETTINGS_MAX_PAYLOAD 1008

struct setting {
	uint8_t tag;
	uint8_t len;
	const char *option;
	bool (*load)(const char *value);
	void (*get)(uint8_t *value);
	bool (*apply)(const uint8_t *value);
};

struct setting_tlv {
	const struct setting *setting;
	const uint8_t *value;
};

static bool xdk_load(const char *v)
{
	if (strcmp(v, "0") && strcmp(v, "1"))
		return false;
	xb.xdk_mode = v[0] == '1';
	return true;
}

static void xdk_get(uint8_t *v)
{
	v[0] = xb.xdk_mode;
}

static bool xdk_apply(const uint8_t *v)
{
	bool enabled = v[0] == 1;

	if (xb.xdk_mode == enabled || xb.st.link_state == LINK_ADHOC)
		return false;
	uci_set("xboxd", "settings", &(struct uci_kv){ "xdk_mode", enabled ? "1" : "0" }, 1);
	if (xb.st.link_state != LINK_INFRA)
		return false;
	uci_set("wireless", "wifinet1", &(struct uci_kv){ "disabled", enabled ? "0" : "1" }, 1);
	return true;
}

/* apply returns true when the change needs a wireless restart */
static const struct setting settings[] = {
	{ 0x01, 1, "xdk_mode", xdk_load, xdk_get, xdk_apply },
};

static const struct setting *find_setting(uint8_t tag)
{
	size_t i;

	for (i = 0; i < ARRAY_SIZE(settings); i++)
		if (settings[i].tag == tag)
			return &settings[i];
	return NULL;
}

void settings_load(void)
{
	char v[64];
	size_t i;

	for (i = 0; i < ARRAY_SIZE(settings); i++)
		if (uci_get_opt("xboxd", "settings", settings[i].option, v, sizeof(v)) ||
		    !settings[i].load(v))
			die("error reading user settings from uci");
}

static bool parse_settings(const struct xpp_req *req, struct setting_tlv *tlvs, size_t *num)
{
	const uint8_t *p = req->payload;
	const struct setting *s;
	size_t i, pos = 1;

	if (req->len < 1)
		return false;
	*num = p[0];
	for (i = 0; i < *num; i++) {
		if (pos + 2 > req->len)
			return false;
		s = find_setting(p[pos]);
		if (!s || p[pos + 1] != s->len || pos + 2 + s->len > req->len)
			return false;
		tlvs[i].setting = s;
		tlvs[i].value = p + pos + 2;
		pos += 2 + s->len;
	}
	return true;
}

static void send_settings(const struct xpp_req *req, uint8_t type,
			  const struct setting_tlv *tlvs, size_t num)
{
	uint8_t p[SETTINGS_MAX_PAYLOAD] = { 0 };
	size_t i, n = 1;

	for (i = 0; i < num; i++) {
		const struct setting *s = tlvs[i].setting;

		if (n + 2 + s->len > sizeof(p))
			break;
		p[n++] = s->tag;
		p[n++] = s->len;
		s->get(p + n);
		n += s->len;
		p[0]++;
	}
	xpp_send(req, type, p, (n + 3) & ~3);
}

void handle_settings(const struct xpp_req *req)
{
	struct setting_tlv tlvs[255];
	size_t num;

	if (parse_settings(req, tlvs, &num))
		send_settings(req, XPP_SETTINGS_RSP, tlvs, num);
}

void handle_settings_update(const struct xpp_req *req)
{
	struct setting_tlv tlvs[255];
	bool restart = false;
	size_t num, i;

	if (!parse_settings(req, tlvs, &num))
		return;

	for (i = 0; i < num; i++)
		restart |= tlvs[i].setting->apply(tlvs[i].value);
	uci_commit("xboxd");
	if (restart) {
		uci_commit("wireless");
		restart_wireless();
	}
	settings_load();
	send_settings(req, XPP_SETTINGS_UPDATE_RSP, tlvs, num);
}
