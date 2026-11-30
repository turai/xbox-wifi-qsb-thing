use crate::{
    util::{if_nametomac, macaddr_to_string, string_to_macaddr},
    xpp::{
        XppProtocolHandler, XppReqPacket,
        adapter_info::{AdHocChannel, AuthType, RadioState, ReconnectMode, RegulatoryDomain},
        bacon::TxRateCode,
        handshake::{
            AuthAlgorithm, AuthStatus, ChannelAllowList, Cipher, DhcpState, LinkState, OpMode,
            RadioModeCapability, SecurityCapability,
        },
    },
};
use hex::decode_to_slice;
use libc::if_nametoindex;
use serde::{Deserialize, Serialize};
use std::{
    ffi::CString,
    fs::File,
    io::{BufRead, BufReader},
    net::Ipv4Addr,
    time::Duration,
};
use tokio::{select, time::sleep};
use ubus::{
    UbusConnection, UbusSubscription, UbusUciGet, UbusUciGetOne, UbusUciGetResult,
    UbusWpaSupplicantSubscriptionEvent, UbusWpaSupplicantSubscriptionEventState,
};

mod adapter_info;
mod bacon;
mod connect_to_ssid;
mod factory_reset;
mod fw_upgrade;
mod handshake;
mod network_list;
mod reboot;
mod settings;
mod settings_update;
mod update_adapter_status;

pub(crate) const XPP_RECV_BUF_SIZE: usize = 1500;
pub(crate) const RADIO: &str = "radio0";
pub(crate) const IFNAME: &str = "phy0";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct WirelessIface {
    mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    macaddr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bssid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key1: Option<String>,
    #[serde(default)]
    encryption: String,
    disabled: bool,
}

#[derive(Debug)]
pub struct Secrets {
    pub hmac_key: [u8; 16],
    pub hmac_salt: [u8; 117],
    pub copyright: [u8; 84],
}

impl Default for Secrets {
    fn default() -> Self {
        Self {
            hmac_key: [0u8; 16],
            hmac_salt: [0u8; 117],
            copyright: [0u8; 84],
        }
    }
}

#[derive(Debug)]
pub struct AdapterStatus {
    pub os_name: [u8; 32],
    pub sw_name: [u8; 32],
    pub bssid: Option<[u8; 6]>,
    pub ssid: String,
    pub security_capability: SecurityCapability,
    pub cipher_capability: Cipher,
    pub allowed_channels: ChannelAllowList,
    pub radio_mode_capability: RadioModeCapability,
    pub dhcp_state: DhcpState,
    pub current_ip: [u8; 4],
    pub radio_active: bool,
    pub auth_status: AuthStatus,
    pub channel: u8,
    pub auth_algorithm: AuthAlgorithm,
    pub opmode_mask: OpMode,
    pub link_state: LinkState,
    pub avg_rssi: i8,
    pub tx_rate_code: TxRateCode,
    pub auth_type: AuthType,
    pub auth_cipher: Cipher,
    pub radio_state: RadioState,
    pub regulatory_domain: RegulatoryDomain,
    pub reconnect_mode: ReconnectMode,
    pub adhoc_channel: AdHocChannel,
}

#[derive(Debug)]
pub struct AdapterSettings {
    pub xdk_compatibility: bool,
}

#[derive(Debug)]
pub struct FWUpgradeStatus {
    pub fd: File,
    pub expected_sha1: [u8; 20],
}

