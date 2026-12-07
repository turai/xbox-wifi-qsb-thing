#include <arpa/inet.h>
#include <errno.h>
#include <linux/if_packet.h>
#include <net/ethernet.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

#include "xboxd.h"

#define XPP_ETHERTYPE 0x886f
#define ETH_HDR_LEN 14
#define XPP_HDR_LEN 12
#define XPP_MAX_FRAME 1514

int xpp_open(int if_index)
{
	struct sockaddr_ll addr = {
		.sll_family = AF_PACKET,
		.sll_protocol = htons(XPP_ETHERTYPE),
		.sll_ifindex = if_index,
	};
	int fd;

	fd = socket(AF_PACKET, SOCK_RAW | SOCK_NONBLOCK | SOCK_CLOEXEC, htons(XPP_ETHERTYPE));
	if (fd < 0)
		return -1;
	if (bind(fd, (struct sockaddr *)&addr, sizeof(addr)) < 0) {
		close(fd);
		return -1;
	}
	return fd;
}

int xpp_recv(uint8_t *buf, size_t size, struct xpp_req *req)
{
	ssize_t n;
	size_t body;

	n = recv(xb.xpp_fd, buf, size, 0);
	if (n < 0) {
		if (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR)
			return -1;
		die("xpp socket is broken: %s", strerror(errno));
	}

	if ((size_t)n < ETH_HDR_LEN + XPP_HDR_LEN ||
	    buf[12] != (XPP_ETHERTYPE >> 8) || buf[13] != (XPP_ETHERTYPE & 0xff) ||
	    memcmp(buf + 14, "XBOX", 4) || buf[20] < 3) {
		log_err("Received malformed XPP data");
		return -1;
	}

	body = buf[20] * 4 - XPP_HDR_LEN;
	if (ETH_HDR_LEN + XPP_HDR_LEN + body > (size_t)n) {
		log_err("Received truncated XPP data");
		return -1;
	}

	memcpy(req->src, buf + 6, 6);
	req->version = buf[18];
	req->subversion = buf[19];
	req->type = buf[21];
	req->xid = buf[22] << 8 | buf[23];
	req->payload = buf + ETH_HDR_LEN + XPP_HDR_LEN;
	req->len = body;
	log_dbg("Request: type 0x%02x xid %u len %zu", req->type, req->xid, req->len);
	return 0;
}

static uint16_t inet_csum(const uint8_t *p, size_t len)
{
	uint32_t sum = 0;
	size_t i;

	for (i = 0; i + 1 < len; i += 2)
		sum += p[i] << 8 | p[i + 1];
	if (len & 1)
		sum += p[len - 1] << 8;
	while (sum >> 16)
		sum = (sum & 0xffff) + (sum >> 16);
	return ~sum;
}

void xpp_send(const struct xpp_req *req, uint8_t type, const uint8_t *payload, size_t len)
{
	uint8_t frame[XPP_MAX_FRAME] = { 0 };
	struct sockaddr_ll addr = {
		.sll_family = AF_PACKET,
		.sll_ifindex = xb.if_index,
		.sll_halen = 6,
	};
	size_t body = (len + 3) & ~3;
	size_t total = ETH_HDR_LEN + XPP_HDR_LEN + body;
	uint16_t csum;

	if (total > sizeof(frame)) {
		log_err("XPP response too large");
		return;
	}

	memcpy(frame, req->src, 6);
	memcpy(frame + 6, xb.if_mac, 6);
	frame[12] = XPP_ETHERTYPE >> 8;
	frame[13] = XPP_ETHERTYPE & 0xff;
	memcpy(frame + 14, "XBOX", 4);
	frame[18] = req->version;
	frame[19] = req->subversion;
	frame[20] = (XPP_HDR_LEN + body) / 4;
	frame[21] = type;
	frame[22] = req->xid >> 8;
	frame[23] = req->xid & 0xff;
	memcpy(frame + ETH_HDR_LEN + XPP_HDR_LEN, payload, len);

	csum = inet_csum(frame + ETH_HDR_LEN, total - ETH_HDR_LEN);
	frame[24] = csum >> 8;
	frame[25] = csum & 0xff;

	memcpy(addr.sll_addr, req->src, 6);
	if (sendto(xb.xpp_fd, frame, total, 0, (struct sockaddr *)&addr, sizeof(addr)) < 0)
		log_err("xpp send failed: %s", strerror(errno));
}
