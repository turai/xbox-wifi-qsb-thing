#include <signal.h>
#include <string.h>

#include "xboxd.h"

#define UBUS_TIMEOUT_MS 10000
#define WPA_QUEUE_LEN 32

static struct blob_buf buf;
static struct ubus_subscriber wpa_sub;
static struct wpa_event wpa_queue[WPA_QUEUE_LEN];
static unsigned int wpa_head, wpa_tail;

static const char *const wpa_state_names[] = {
	[WPA_SCANNING] = "SCANNING",
	[WPA_AUTHENTICATING] = "AUTHENTICATING",
	[WPA_ASSOCIATING] = "ASSOCIATING",
	[WPA_ASSOCIATED] = "ASSOCIATED",
	[WPA_4WAY_HANDSHAKE] = "4WAY_HANDSHAKE",
	[WPA_GROUP_HANDSHAKE] = "GROUP_HANDSHAKE",
	[WPA_COMPLETED] = "COMPLETED",
	[WPA_DISCONNECTED] = "DISCONNECTED",
	[WPA_INACTIVE] = "INACTIVE",
	[WPA_INTERFACE_DISABLED] = "INTERFACE_DISABLED",
};

enum wpa_state wpa_state_parse(const char *s)
{
	size_t i;

	for (i = 1; i < ARRAY_SIZE(wpa_state_names); i++)
		if (!strcmp(s, wpa_state_names[i]))
			return i;
	return WPA_UNKNOWN;
}

enum {
	WS_STATE,
	WS_FREQUENCY,
	WS_SEC_CHAN_OFFSET,
	__WS_MAX
};

static const struct blobmsg_policy wpa_status_policy[__WS_MAX] = {
	[WS_STATE] = { "state", BLOBMSG_TYPE_STRING },
	[WS_FREQUENCY] = { "frequency", BLOBMSG_TYPE_INT32 },
	[WS_SEC_CHAN_OFFSET] = { "sec_chan_offset", BLOBMSG_TYPE_INT32 },
};

/* wpa_supplicant only reports frequency/sec_chan_offset with a current bss,
 * status without them is treated as missing */
static enum wpa_state wpa_status_parse(struct blob_attr *msg)
{
	struct blob_attr *tb[__WS_MAX];

	parse_reply(wpa_status_policy, tb, msg);
	if (!tb[WS_STATE] || !tb[WS_FREQUENCY] || !tb[WS_SEC_CHAN_OFFSET])
		return WPA_UNKNOWN;
	return wpa_state_parse(blobmsg_get_string(tb[WS_STATE]));
}

enum wpa_state wpa_iface_state(void)
{
	struct blob_attr *reply;
	enum wpa_state state;

	if (ub_call_str("wpa_supplicant", "iface_status", "name", IFNAME, &reply))
		return WPA_UNKNOWN;
	state = wpa_status_parse(reply);
	free(reply);
	return state;
}

static int wpa_notify_cb(struct ubus_context *ctx, struct ubus_object *obj,
			 struct ubus_request_data *req, const char *method,
			 struct blob_attr *msg)
{
	static const struct blobmsg_policy name_policy[] = {
		{ "name", BLOBMSG_TYPE_STRING },
	};
	struct blob_attr *tb[1];
	struct wpa_event ev = { 0 };

	parse_reply(name_policy, tb, msg);
	if (!tb[0])
		return 0;

	if (!strcmp(method, "iface.add")) {
		ev.type = WPA_EV_ADD;
	} else if (!strcmp(method, "iface.remove")) {
		ev.type = WPA_EV_REMOVE;
	} else if (!strcmp(method, "iface.state")) {
		ev.type = WPA_EV_STATE;
		ev.state = wpa_status_parse(msg);
		if (ev.state == WPA_UNKNOWN)
			return 0;
	} else {
		return 0;
	}

	snprintf(ev.name, sizeof(ev.name), "%s", blobmsg_get_string(tb[0]));
	if (wpa_tail - wpa_head < WPA_QUEUE_LEN)
		wpa_queue[wpa_tail++ % WPA_QUEUE_LEN] = ev;
	return 0;
}

bool wpa_event_pop(struct wpa_event *ev)
{
	if (wpa_head == wpa_tail)
		return false;
	*ev = wpa_queue[wpa_head++ % WPA_QUEUE_LEN];
	return true;
}

void wpa_events_clear(void)
{
	wpa_head = wpa_tail;
}

void ub_init(void)
{
	xb.ubus = ubus_connect(NULL);
	if (!xb.ubus)
		die("error connecting to ubus");
	/* uloop_init() hooks these for uloop_run(), which is never called here */
	signal(SIGINT, SIG_DFL);
	signal(SIGTERM, SIG_DFL);
}

void ub_subscribe_wpa(void)
{
	uint32_t id;

	if (ubus_lookup_id(xb.ubus, "wpa_supplicant", &id))
		die("wpa_supplicant object not found");
	wpa_sub.cb = wpa_notify_cb;
	if (ubus_register_subscriber(xb.ubus, &wpa_sub))
		die("error registering a new subscriber");
	if (ubus_subscribe(xb.ubus, &wpa_sub, id))
		die("couldn't subscribe for wpa_supplicant");
}

void ub_handle(void)
{
	ubus_handle_event(xb.ubus);
	if (xb.ubus->sock.eof)
		die("ubus connection lost");
}

static void reply_cb(struct ubus_request *req, int type, struct blob_attr *msg)
{
	struct blob_attr **out = req->priv;

	if (!*out && msg)
		*out = blob_memdup(msg);
}