#[derive(Debug)]
pub enum State<'a> {
    Init {
        ubus: &'a UbusConnection,
    },
    LoadSecretsAndConfig {
        ubus: &'a UbusConnection,
        wpa_supplicant_events: UbusSubscription<'a, UbusWpaSupplicantSubscriptionEvent>,
        adapter_settings: AdapterSettings,
        adapter_status: AdapterStatus,
        xpp_if_index: u32,
        xpp_if_mac: [u8; 6],
    },
    Bind {
        ubus: &'a UbusConnection,
        wpa_supplicant_events: UbusSubscription<'a, UbusWpaSupplicantSubscriptionEvent>,
        adapter_settings: AdapterSettings,
        adapter_status: AdapterStatus,
        secrets: Secrets,
        paired_console: [u8; 6],
        xpp_if_index: u32,
        xpp_if_mac: [u8; 6],
    },
    WaitForHandshake {
        ubus: &'a UbusConnection,
        wpa_supplicant_events: UbusSubscription<'a, UbusWpaSupplicantSubscriptionEvent>,
        adapter_settings: AdapterSettings,
        adapter_status: AdapterStatus,
        secrets: Secrets,
        paired_console: [u8; 6],
        xpp_if_index: u32,
        xpp_if_mac: [u8; 6],
        xpp_handler: XppProtocolHandler,
        xpp_recv_buf: [u8; XPP_RECV_BUF_SIZE],
        // dhcp_handler: DHCPSnooper,
        // dhcp_recv_buf: [u8; 1024],
    },
    WaitForAny {
        ubus: &'a UbusConnection,
        wpa_supplicant_events: UbusSubscription<'a, UbusWpaSupplicantSubscriptionEvent>,
        adapter_settings: AdapterSettings,
        adapter_status: AdapterStatus,
        fw_upgrade_status: Option<FWUpgradeStatus>,
        secrets: Secrets,
        paired_console: [u8; 6],
        xpp_if_index: u32,
        xpp_if_mac: [u8; 6],
        xpp_handler: XppProtocolHandler,
        xpp_recv_buf: [u8; XPP_RECV_BUF_SIZE],
        // dhcp_handler: DHCPSnooper,
        // dhcp_recv_buf: [u8; 1024],
    },
}

