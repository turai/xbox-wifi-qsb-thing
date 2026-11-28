#!/bin/sh

[ "$ACTION" = "add" ] || exit 0

IP="/sbin/ip"
TC="/sbin/tc"
UCI="/sbin/uci"

WIRED_IFACE="$("$UCI" -q get xboxd.bridge.wired_interface)"
WIRELESS_IFACE="phy0"
WIRELESS_IFACE_XDK="phy0-xdk"

[ -n "$WIRED_IFACE" ] || exit 0

case "$INTERFACE" in
	"$WIRED_IFACE"|"$WIRELESS_IFACE"|"$WIRELESS_IFACE_XDK") ;;
	*) exit 0 ;;
esac

ADHOC=0
if [ "$("$UCI" -q get wireless.wifinet0.mode)" = "adhoc" ]; then
	ADHOC=1
fi

[ -n "$WIRELESS_IFACE" ] || exit 0
[ -d "/sys/class/net/$WIRED_IFACE" ] && [ -d "/sys/class/net/$WIRELESS_IFACE" ] || exit 0

PAIRED_CONSOLE_MACADDR="$("$UCI" -q get xboxd.console.mac_addr)"
XDK_MODE_SETTING="$("$UCI" -q get xboxd.settings.xdk_mode)"

XDK=0
if [ "$XDK_MODE_SETTING" = "1" ] && [ "$ADHOC" = 0 ] \
	&& [ -d "/sys/class/net/$WIRELESS_IFACE_XDK" ]; then
	case "$PAIRED_CONSOLE_MACADDR" in
		""|00:00:00:00:00:00) ;;
		*)
			XDK=1
			XDK_MAC="${PAIRED_CONSOLE_MACADDR%:*}:$(printf %02x $(((0x${PAIRED_CONSOLE_MACADDR##*:} + 1) % 256)))"
			;;
	esac
fi

for d in "$WIRED_IFACE" "$WIRELESS_IFACE" "$WIRELESS_IFACE_XDK"; do
	[ -n "$d" ] && "$TC" qdisc del dev "$d" clsact 2> /dev/null
done

"$TC" qdisc add dev "$WIRED_IFACE" clsact
"$TC" qdisc add dev "$WIRELESS_IFACE" clsact

"$TC" filter add dev "$WIRED_IFACE" ingress prio 1 protocol 0x886f matchall action ok
"$TC" filter add dev "$WIRELESS_IFACE" ingress prio 1 protocol 0x888e matchall action ok

if [ "$XDK" = 1 ]; then
	"$TC" qdisc add dev "$WIRELESS_IFACE_XDK" clsact
	"$TC" filter add dev "$WIRELESS_IFACE_XDK" ingress prio 1 protocol 0x888e matchall action ok
	"$TC" filter add dev "$WIRED_IFACE" ingress prio 2 protocol all u32 \
		match ether src "$XDK_MAC" action mirred egress redirect dev "$WIRELESS_IFACE_XDK"
	"$TC" filter add dev "$WIRELESS_IFACE_XDK" ingress prio 2 protocol all u32 \
		match u8 1 1 at -14 action drop
	"$TC" filter add dev "$WIRELESS_IFACE_XDK" ingress prio 3 matchall \
		action mirred egress redirect dev "$WIRED_IFACE"
fi

"$TC" filter add dev "$WIRED_IFACE" ingress prio 3 matchall action mirred egress redirect dev "$WIRELESS_IFACE"
"$TC" filter add dev "$WIRELESS_IFACE" ingress prio 2 matchall action mirred egress redirect dev "$WIRED_IFACE"

"$IP" link set "$WIRED_IFACE" promisc on