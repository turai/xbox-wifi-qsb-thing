#!/bin/sh
# usage: precompile-ucode.sh <rootfs> <host ucode>

set -e

ROOT="$1"
UCODE="$2"

# Absolute imports would resolve on the build host, so they are rewritten
# to relative ones padded to the same length: the bytecode keeps source
# offsets, and this way it stays identical to what the device would produce.
rewrite_imports() {
	rel_dir="$1"
	src="$2"
	for p in $(sed -n "s#.*from *[\"']\(/[^\"']*\)[\"'].*#\1#p" "$src"); do
		rel=$(realpath -m --relative-to="$rel_dir" "$p")
		n=$((${#p} - ${#rel}))
		if [ $n -lt 2 ]; then
			echo "precompile-ucode: cannot rewrite import $p in $src" >&2
			return 1
		fi
		pad=""
		if [ $((n % 2)) -eq 1 ]; then
			pad=".//"
			n=$((n - 3))
		fi
		while [ $n -gt 0 ]; do
			pad="./$pad"
			n=$((n - 2))
		done
		sed -i "s#\([\"']\)$p\([\"']\)#\1$pad$rel\2#" "$src"
	done
}

compile() {
	rel_dir="$1"
	dir="$ROOT$1"
	file="$2"
	shift 2
	[ -f "$dir/$file" ] || return 0
	cp "$dir/$file" "$dir/.$file.src"
	rewrite_imports "$rel_dir" "$dir/.$file.src"
	(cd "$dir" && "$UCODE" -c -s "$@" \
		-L "$ROOT/usr/share/ucode/*.uc" -L "$ROOT/usr/lib/ucode/*.so" \
		-o "$file.bc" ".$file.src")
	rm -f "$dir/.$file.src"
	mv "$dir/$file.bc" "$dir/$file"
	chmod 755 "$dir/$file"
}

compile /lib/netifd main.uc
compile /lib/netifd wireless.uc
compile /lib/netifd/wireless mac80211.sh
compile /usr/share/hostap wpa_supplicant.uc -L "$ROOT/usr/share/hostap/*.uc"
compile /usr/share/hostap wdev.uc -L "$ROOT/usr/share/hostap/*.uc"