impl<'a> State<'a> {
    pub async fn update(self) -> Self {
        match self {
            State::Init { ubus } => {
                #[derive(Debug, Serialize, Deserialize)]
                struct BridgeIfnames {
                    wired_interface: String,
                }

                let uci = ubus.uci().expect("uci must be available");
                let if_names: BridgeIfnames = uci
                    .get(ubus::UbusUciGet {
                        config: "xboxd",
                        section: "bridge",
                    })
                    .await
                    .map(|result| result.values)
                    .expect("all interface names can be queried from uci");
                let c_wired_ifname = CString::new(if_names.wired_interface.clone()).unwrap();
                let xpp_if_index = unsafe { if_nametoindex(c_wired_ifname.as_ptr()) };
                if xpp_if_index == 0 {
                    panic!("wired interface is missing");
                }
                let xpp_if_mac = if_nametomac(&c_wired_ifname).expect("invalid mac address");
                log::debug!(
                    "Listening on interface id {xpp_if_index}, mac address: {}",
                    macaddr_to_string(xpp_if_mac)
                );
                let mut adapter_status = AdapterStatus {
                    os_name: State::get_openwrt_version(),
                    sw_name: State::get_pkg_version(),
                    bssid: None,
                    ssid: String::with_capacity(32),
                    security_capability: SecurityCapability::WPA_TKIP
                        | SecurityCapability::WPA_CCMP_AES
                        | SecurityCapability::WPA1_RSN_CAPABLE
                        | SecurityCapability::WPA2_ENTERPRISE_CAPABLE,
                    cipher_capability: Cipher::NONE
                        | Cipher::WEP_64
                        | Cipher::WEP_128
                        | Cipher::WPA_CCMP_AES
                        | Cipher::WPA2_TKIP
                        | Cipher::WPA2_CCMP_AES,
                    allowed_channels: ChannelAllowList::all(),
                    radio_mode_capability: RadioModeCapability::CAP_802_11_B
                        | RadioModeCapability::CAP_802_11_G,
                    dhcp_state: DhcpState::NoDhcp,
                    current_ip: [0u8; 4],
                    radio_active: false,
                    auth_status: AuthStatus::OpenOrIdle,
                    channel: 0x0b,
                    auth_algorithm: AuthAlgorithm::Open,
                    opmode_mask: OpMode::WPA_TKIP | OpMode::WPA_CCMP_AES | OpMode::WPA1_RSN_CAPABLE,
                    link_state: LinkState::NoLink,
                    avg_rssi: -80,
                    tx_rate_code: TxRateCode::None,
                    auth_type: AuthType::empty(),
                    auth_cipher: Cipher::empty(),
                    radio_state: RadioState::Idle,
                    regulatory_domain: RegulatoryDomain::Europe,
                    reconnect_mode: ReconnectMode::Unknown1,
                    adhoc_channel: AdHocChannel::Europe,
                };
                let mut adapter_settings = AdapterSettings {
                    xdk_compatibility: false,
                };
                State::update_settings(ubus, &mut adapter_settings).await;
                let wpa_supplicant_events = ubus
                    .subscribe("wpa_supplicant")
                    .expect("couldn't subscribe for wpa_supplicant");
                update_adapter_status::update_adapter_status(
                    ubus,
                    &adapter_settings,
                    &mut adapter_status,
                )
                .await;
                State::LoadSecretsAndConfig {
                    ubus,
                    wpa_supplicant_events,
                    adapter_settings,
                    adapter_status,
                    xpp_if_index,
                    xpp_if_mac,
                }
            }
            State::LoadSecretsAndConfig {
                ubus,
                wpa_supplicant_events,
                adapter_settings,
                mut adapter_status,
                xpp_if_index,
                xpp_if_mac,
            } => {
                let uci = ubus.uci().expect("uci must be available");
                if let Ok(country) = uci
                    .get_one::<String>(UbusUciGetOne {
                        config: "wireless",
                        section: "radio0",
                        option: "country",
                    })
                    .await
                {
                    adapter_status.regulatory_domain =
                        RegulatoryDomain::from(country.value.as_str());
                    adapter_status.adhoc_channel = AdHocChannel::from(country.value.as_str());
                }
                let secrets = State::load_secrets(ubus).await;
                let paired_console = State::paired_xbox_mac(ubus).await;
                let last_ip = State::paired_xbox_ip_addr(ubus).await;
                adapter_status.current_ip = last_ip.map(|ip| ip.octets()).unwrap_or_default();
                State::Bind {
                    ubus,
                    wpa_supplicant_events,
                    adapter_settings,
                    adapter_status,
                    secrets,
                    paired_console: paired_console.unwrap_or_default(),
                    xpp_if_index,
                    xpp_if_mac,
                }
            }
            State::Bind {
                ubus,
                wpa_supplicant_events,
                adapter_settings,
                adapter_status,
                secrets,
                paired_console,
                xpp_if_index,
                xpp_if_mac,
            } => {
                let xpp_handler =
                    XppProtocolHandler::new(xpp_if_index).expect("error listening for xpp traffic");
                if paired_console.iter().all(|byte| *byte == 0) {
                    return State::WaitForHandshake {
                        ubus,
                        wpa_supplicant_events,
                        adapter_settings,
                        adapter_status,
                        secrets,
                        paired_console,
                        xpp_if_index,
                        xpp_if_mac,
                        xpp_handler,
                        xpp_recv_buf: [0u8; XPP_RECV_BUF_SIZE],
                    };
                }
                State::WaitForAny {
                    ubus,
                    wpa_supplicant_events,
                    adapter_settings,
                    adapter_status,
                    fw_upgrade_status: None,
                    secrets,
                    paired_console,
                    xpp_if_index,
                    xpp_if_mac,
                    xpp_handler,
                    xpp_recv_buf: [0u8; XPP_RECV_BUF_SIZE],
                }
            }
            State::WaitForHandshake {
                ubus,
                mut wpa_supplicant_events,
                mut adapter_settings,
                mut adapter_status,
                secrets,
                mut paired_console,
                xpp_if_index,
                xpp_if_mac,
                mut xpp_handler,
                mut xpp_recv_buf,
            } => {
                select! {
                    next_packet = xpp_handler.next_packet(&mut xpp_recv_buf) => {
                        let Some(next_packet) = next_packet else {
                            return State::WaitForHandshake {
                                ubus,
                                wpa_supplicant_events,
                                adapter_settings,
                                adapter_status,
                                secrets,
                                paired_console,
                                xpp_if_index,
                                xpp_if_mac,
                                xpp_handler,
                                xpp_recv_buf,
                            };
                        };
                        let mut dummy_fw_upgrade_status = None;
                        if let XppReqPacket::Handshake(..) = next_packet {
                            State::process_xpp_packet(ubus, &mut wpa_supplicant_events, &mut xpp_handler, &xpp_if_mac, &secrets, &mut paired_console, &mut adapter_settings, &mut adapter_status, &mut dummy_fw_upgrade_status, next_packet).await;
                        }
                    }
                    event = wpa_supplicant_events.next() => {
                        if let Some(event) = &event {
                            State::process_wpa_supplicant_event(&mut adapter_status, event);
                        }
                    }
                    _ = sleep(Duration::from_millis(900)) => {
                        update_adapter_status::update_adapter_status(ubus, &adapter_settings, &mut adapter_status).await;
                    }
                }
                if paired_console.iter().all(|segment| *segment == 0x00) {
                    State::WaitForHandshake {
                        ubus,
                        wpa_supplicant_events,
                        adapter_settings,
                        adapter_status,
                        secrets,
                        paired_console,
                        xpp_if_index,
                        xpp_if_mac,
                        xpp_handler,
                        xpp_recv_buf,
                    }
                } else {
                    State::WaitForAny {
                        ubus,
                        wpa_supplicant_events,
                        adapter_settings,
                        adapter_status,
                        fw_upgrade_status: None,
                        secrets,
                        paired_console,
                        xpp_if_index,
                        xpp_if_mac,
                        xpp_handler,
                        xpp_recv_buf,
                    }
                }
            }
            State::WaitForAny {
                ubus,
                mut wpa_supplicant_events,
                mut adapter_settings,
                mut adapter_status,
                mut fw_upgrade_status,
                secrets,
                mut paired_console,
                xpp_if_index,
                xpp_if_mac,
                mut xpp_handler,
                mut xpp_recv_buf,
            } => {
                select! {
                    next_packet = xpp_handler.next_packet(&mut xpp_recv_buf) => {
                        let Some(next_packet) = next_packet else {
                            return State::WaitForAny {
                                ubus,
                                wpa_supplicant_events,
                                fw_upgrade_status,
                                adapter_settings,
                                adapter_status,
                                secrets,
                                paired_console,
                                xpp_if_index,
                                xpp_if_mac,
                                xpp_handler,
                                xpp_recv_buf,
                            };
                        };
                        if next_packet.sender_mac() != &paired_console && !matches!(next_packet, XppReqPacket::Handshake(..)) {
                              return State::WaitForAny {
                                ubus,
                                wpa_supplicant_events,
                                adapter_settings,
                                adapter_status,
                                fw_upgrade_status,
                                secrets,
                                paired_console,
                                xpp_if_index,
                                xpp_if_mac,
                                xpp_handler,
                                xpp_recv_buf,
                            };
                        }
                        State::process_xpp_packet(ubus, &mut wpa_supplicant_events, &mut xpp_handler, &xpp_if_mac, &secrets, &mut paired_console, &mut adapter_settings, &mut adapter_status, &mut fw_upgrade_status, next_packet).await;
                    }
                    event = wpa_supplicant_events.next() => {
                        if let Some(event) = &event {
                            State::process_wpa_supplicant_event(&mut adapter_status, event);
                        }
                    }
                    _ = sleep(Duration::from_millis(900)) => {
                        update_adapter_status::update_adapter_status(ubus, &adapter_settings, &mut adapter_status).await;
                    }
                }
                State::WaitForAny {
                    ubus,
                    wpa_supplicant_events,
                    adapter_settings,
                    adapter_status,
                    fw_upgrade_status,
                    secrets,
                    paired_console,
                    xpp_if_index,
                    xpp_if_mac,
                    xpp_handler,
                    xpp_recv_buf,
                }
            }
        }
    }