int ub_call(const char *obj, const char *method, struct blob_attr *args, struct blob_attr **reply)
{
	static struct blob_buf empty;
	uint32_t id;
	int ret;

	if (reply)
		*reply = NULL;
	if (ubus_lookup_id(xb.ubus, obj, &id)) {
		log_err("%s object not found", obj);
		return -1;
	}
	if (!args) {
		blob_buf_init(&empty, 0);
		args = empty.head;
	}
	ret = ubus_invoke(xb.ubus, id, method, args, reply ? reply_cb : NULL, reply,
			  UBUS_TIMEOUT_MS);
	if (ret) {
		log_dbg("%s %s: %s", obj, method, ubus_strerror(ret));
		if (reply) {
			free(*reply);
			*reply = NULL;
		}
		return -1;
	}
	if (reply && !*reply)
		return -1;
	return 0;
}

int ub_call_str(const char *obj, const char *method, const char *key, const char *value,
		struct blob_attr **reply)
{
	struct blob_buf b = { 0 };
	int ret;

	blob_buf_init(&b, 0);
	blobmsg_add_string(&b, key, value);
	ret = ub_call(obj, method, b.head, reply);
	blob_buf_free(&b);
	return ret;
}

struct blob_attr *uci_get(const char *config, const char *section)
{
	static const struct blobmsg_policy policy[] = {
		{ "values", BLOBMSG_TYPE_TABLE },
	};
	struct blob_attr *reply, *tb[1], *values = NULL;

	blob_buf_init(&buf, 0);
	blobmsg_add_string(&buf, "config", config);
	blobmsg_add_string(&buf, "section", section);
	if (ub_call("uci", "get", buf.head, &reply))
		return NULL;
	parse_reply(policy, tb, reply);
	if (tb[0])
		values = blob_memdup(tb[0]);
	free(reply);
	return values;
}

int uci_get_opt(const char *config, const char *section, const char *option, char *out, size_t len)
{
	static const struct blobmsg_policy policy[] = {
		{ "value", BLOBMSG_TYPE_STRING },
	};
	struct blob_attr *reply, *tb[1];
	int ret = -1;

	blob_buf_init(&buf, 0);
	blobmsg_add_string(&buf, "config", config);
	blobmsg_add_string(&buf, "section", section);
	blobmsg_add_string(&buf, "option", option);
	if (ub_call("uci", "get", buf.head, &reply))
		return -1;
	parse_reply(policy, tb, reply);
	if (tb[0]) {
		snprintf(out, len, "%s", blobmsg_get_string(tb[0]));
		ret = 0;
	}
	free(reply);
	return ret;
}

int uci_set(const char *config, const char *section, const struct uci_kv *kv, size_t n)
{
	void *values;
	size_t i;

	blob_buf_init(&buf, 0);
	blobmsg_add_string(&buf, "config", config);
	blobmsg_add_string(&buf, "section", section);
	values = blobmsg_open_table(&buf, "values");
	for (i = 0; i < n; i++)
		if (kv[i].value)
			blobmsg_add_string(&buf, kv[i].key, kv[i].value);
	blobmsg_close_table(&buf, values);
	return ub_call("uci", "set", buf.head, NULL);
}

int uci_delete(const char *config, const char *section, const char *option)
{
	blob_buf_init(&buf, 0);
	blobmsg_add_string(&buf, "config", config);
	blobmsg_add_string(&buf, "section", section);
	blobmsg_add_string(&buf, "option", option);
	return ub_call("uci", "delete", buf.head, NULL);
}

int uci_commit(const char *config)
{
	blob_buf_init(&buf, 0);
	blobmsg_add_string(&buf, "config", config);
	return ub_call("uci", "commit", buf.head, NULL);
}

enum {
	WI_MODE,
	WI_MACADDR,
	WI_BSSID,
	WI_SSID,
	WI_KEY,
	WI_KEY1,
	WI_ENCRYPTION,
	WI_DISABLED,
	__WI_MAX
};

struct blob_attr *wifi_iface_get(const char *section, struct wifi_iface *w)
{
	static const struct blobmsg_policy policy[__WI_MAX] = {
		[WI_MODE] = { "mode", BLOBMSG_TYPE_STRING },
		[WI_MACADDR] = { "macaddr", BLOBMSG_TYPE_STRING },
		[WI_BSSID] = { "bssid", BLOBMSG_TYPE_STRING },
		[WI_SSID] = { "ssid", BLOBMSG_TYPE_STRING },
		[WI_KEY] = { "key", BLOBMSG_TYPE_STRING },
		[WI_KEY1] = { "key1", BLOBMSG_TYPE_STRING },
		[WI_ENCRYPTION] = { "encryption", BLOBMSG_TYPE_STRING },
		[WI_DISABLED] = { "disabled", BLOBMSG_TYPE_STRING },
	};
	struct blob_attr *values, *tb[__WI_MAX];
	const char *disabled;

	values = uci_get("wireless", section);
	if (!values)
		return NULL;
	parse_table(policy, tb, values);
	if (!tb[WI_MODE] || !tb[WI_DISABLED]) {
		free(values);
		return NULL;
	}
	disabled = blobmsg_get_string(tb[WI_DISABLED]);
	if (strcmp(disabled, "0") && strcmp(disabled, "1")) {
		free(values);
		return NULL;
	}

#define OPT(i) (tb[i] ? blobmsg_get_string(tb[i]) : NULL)
	w->mode = OPT(WI_MODE);
	w->macaddr = OPT(WI_MACADDR);
	w->bssid = OPT(WI_BSSID);
	w->ssid = OPT(WI_SSID);
	w->key = OPT(WI_KEY);
	w->key1 = OPT(WI_KEY1);
	w->encryption = tb[WI_ENCRYPTION] ? blobmsg_get_string(tb[WI_ENCRYPTION]) : "";
	w->disabled = disabled[0] == '1';
#undef OPT
	return values;
}
