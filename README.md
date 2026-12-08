# An internal WiFi adapter for the Original Xbox

**At this point, the project is public because I've decided it's good enough to no longer keep private. If you choose to build it, expect bugs and stability issues, especially with the Prom fork. Most features work, but there are minor issues here and there. I'm not aware of any major problems right now.**

This is a quick solder board carrying a router module, running OpenWrt. It makes the
Xbox think it's using the original MN-740 accessory, which I was never able to obtain.
It behaves exactly like one: it is an L2 bridge, supports the exact same raw Ethernet-based communication protocol, and adds a few extra opcodes (e.g. you can upgrade its firmware).

I first came up with this project when I was around 10 years old, and never expected to
have the skills, tools, or time to actually make it real.

The implementation is based mostly on what [Professor-jonny](https://github.com/professor-jonny/XboxWirelessAdapter)
and [agarmash](https://github.com/agarmash/XboxWirelessAdapter) provided,
plus my own deductions.

For firmware upgrades, extra functionality or general recovery, see my [PrometheOS fork](https://github.com/turai/PrometheOS-Firmware/tree/router-setup).

Some obligatory pictures of a slightly abused prototype. Don't worry — the final one looks almost exactly the same, although at the time of writing these are stuck at customs:
<img width="2048" height="1536" alt="image" src="https://github.com/user-attachments/assets/7643b22d-8dbe-40f9-a3c3-da7ca1c51fc2" />
<img width="1536" height="2048" alt="image" src="https://github.com/user-attachments/assets/cba34765-0b30-46c1-a338-d0b06660285a" />
<img width="1536" height="2048" alt="image" src="https://github.com/user-attachments/assets/542c2a4a-71b5-45b3-8d4d-69af762d6357" />


My goal was to keep the speeds I'd been getting over wired, which this can indeed achieve given a strong signal. Here's an example copying a game over to the hard drive using UnleashX's FTP server:

<img width="1068" height="237" alt="image" src="https://github.com/user-attachments/assets/0e087c7e-43ac-4155-aba7-610796325b65" />

Most speed testing was done using FATXplorer and my private gvfs-xdon client, with both giving the same 7-8MB/s speeds, same as wired. I don't have any screenshots of those, because I'm lazy.


All that being said, **I strongly do not recommend building this**, because of a major
compromise: the MagJack has to be removed from the motherboard. A single PHY shouldn't
have more than one set of magnetics connected to it at the same time. I don't know
whether it would get a link at all, work for a while, and then degrade the motherboard's PHY. I looked
into adding a new port to the switch reusing the existing hole on the back or maybe something else using a TS3L501E or similar, but populating it on the board would at least mean cutting the
existing MDI traces, which is irreversible for most people. Other ideas would make the QSB too tall, so it wouldn't fit under the motherboard. I don't mind; you probably do, which is why I listed other options that achieve roughly the same thing, though I don't think any of them reimplement the OEM accessory. At the moment, this information is not public.
In addition, there's a small plastic standoff right below the router that must be cut, or else you can't screw the board in without severe flexing.
Plus, you can't buy this from me — I made them for myself. I don't deal with the bullshit that comes with running a business and shipping.
If the above took your enthusiasm away, rightfully so — get this instead once it's released:
[Dark One Customs](https://www.darkonecustoms.com/store/p/xbox-wifi).
Another option is what [grumblymanx3495](https://discord.com/channels/770816616937160745/770816617499590668/1575310813357678612) posted on Discord. I can't find the repository for it.

## TODO
- You tell me what I missed, but don't ask for 5GHz on this hardware...

## AI use

AI was used for writing this README, finding bugs, and a few mundane
tasks, e.g. major boring refactors. No vibe coding was done. If someone finds this
project and sees room for improvement, pure vibe PRs are not welcome. This is a passion project — vibe coding would have made it all pointless. I enjoyed making it, and if you want to contribute, you should too. If you don't like my stance, fork it and do whatever you want; I don't care as long as you don't bother me with it.

The daemon was originally written in Rust by hand; the C version was ported from it by an LLM, to cut build times and binary size. The hand-written Rust version remains on the `master` branch.

The boot time and power consumption work on the C branch was also done by an LLM, directed by me and tested on the hardware. That covers the OpenWrt and U-Boot changes in `downstream.patch` (init order, RNG seeding, trimmed U-Boot, kernel size read from the image header, LZ4 rootfs, dropping unneeded services and drivers), precompiling the ucode scripts at image build time, remembering the infrastructure channel between boots, and reducing the daemon's idle polling. Together these took the time from power-on to WiFi link from ~22.7 s to ~12.4 s, and idle CPU usage from ~6% to ~2%.

The circuit and PCB layout are my own. Before publishing, an LLM cleaned up the KiCad project's metadata: standard reference designators, plain component values, and manufacturer, part number and DigiKey fields on each part. The connectivity was checked to be identical before and after.

# Assembly

The PCB was designed with hand assembly in mind, but there are a few hard-to-reach spots, so I recommend soldering the router module first.

## Required tools

- soldering iron
- solder
- solder paste (optional)
- flux
- Isopropyl alcohol
- desoldering braid
- desoldering gun (optional)
- hot plate, IR or regular (optional)
- bench power supply (optional)
- USB SPI programmer (modded to 3.3V if you have an older CH341A)
- USB UART dongle
- multimeter

## PCB

I personally prefer JLCPCB; this is not a strict requirement.

- 1.2mm thickness
- 4 layers
- stackup JLC04121H-3313
- castellations are not required — add a remark: proceed without castellated holes (they are going to email you regardless)
- a stencil is strongly recommended if you're not hand soldering. Set a custom size of 49x65mm and 3D print the STL found in the `pcb` folder; it's a jig generated from the board outline. Add another remark: everything removed from the paste layer, or outside the board outline, shouldn't be open on the stencil

You can go as low as 0.8mm; make sure to redraw the MDI traces after adjusting impedance. Depending on your board, the IDE connector pins might get in the way.

## BOM

You don't have to use the exact same capacitors, resistors, or LEDs. At the time of
ordering, these parts were in stock, cheap, or picked based on some kind of bias.
If LCSC is still an option for you, you can build this a lot cheaper — but since we got
cucktaxed by our almighty EU aristocrats, that isn't an option for me.
All components are 1206 unless obviously not.
The same manufacturers, part numbers and DigiKey links are also stored in the schematic's `Manufacturer`, `MPN` and `DigiKey` fields.

- C1: 22 µF ceramic, X7R, 10V (at least 6.3V); [KEMET C1206C226K8RACTU](https://www.digikey.hu/en/products/detail/kemet/C1206C226K8RACTU/5267610)
- C2: 10 µF ceramic, X7R, 35V (at least 25V); [Samsung Electro-Mechanics CL31B106KLHNNNE](https://www.digikey.hu/en/products/detail/samsung-electro-mechanics/CL31B106KLHNNNE/3888761)
- C3: 100 µF tantalum, 6.3V (at least 6.3V); [KYOCERA AVX F930J107KAA](https://www.digikey.hu/en/products/detail/kyocera-avx/F930J107KAA/4005275)
- C4: 100 nF ceramic, X7R, 250V (at least 6.3V); [Johanson Dielectrics Inc. AMDD251W104K1GF002E](https://www.digikey.hu/en/products/detail/johanson-dielectrics-inc/AMDD251W104K1GF002E/25580389)
- C5, C6: 1 µF ceramic, X7R, 25V (at least 6.3V); [Walsin Technology Corporation 1206B105K250CT](https://www.digikey.hu/en/products/detail/walsin-technology-corporation/1206B105K250CT/15986617)
- D1, D2, D3, D4: any 3V LED with at least 20mA forward current; [Inolux IN-S126AT5UW](https://www.digikey.hu/en/products/detail/inolux/IN-S126AT5UW/7604902)
- L1: 6.8 µH inductor — height matters; [Signal Transformer F1C2-040403W-6R8M](https://www.digikey.hu/en/products/detail/signal-transformer/F1C2-040403W-6R8M/26264389)
- R1: 1 MΩ 1% 1/4W thick film; [YAGEO RC1206FR-071ML](https://www.digikey.hu/en/products/detail/yageo/RC1206FR-071ML/728388)
- R2, R3: 10 kΩ 5% 1/4W thick film (go lower for brighter indicators); [YAGEO RC1206JR-1310KL](https://www.digikey.hu/en/products/detail/yageo/RC1206JR-1310KL/14286743)
- T1: Ethernet transformer — height matters; [Amphenol ICC GMG116S1603R](https://www.digikey.hu/en/products/detail/amphenol-cs-commercial-products/GMG116S1603R/25672523)
- U1: [HiLink HLK-7628N](https://www.aliexpress.com/item/1005008270802190.html) ([alternative](https://www.seeedstudio.com/SMD-WIFI-Module-56P-18-35-2-2-8mm-p-5547.html))
- U2: 3.3V buck converter; [Texas Instruments TPS62111RSAR](https://www.digikey.hu/en/products/detail/texas-instruments/TPS62111RSAR/1672301)
  
[Sticky wifi antennas](https://www.aliexpress.com/item/4000298368244.html)
I have a bunch of them. Find a different one if you don't like these; you want IPEX.

## PCB Assembly

You can assemble the PCB as you would any other surface-mount board.

Check both the 12V and 3.3V rails for shorts. If the 12V rail is shorted, the Xbox won't power on at all. The buck converter IC can easily develop a short between VIN and its large thermal pad on the underside.

The unpopulated pin header in the top left exposes UART and SPI pins; the top right is for 3.3V power.
Continue by soldering wires to your SPI programmer and power supply, and ground the reset line to prevent it from booting while you work on the flash image. If you don't have a bench PSU and the SPI programmer has 3.3V exposed, use that — the onboard regulator should be capable of handling the extra load.

## Preparing the QSB

### Seeed Studio module

**Warning** if you ordered the [Seeed Studio module](https://www.seeedstudio.com/SMD-WIFI-Module-56P-18-35-2-2-8mm-p-5547.html):
You must use a program that can actually toggle bits in the SPI flash chip's NVMEM.
Turn off ADT (4-byte address mode on chip power-on), as all of these come from the factory with it enabled. I know asProgrammer on Windows can do it — it's the third column, second unlabeled checkbox from the top.

[seeed-adt.webm](https://github.com/user-attachments/assets/ce75a2c5-c2a3-4b6d-99ae-6e19857b8407)

### Dump the factory flash

Continue by dumping the entire factory flash image twice, in case there's a bad read.
Once that's complete, name the correct dump `factory.bin` and place it in the project folder. The build script will take care of the rest.

### Build the image

If you'd prefer to preconfigure the image with secrets, go through [Secret extraction](#secret-extraction) first and add the values to `openwrt/fakemn_defconfig` before building. The fields to set are `CONFIG_XBOXD_WIFI_REGULATORY_DOMAIN`, `CONFIG_XBOXD_HMAC_KEY`, `CONFIG_XBOXD_HMAC_SALT`, and `CONFIG_XBOXD_COPYRIGHT`.

```bash
podman run --rm -it -v $(pwd)/dist:/dist -v $(pwd):/src -v openwrt-build:/openwrt ubuntu:latest bash /src/openwrt/genimage.sh
```

Docker can be used instead of podman. After it's built, delete the build volume:

```bash
podman volume rm openwrt-build
```

The volume is required because of a path bug that's already several years old. I'm not
expecting it to be fixed anytime soon.

### Flash

The `dist` folder now has `openwrt-ramips-mt76x8-hilink_hlk-7628n-xboxd-MA-CA-DD-RR-ES-SS.bin`. Program it
onto the SPI flash. You only have to write this image the first time; it contains a slimmed-down, newer and faster uboot. For firmware upgrades using my [PrometheOS fork](https://github.com/turai/PrometheOS-Firmware/tree/router-setup), use the squashfs-sysupgrade images, which don't have uboot or the factory data partition.

In case you're using flashrom, truncate it first to match the flash size:
```bash
truncate -r factory.bin dist/openwrt-ramips-mt76x8-hilink_hlk-7628n-xboxd-*.bin
```

### Secret extraction

This repository can't include copyrighted material, so you have to extract the secrets yourself from your own console. Pull `xonlinedash.xbe` off your console, then run:

```bash
bash extract_secrets.sh PATH_TO_XONLINEDASH.XBE
```

If your XBE's offsets aren't known to the script yet, open an issue with the offsets and hash, or ask me to find them for you.

### Pre-configuration

Connect your UART dongle to the board and let it boot once. Settings are 115200 baud, 8N1.
You should see a `Press ENTER to activate this console` message after around 10-12 seconds.

You have all the secrets in hex form; use `uci` to persist them onto the flash:
```
uci set xboxd.secrets.hmac_key='YOUR HMAC KEY IN HEX'
uci set xboxd.secrets.hmac_salt='YOUR HMAC SALT IN HEX'
uci set xboxd.secrets.copyright='YOUR COPYRIGHT TEXT IN HEX'
```
Also set the WiFi region to comply with local regulations:
`uci set wireless.radio0.country='YOUR 2-LETTER COUNTRY CODE'`

Then commit:
`uci commit`

## Preparing the Xbox motherboard and soldering the QSB

Desolder the MagJack. Use low-melt or leaded solder and plenty of flux, then clean up the mess you made. Align the QSB with the DVD power connector and the MagJack holes; while applying a bit of pressure, solder the DVD connector's two ground pins to the corresponding positions on the QSB. Next is 12V.

MAKE SURE YOU DON'T BRIDGE 12V ANYWHERE IT'S NOT SUPPOSED TO BE BRIDGED — GIVING 12V TO 3.3V COMPONENTS WILL KILL THEM.

Pay special attention to avoid creating bridges due to the lack of castellations:
<img width="1920" height="1080" alt="image" src="https://github.com/user-attachments/assets/38932bf4-5941-4e15-b8c7-586ea5b2f9c6" />


For the MDI holes I strongly recommend a J tip: put the tip in the hole and add solder until it makes a connection between the QSB and the hole. You don't have to solder all of them — check the gerbers to see which are NC.
An NC anchor pad is exposed to the left of the router; solder it to ONE small surface component next to it, and do not apply too much pressure to avoid straining the pads!
Depending on your motherboard, a small piece of electrical insulation is required on the bottom of the exposed part of the module (there's a ground pad), in case the IDE connector has the longer through-hole pins.

You're pretty much done with board work. One small task remains: cutting a plastic standoff inside the console's case, right under the router. Test-fit first to see which one it is. I wanted to avoid any irreversible modifications, but getting this to fit universally across board revisions while still routing all of the router's required pins made the spot under the IDE connector the best candidate.

If you'd like to plug the hole at the back, 3D print `hole_plug/hole_plug.stl`:

<img width="1024" height="768" alt="27A47F17-2551-4BFC-8B6F-5F02FA5FE8EE_1_105_c" src="https://github.com/user-attachments/assets/cef3501d-60cc-4825-a129-ae2f6c684760" />

Now connect both antennas and place them to your liking, outside the RF shield. Here's the arrangement I use. Ignore the burnt flux and lack of RF shielding — this one has its shield removed:

<img width="768" height="1024" alt="156342C1-50E4-4F2C-A8BB-DF17F4FDBDB0_1_105_c" src="https://github.com/user-attachments/assets/c0a58e9a-baf5-4952-b4b8-b38a1173a7e1" />

Reassemble your Xbox without the top case and turn it on — you should see the LEDs lighting up under the board.

Use the original dashboard or my PrometheOS fork running on your modchip to finish configuration and connect to a network.

### XDK support

I don't know if the original adapter supported working with devkits, but mine does — enable the setting in [PrometheOS](https://github.com/turai/PrometheOS-Firmware/tree/router-setup). This creates another WiFi interface with the Xbox's MAC address + 1, bridged in exactly the same way as the regular MAC. Use a network with a very strong signal, otherwise debugging will be painful. Very painful.

### Ad-hoc support

Yes, you can make your own wireless LAN party. Configure the ad-hoc network as you're supposed to — follow the MN-740 manual to set up system link.
In case you're reusing xboxd on a different device, make sure to build a custom OpenWrt image with `CONFIG_WPA_ENABLE_WEP=y`, `CONFIG_PACKAGE_iw-full=y` and apply `openwrt/fix-adhoc-wep.patch` — this is required for WEP support; by default, it's disabled for obvious reasons.

You must manually select the WEP key length (64-bit or 128-bit), as it isn't advertised in Wi-Fi beacons.

Here's a video of it working, GitHub refuses to put an embed player there:

[![System Link](https://img.youtube.com/vi/Noy0kQxrdAc/0.jpg)](https://www.youtube.com/watch?v=Noy0kQxrdAc)