    fn get_openwrt_version() -> [u8; 32] {
        let mut version = [0u8; 32];
        let file = File::open("/etc/openwrt_release").expect("/etc/openwrt_release always exists");
        let mut reader = BufReader::new(file);
        let mut tmp = Vec::with_capacity(64);
        let mut i = 0;
        while let Ok(len) = reader.read_until(b'\n', &mut tmp) {
            if len == 0 {
                break;
            }
            if let Some(id) = tmp
                .strip_prefix(b"DISTRIB_ID='")
                .and_then(|tmp| tmp.strip_suffix(b"'\n"))
            {
                let id_len = id.len().min(31);
                version[..id_len].copy_from_slice(&id[..id_len]);
                version[id_len] = b' ';
                i = id_len + 1;
            }
            if let Some(release) = tmp
                .strip_prefix(b"DISTRIB_RELEASE='")
                .and_then(|tmp| tmp.strip_suffix(b"'\n"))
            {
                let release_len = release.len().min(32 - i);
                version[i..i + release_len].copy_from_slice(&release[..release_len]);
                break;
            }
            tmp.clear();
        }
        version
    }

    fn get_pkg_version() -> [u8; 32] {
        let mut pkg_version = [0u8; 32];
        let rpkg_name = env!("CARGO_PKG_NAME");
        let rpkg_name_len = rpkg_name.len().min(31);
        let rpkg_version = env!("CARGO_PKG_VERSION");
        pkg_version[..rpkg_name_len].copy_from_slice(&rpkg_name.as_bytes()[..rpkg_name_len]);
        pkg_version[rpkg_name_len] = b' ';
        let version_start = rpkg_name_len + 1;
        let version_len = rpkg_version.len().min(32 - version_start);
        pkg_version[version_start..version_start + version_len]
            .copy_from_slice(&rpkg_version.as_bytes()[..version_len]);
        pkg_version
    }

