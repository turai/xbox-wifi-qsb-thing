#include <arpa/inet.h>
#include <errno.h>
#include <net/if.h>
#include <stdarg.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <time.h>

#include "xboxd.h"

#define STATUS_INTERVAL_MS 900

struct xboxd xb = { .xpp_fd = -1, .fw_fd = -1 };

void die(const char *fmt, ...)
{
	va_list ap;

	fputs("FATAL xboxd: ", stderr);
	va_start(ap, fmt);
	vfprintf(stderr, fmt, ap);
	va_end(ap);
	fputc('\n', stderr);
	exit(1);
}

uint64_t now_ms(void)
{
	struct timespec ts;

	clock_gettime(CLOCK_MONOTONIC, &ts);
	return (uint64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

void mac_to_str(const uint8_t mac[6], char out[18])
{
	snprintf(out, 18, "%02x:%02x:%02x:%02x:%02x:%02x",
		 mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]);
}

static bool parse_hex_byte(const char *s, size_t len, uint8_t *out)
{
	unsigned int v = 0;
	size_t i;

	if (!len)
		return false;
	for (i = 0; i < len; i++) {
		int c = s[i];

		if (c >= '0' && c <= '9')
			v = v * 16 + c - '0';
		else if (c >= 'a' && c <= 'f')
			v = v * 16 + c - 'a' + 10;
		else if (c >= 'A' && c <= 'F')
			v = v * 16 + c - 'A' + 10;
		else
			return false;
		if (v > 0xff)
			return false;
	}
	*out = v;
	return true;
}

static size_t split_mac(const char *s, uint8_t mac[6], bool lenient)
{
	size_t n = 0;

	while (n < 6) {
		size_t len = strcspn(s, ":");
		uint8_t b = 0;

		if (parse_hex_byte(s, len, &b) || lenient)
			mac[n++] = b;
		if (!s[len])
			break;
		s += len + 1;
	}
	return n;
}

void str_to_mac(const char *s, uint8_t mac[6])
{
	memset(mac, 0, 6);
	split_mac(s, mac, true);
}

bool mac_is_zero(const uint8_t mac[6])
{
	static const uint8_t zero[6];

	return !memcmp(mac, zero, 6);
}

void bytes_to_hex(const uint8_t *in, size_t len, char *out)
{
	size_t i;

	for (i = 0; i < len; i++)
		sprintf(out + i * 2, "%02x", in[i]);
	out[len * 2] = 0;
}

bool hex_decode(const char *hex, uint8_t *out, size_t len)
{
	size_t i;

	if (strlen(hex) != len * 2)
		return false;
	for (i = 0; i < len; i++)
		if (!parse_hex_byte(hex + i * 2, 2, &out[i]))
			return false;
	return true;
}

bool starts_with(const char *s, const char *prefix)
{
	return s && !strncmp(s, prefix, strlen(prefix));
}

static void read_if_mac(const char *ifname)
{
	char path[64], line[32];
	uint8_t mac[6];
	FILE *f;

	snprintf(path, sizeof(path), "/sys/class/net/%s/address", ifname);
	f = fopen(path, "r");
	if (!f || !fgets(line, sizeof(line), f))
		die("invalid mac address");
	fclose(f);
	line[strcspn(line, "\r\n")] = 0;
	if (split_mac(line, mac, false) != 6)
		die("invalid mac address");
	memcpy(xb.if_mac, mac, 6);
}

static void load_secrets(void)
{
	static const struct blobmsg_policy policy[] = {
		{ "hmac_key", BLOBMSG_TYPE_STRING },
		{ "hmac_salt", BLOBMSG_TYPE_STRING },
		{ "copyright", BLOBMSG_TYPE_STRING },
	};
	struct blob_attr *values, *tb[3];

	values = uci_get("xboxd", "secrets");
	if (!values)
		die("error reading oem secrets from uci");
	parse_table(policy, tb, values);
	if (!tb[0] || !hex_decode(blobmsg_get_string(tb[0]), xb.hmac_key, sizeof(xb.hmac_key)))
		die("hmac key is invalid hex");
	if (!tb[1] || !hex_decode(blobmsg_get_string(tb[1]), xb.hmac_salt, sizeof(xb.hmac_salt)))
		die("hmac salt is invalid hex");
	if (!tb[2] || !hex_decode(blobmsg_get_string(tb[2]), xb.copyright, sizeof(xb.copyright)))
		die("copyright is invalid hex");
	free(values);
}

static void load_config(void)
{
	char v[64];

	if (!uci_get_opt("wireless", "radio0", "country", v, sizeof(v))) {
		xb.st.regulatory_domain = regulatory_domain(v);
		xb.st.adhoc_channel = adhoc_channel(v);
	}
	load_secrets();
	if (!uci_get_opt("xboxd", "console", "mac_addr", v, sizeof(v)) && v[0] &&
	    strcmp(v, "00:00:00:00:00:00"))
		str_to_mac(v, xb.paired);
	if (!uci_get_opt("xboxd", "console", "last_dhcp_ip", v, sizeof(v)) && v[0] &&
	    strcmp(v, "0.0.0.0"))
		inet_pton(AF_INET, v, xb.st.current_ip);
}

static void epoll_add(int ep, int fd)
{
	struct epoll_event ev = { .events = EPOLLIN, .data.fd = fd };

	if (epoll_ctl(ep, EPOLL_CTL_ADD, fd, &ev))
		die("epoll_ctl: %s", strerror(errno));
}

static void run(void)
{
	struct epoll_event events[2];
	struct wpa_event wev;
	struct xpp_req req;
	uint8_t buf[1500];
	uint64_t next_update = now_ms() + STATUS_INTERVAL_MS, now;
	int ep, n, i;

	ep = epoll_create1(EPOLL_CLOEXEC);
	if (ep < 0)
		die("epoll_create1: %s", strerror(errno));
	epoll_add(ep, xb.xpp_fd);
	epoll_add(ep, xb.ubus->sock.fd);

	for (;;) {
		while (wpa_event_pop(&wev))
			status_apply_event(&wev);

		now = now_ms();
		n = epoll_wait(ep, events, ARRAY_SIZE(events),
			       next_update > now ? (int)(next_update - now) : 0);
		if (n < 0 && errno != EINTR)
			die("epoll_wait: %s", strerror(errno));

		for (i = 0; i < n; i++) {
			if (events[i].data.fd == xb.ubus->sock.fd)
				ub_handle();
			else if (!xpp_recv(buf, sizeof(buf), &req))
				handle_packet(&req);
		}

		if (now_ms() >= next_update) {
			status_update();
			next_update = now_ms() + STATUS_INTERVAL_MS;
		}
	}
}

int main(void)
{
	char ifname[IF_NAMESIZE];

	ub_init();

	if (uci_get_opt("xboxd", "bridge", "wired_interface", ifname, sizeof(ifname)))
		die("wired interface name can't be queried from uci");
	xb.if_index = if_nametoindex(ifname);
	if (!xb.if_index)
		die("wired interface is missing");
	read_if_mac(ifname);
	log_dbg("Listening on interface id %d", xb.if_index);

	status_init();
	settings_load();
	ub_subscribe_wpa();
	scan_list_load();
	status_update();
	load_config();

	xb.xpp_fd = xpp_open(xb.if_index);
	if (xb.xpp_fd < 0)
		die("error listening for xpp traffic: %s", strerror(errno));

	run();
	return 0;
}
