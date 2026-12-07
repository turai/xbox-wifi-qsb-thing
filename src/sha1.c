#include <string.h>

#include "xboxd.h"

#define ROL(x, n) (((x) << (n)) | ((x) >> (32 - (n))))

static void sha1_block(struct sha1_ctx *c, const uint8_t *p)
{
	uint32_t w[80], a, b, cc, d, e, f, k, t;
	int i;

	for (i = 0; i < 16; i++)
		w[i] = (uint32_t)p[i * 4] << 24 | (uint32_t)p[i * 4 + 1] << 16 |
		       (uint32_t)p[i * 4 + 2] << 8 | p[i * 4 + 3];
	for (; i < 80; i++)
		w[i] = ROL(w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16], 1);

	a = c->h[0];
	b = c->h[1];
	cc = c->h[2];
	d = c->h[3];
	e = c->h[4];
	for (i = 0; i < 80; i++) {
		if (i < 20) {
			f = (b & cc) | (~b & d);
			k = 0x5a827999;
		} else if (i < 40) {
			f = b ^ cc ^ d;
			k = 0x6ed9eba1;
		} else if (i < 60) {
			f = (b & cc) | (b & d) | (cc & d);
			k = 0x8f1bbcdc;
		} else {
			f = b ^ cc ^ d;
			k = 0xca62c1d6;
		}
		t = ROL(a, 5) + f + e + k + w[i];
		e = d;
		d = cc;
		cc = ROL(b, 30);
		b = a;
		a = t;
	}
	c->h[0] += a;
	c->h[1] += b;
	c->h[2] += cc;
	c->h[3] += d;
	c->h[4] += e;
}

void sha1_init(struct sha1_ctx *c)
{
	static const uint32_t iv[5] = {
		0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0
	};

	memcpy(c->h, iv, sizeof(iv));
	c->len = 0;
}

void sha1_update(struct sha1_ctx *c, const void *data, size_t len)
{
	const uint8_t *p = data;
	size_t fill = c->len % 64;

	c->len += len;
	if (fill) {
		size_t n = 64 - fill < len ? 64 - fill : len;

		memcpy(c->buf + fill, p, n);
		p += n;
		len -= n;
		if (fill + n < 64)
			return;
		sha1_block(c, c->buf);
	}
	for (; len >= 64; p += 64, len -= 64)
		sha1_block(c, p);
	memcpy(c->buf, p, len);
}

void sha1_final(struct sha1_ctx *c, uint8_t out[20])
{
	uint64_t bits = c->len * 8;
	uint8_t pad[72] = { 0x80 };
	size_t fill = c->len % 64;
	size_t n = (fill < 56 ? 56 : 120) - fill;
	int i;

	for (i = 0; i < 8; i++)
		pad[n + i] = bits >> (56 - i * 8);
	sha1_update(c, pad, n + 8);
	for (i = 0; i < 20; i++)
		out[i] = c->h[i / 4] >> (24 - (i % 4) * 8);
}

void hmac_sha1_init(struct hmac_sha1_ctx *c, const uint8_t *key, size_t len)
{
	uint8_t k[64] = { 0 }, pad[64];
	int i;

	if (len > 64) {
		sha1_init(&c->inner);
		sha1_update(&c->inner, key, len);
		sha1_final(&c->inner, k);
	} else {
		memcpy(k, key, len);
	}

	for (i = 0; i < 64; i++)
		pad[i] = k[i] ^ 0x36;
	sha1_init(&c->inner);
	sha1_update(&c->inner, pad, 64);
	for (i = 0; i < 64; i++)
		pad[i] = k[i] ^ 0x5c;
	sha1_init(&c->outer);
	sha1_update(&c->outer, pad, 64);
}

void hmac_sha1_update(struct hmac_sha1_ctx *c, const void *data, size_t len)
{
	sha1_update(&c->inner, data, len);
}

void hmac_sha1_final(struct hmac_sha1_ctx *c, uint8_t out[20])
{
	uint8_t digest[20];

	sha1_final(&c->inner, digest);
	sha1_update(&c->outer, digest, sizeof(digest));
	sha1_final(&c->outer, out);
}