    async fn load_secrets(ubus: &UbusConnection) -> Secrets {
        #[derive(Debug, Serialize, Deserialize)]
        struct HexSecrets {
            pub hmac_key: String,
            pub hmac_salt: String,
            pub copyright: String,
        }

        let uci = ubus.uci().expect("uci unavailable");
        let hex_secrets: UbusUciGetResult<HexSecrets> = uci
            .get(UbusUciGet {
                config: "xboxd",
                section: "secrets",
            })
            .await
            .expect("error reading oem secrets from uci");
        let mut secrets = Secrets::default();
        decode_to_slice(hex_secrets.values.hmac_key, &mut secrets.hmac_key)
            .expect("hmac key is invalid hex");
        decode_to_slice(hex_secrets.values.hmac_salt, &mut secrets.hmac_salt)
            .expect("hmac salt is invalid hex");
        decode_to_slice(hex_secrets.values.copyright, &mut secrets.copyright)
            .expect("copyright is invalid hex");
        secrets
    }

    pub(crate) async fn update_settings(
        ubus: &UbusConnection,
        adapter_settings: &mut AdapterSettings,
    ) {
        #[derive(Debug, Serialize, Deserialize)]
        struct Settings {
            pub xdk_mode: bool,
        }

        let uci = ubus.uci().expect("uci unavailable");
        let settings: UbusUciGetResult<Settings> = uci
            .get(UbusUciGet {
                config: "xboxd",
                section: "settings",
            })
            .await
            .expect("error reading user settings from uci");
        adapter_settings.xdk_compatibility = settings.values.xdk_mode;
    }

    async fn paired_xbox_mac(ubus: &UbusConnection) -> Option<[u8; 6]> {
        let Ok(uci) = ubus.uci() else {
            return None;
        };
        uci.get_one::<String>(UbusUciGetOne {
            config: "xboxd",
            section: "console",
            option: "mac_addr",
        })
        .await
        .ok()
        .filter(|mac| !mac.value.is_empty() && mac.value != "00:00:00:00:00:00")
        .map(|mac| string_to_macaddr(mac.value))
    }

    async fn paired_xbox_ip_addr(ubus: &UbusConnection) -> Option<Ipv4Addr> {
        let Ok(uci) = ubus.uci() else {
            return None;
        };
        uci.get_one::<String>(UbusUciGetOne {
            config: "xboxd",
            section: "console",
            option: "last_dhcp_ip",
        })
        .await
        .ok()
        .filter(|ip| !ip.value.is_empty() && ip.value != "0.0.0.0")
        .and_then(|ip| ip.value.parse().ok())
    }

    pub(crate) fn process_wpa_supplicant_event(
        adapter_status: &mut AdapterStatus,
        event: &UbusWpaSupplicantSubscriptionEvent,
    ) {
        match event {
            UbusWpaSupplicantSubscriptionEvent::InterfaceRemoved { .. } => {
                adapter_status.bssid = None;
                adapter_status.ssid.clear();
                adapter_status.auth_status = AuthStatus::OpenOrIdle;
                adapter_status.channel = 0x0b;
                adapter_status.link_state = LinkState::NoLink;
            }
            UbusWpaSupplicantSubscriptionEvent::InterfaceAdded { .. } => {}
            UbusWpaSupplicantSubscriptionEvent::InterfaceStateChanged {
                state:
                    UbusWpaSupplicantSubscriptionEventState::Disconnected
                    | UbusWpaSupplicantSubscriptionEventState::Inactive
                    | UbusWpaSupplicantSubscriptionEventState::InterfaceDisabled,
                ..
            } => {
                adapter_status.auth_status = AuthStatus::OpenOrIdle;
                adapter_status.link_state = LinkState::NoLink;
            }
            UbusWpaSupplicantSubscriptionEvent::InterfaceStateChanged {
                state: UbusWpaSupplicantSubscriptionEventState::Scanning,
                ..
            } => {}
            UbusWpaSupplicantSubscriptionEvent::InterfaceStateChanged {
                state:
                    UbusWpaSupplicantSubscriptionEventState::Authenticating
                    | UbusWpaSupplicantSubscriptionEventState::Associating
                    | UbusWpaSupplicantSubscriptionEventState::Associated
                    | UbusWpaSupplicantSubscriptionEventState::FourWayHandshake
                    | UbusWpaSupplicantSubscriptionEventState::GroupHandshake,
                ..
            } => {
                adapter_status.auth_status = AuthStatus::Associating;
            }
            UbusWpaSupplicantSubscriptionEvent::InterfaceStateChanged {
                state: UbusWpaSupplicantSubscriptionEventState::Completed,
                ..
            } => adapter_status.auth_status = AuthStatus::Authenticated,
        }
    }

