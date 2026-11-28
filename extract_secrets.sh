#!/usr/bin/env bash

set -e

XBE="$1"
[ -z "$XBE" ] && { echo "usage: $0 <xonlinedash.xbe>" >&2; exit 1; }
[ -r "$XBE" ] || { echo "$XBE: not readable" >&2; exit 1; }

if command -v sha256sum >/dev/null 2>&1; then
  XBE_HASH=$(sha256sum "$XBE" | cut -d' ' -f1)
else
  XBE_HASH=$(shasum -a 256 "$XBE" | cut -d' ' -f1)
fi

SALT_LEN=117
COMPAT_LEN=84
KEY_STRIDE=4

case "$XBE_HASH" in
  b8eb97cdedfe0e89d1f63d308b82feadb3d5b3b5c0f3a5c9f718141eecf53f80)  # XDK rev 5933 (build 185ead00)
    SALT_OFF=0x16008; COMPAT_OFF=0x16080; KEY_OFF=0x92166 ;;
  ba5baea46a4484bc848812ce1b855433ba349c29ffd18f253e7fc4ac6ea6157f)  # XDK rev 5849.6 / 5849.17 (2005-03)
    SALT_OFF=0x16098; COMPAT_OFF=0x16110; KEY_OFF=0x92986 ;;
  *)
    echo "$XBE: sha256 $XBE_HASH is not a known build; add its offsets to the case" >&2
    exit 1 ;;
esac

slice() { dd if="$XBE" bs=1 skip=$(($1)) count=$(($2)) 2>/dev/null; }
to_hex() { od -An -tx1 | tr -d ' \n'; }

HMAC_SALT=$(slice $SALT_OFF $SALT_LEN | to_hex)
COMPAT_STRING=$(slice $COMPAT_OFF $COMPAT_LEN | to_hex)
HMAC_SALT_TXT=$(slice $SALT_OFF $SALT_LEN)
COMPAT_STRING_TXT=$(slice $COMPAT_OFF $COMPAT_LEN)

HMAC_KEY_RAW=$(slice $KEY_OFF $((16 * KEY_STRIDE)) | to_hex)
HMAC_KEY=""
for ((i = 0; i < 16 * KEY_STRIDE * 2; i += 2 * KEY_STRIDE)); do HMAC_KEY+=${HMAC_KEY_RAW:i:2}; done

cat <<EOF
Following two strings should be sensible english:
$HMAC_SALT_TXT
$COMPAT_STRING_TXT
In that case, your secrets are the following:
- HMAC key: "$HMAC_KEY"
- HMAC salt: "$HMAC_SALT"
- Compatibility string: "$COMPAT_STRING"
EOF