    // async fn save_current_ip_to_uci(ubus: &UbusConnection, adapter_status: &AdapterStatus) {
    //     #[derive(Debug, Serialize, Deserialize)]
    //     struct ConsoleIpAddress {
    //         last_dhcp_ip: String,
    //     }

    //     let uci = ubus.uci().expect("uci must be available");
    //     let _ = uci
    //         .set(UbusUciSet {
    //             config: "xboxd",
    //             section: "console",
    //             values: ConsoleIpAddress {
    //                 last_dhcp_ip: Ipv4Addr::from_octets(adapter_status.current_ip).to_string(),
    //             },
    //         })
    //         .await;
    // }

    #[allow(clippy::too_many_arguments)]
    async fn process_xpp_packet(
        ubus: &UbusConnection,
        wpa_supplicant_events: &mut UbusSubscription<'a, UbusWpaSupplicantSubscriptionEvent>,
        xpp_handler: &mut XppProtocolHandler,
        mac: &[u8; 6],
        secrets: &Secrets,
        paired_console: &mut [u8; 6],
        adapter_settings: &mut AdapterSettings,
        adapter_status: &mut AdapterStatus,
        fw_upgrade_status: &mut Option<FWUpgradeStatus>,
        packet: XppReqPacket,
    ) {
        match packet {
            XppReqPacket::Handshake(handshake_request) => {
                handshake::process(
                    ubus,
                    xpp_handler,
                    mac,
                    secrets,
                    paired_console,
                    adapter_status,
                    handshake_request,
                )
                .await;
            }
            XppReqPacket::Bacon(beacon_request) => {
                bacon::process(xpp_handler, mac, adapter_status, beacon_request).await;
            }
            XppReqPacket::NetworkList(network_list_request) => {
                network_list::process(ubus, xpp_handler, mac, network_list_request).await;
            }
            XppReqPacket::ConnectToSsid(connect_to_ssid_request) => {
                connect_to_ssid::process(
                    ubus,
                    wpa_supplicant_events,
                    xpp_handler,
                    mac,
                    paired_console,
                    adapter_settings,
                    adapter_status,
                    connect_to_ssid_request,
                )
                .await;
            }
            XppReqPacket::AdapterInfo(adapter_info_request) => {
                adapter_info::process(xpp_handler, mac, adapter_status, adapter_info_request).await;
            }
            // custom extensions
            XppReqPacket::ExtFWUpgradeStartReq(fw_upgrade_start_request) => {
                fw_upgrade::process_start(
                    xpp_handler,
                    mac,
                    fw_upgrade_status,
                    fw_upgrade_start_request,
                )
                .await;
            }
            XppReqPacket::ExtFWUpgradeChunkReq(fw_upgrade_chunk_request) => {
                fw_upgrade::process_chunk(
                    xpp_handler,
                    mac,
                    fw_upgrade_status,
                    fw_upgrade_chunk_request,
                )
                .await;
            }
            XppReqPacket::ExtFWUpgradeCommitReq(fw_upgrade_commit_request) => {
                fw_upgrade::process_commit(
                    ubus,
                    xpp_handler,
                    mac,
                    fw_upgrade_status,
                    fw_upgrade_commit_request,
                )
                .await;
            }
            XppReqPacket::ExtResetReq(reset_request) => {
                factory_reset::process(ubus, xpp_handler, mac, reset_request).await;
            }
            XppReqPacket::ExtRebootReq(reboot_request) => {
                reboot::process(ubus, xpp_handler, mac, reboot_request).await;
            }
            XppReqPacket::ExtSettingsReq(settings_request) => {
                settings::process(xpp_handler, mac, adapter_settings, settings_request).await;
            }
            XppReqPacket::ExtUpdateSettingsReq(settings_update_request) => {
                settings_update::process(
                    ubus,
                    xpp_handler,
                    mac,
                    adapter_settings,
                    adapter_status,
                    settings_update_request,
                )
                .await;
            }
        }
    }
}
