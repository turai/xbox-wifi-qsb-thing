use crate::{
    state::{AdapterSettings, AdapterStatus, IFNAME, RADIO, WirelessIface},
    util::string_to_macaddr,
    xpp::{
        adapter_info::{AuthType, RadioState},
        bacon::TxRateCode,
        handshake::{AuthAlgorithm, AuthStatus, Cipher, LinkState},
    },
};
use ubus::{
    UbusConnection, UbusEmpty, UbusIwInfoInfoArgs, UbusUciGet, UbusUciGetOne,
    UbusWpaSupplicantIfaceStatusArgs, UbusWpaSupplicantSubscriptionEventState,
};

pub async fn update_adapter_status(
    ubus: &UbusConnection,
    _adapter_settings: &AdapterSettings,
    adapter_status: &mut AdapterStatus,
) {
    let uci = ubus.uci().expect("uci must be available");
    let network_wireless = ubus
        .network_wireless()
        .expect("network.wireless must be available");
    let iwinfo = ubus.iwinfo().expect("iwinfo must be available");
    let wpa_supplicant = ubus
        .wpa_supplicant()
        .expect("wpa_supplicant must be available");
    let network_wireless_status = network_wireless
        .status(UbusEmpty::default())
        .await
        .ok()
        .and_then(|mut nws| nws.remove(RADIO))
        .expect("network.wireless status must be available for the radio");
    adapter_status.radio_active = network_wireless_status.up;
    let mut iwinfo_info = None;
    let mut iwinfo_assoclist_entry = None;
    let mut wpas_iface_status = None;
    let mode = uci
        .get_one::<String>(UbusUciGetOne {
            config: "wireless",
            section: "wifinet0",
            option: "mode",
        })
        .await
        .map(|result| result.value)
        .unwrap_or_default();
    let is_adhoc = mode == "adhoc";
    let iface_config = uci
        .get::<WirelessIface>(UbusUciGet {
            config: "wireless",
            section: "wifinet0",
        })
        .await
        .map(|result| result.values)
        .ok();
    if network_wireless_status
        .interfaces
        .iter()
        .any(|iface| iface.ifname.as_ref() == Some(&IFNAME.to_string()))
    {
        adapter_status.radio_state = RadioState::Associated;
        iwinfo_info = iwinfo
            .info(UbusIwInfoInfoArgs { device: IFNAME })
            .await
            .ok();
        iwinfo_assoclist_entry = iwinfo
            .assoclist(UbusIwInfoInfoArgs { device: IFNAME })
            .await
            .ok()
            .and_then(|mut assoclist| {
                if !assoclist.results.is_empty() {
                    Some(assoclist.results.remove(0))
                } else {
                    None
                }
            });
        wpas_iface_status = wpa_supplicant
            .iface_status(UbusWpaSupplicantIfaceStatusArgs { name: IFNAME })
            .await
            .ok();
    } else {
        adapter_status.radio_state = RadioState::Idle;
    }
    if let Some(iwinfo_info) = &iwinfo_info {
        adapter_status.bssid = iwinfo_info
            .bssid
            .as_ref()
            .map(string_to_macaddr)
            .or_else(|| {
                iface_config
                    .as_ref()
                    .and_then(|c| c.bssid.as_ref().map(string_to_macaddr))
            });
        if let Some(ssid) = iwinfo_info.ssid.clone() {
            adapter_status.ssid = ssid;
        } else if let Some(ssid) = iface_config.as_ref().and_then(|c| c.ssid.clone()) {
            adapter_status.ssid = ssid;
        }
        let quality = iwinfo_info.signal.unwrap_or(-91).clamp(-91, 0) as i8;
        if let Some(wpa_state) = wpas_iface_status.as_ref().map(|status| &status.state) {
            match wpa_state {
                UbusWpaSupplicantSubscriptionEventState::Scanning
                | UbusWpaSupplicantSubscriptionEventState::Disconnected
                | UbusWpaSupplicantSubscriptionEventState::Inactive
                | UbusWpaSupplicantSubscriptionEventState::InterfaceDisabled => {
                    adapter_status.auth_status = if is_adhoc {
                        AuthStatus::Authenticated
                    } else {
                        AuthStatus::OpenOrIdle
                    };
                }
                UbusWpaSupplicantSubscriptionEventState::Authenticating
                | UbusWpaSupplicantSubscriptionEventState::Associating
                | UbusWpaSupplicantSubscriptionEventState::Associated
                | UbusWpaSupplicantSubscriptionEventState::FourWayHandshake
                | UbusWpaSupplicantSubscriptionEventState::GroupHandshake => {
                    if is_adhoc {
                        adapter_status.auth_status = AuthStatus::Authenticated;
                    } else {
                        adapter_status.auth_status = AuthStatus::Associating;
                        adapter_status.avg_rssi = 0;
                    }
                }
                UbusWpaSupplicantSubscriptionEventState::Completed => {
                    adapter_status.auth_status = AuthStatus::Authenticated;
                    adapter_status.avg_rssi = quality;
                    let encryption = iwinfo_info.encryption.as_ref();
                    let ciphers = encryption
                        .and_then(|encryption| encryption.ciphers.as_ref())
                        .map(|ciphers| ciphers.as_slice())
                        .unwrap_or_default();
                    let has_cipher = |needle: &str| ciphers.iter().any(|cipher| cipher == needle);
                    let is_wpa = encryption
                        .map(|encryption| {
                            encryption.wpa.as_ref().is_some_and(|wpa| !wpa.is_empty())
                        })
                        .unwrap_or_default();
                    let is_wep = !is_wpa && (has_cipher("wep-40") || has_cipher("wep-104"));

                    if is_wpa {
                        adapter_status.auth_type = if is_adhoc {
                            AuthType::WPA_OSA
                        } else {
                            AuthType::WPA_INFRASTRUCTURE
                        };
                        adapter_status.auth_cipher = if has_cipher("tkip") {
                            Cipher::WPA2_TKIP
                        } else {
                            Cipher::WPA2_CCMP_AES
                        };
                        adapter_status.auth_algorithm = AuthAlgorithm::SharedKey;
                    } else if is_wep {
                        adapter_status.auth_type = AuthType::WEP;
                        adapter_status.auth_cipher = if has_cipher("wep-104") {
                            Cipher::WEP_128
                        } else {
                            Cipher::WEP_64
                        };
                        adapter_status.auth_algorithm = AuthAlgorithm::SharedKey;
                    } else {
                        adapter_status.auth_type = AuthType::OPEN_NETWORK;
                        adapter_status.auth_algorithm = AuthAlgorithm::Open;
                        adapter_status.auth_cipher = Cipher::NONE;
                    }
                }
            }
        } else {
            adapter_status.auth_status = if is_adhoc {
                AuthStatus::Authenticated
            } else {
                AuthStatus::OpenOrIdle
            };
            adapter_status.auth_algorithm = AuthAlgorithm::Open;
            adapter_status.auth_cipher = Cipher::NONE;
        }
        adapter_status.channel = iwinfo_info.channel.unwrap_or(0x0b) as u8;
        adapter_status.link_state = if is_adhoc {
            LinkState::AdHoc
        } else {
            LinkState::Infrastructure
        };
        let adhoc_signal = iwinfo_info
            .quality_max
            .zip(iwinfo_info.noise)
            .map(|(qmax, noise)| qmax as i32 + noise);
        if let Some(assoclist_entry) = iwinfo_assoclist_entry {
            adapter_status.avg_rssi = if is_adhoc {
                assoclist_entry
                    .signal_avg
                    .or(assoclist_entry.signal)
                    .unwrap_or(adhoc_signal.unwrap_or(quality as i32))
                    .clamp(-71, -1) as i8
            } else {
                quality
            };
            adapter_status.tx_rate_code = assoclist_entry
                .tx
                .and_then(|tx| tx.rate)
                .map(TxRateCode::from_tx_rate)
                .unwrap_or(TxRateCode::Mbps1);
        } else if is_adhoc {
            adapter_status.avg_rssi = adhoc_signal.unwrap_or(quality as i32).clamp(-71, -1) as i8;
        }
        adapter_status.radio_state = RadioState::Associated;
    } else if is_adhoc {
        // one possible race if ibss is slow to get itself together
        adapter_status.bssid = None;
        adapter_status.auth_status = AuthStatus::Authenticated;
        adapter_status.link_state = LinkState::AdHoc;
        adapter_status.avg_rssi = adapter_status.avg_rssi.clamp(-71, -1);
        adapter_status.radio_state = RadioState::Associated;
    } else {
        adapter_status.bssid = None;
        adapter_status.ssid.clear();
        adapter_status.auth_status = AuthStatus::OpenOrIdle;
        adapter_status.channel = 0x0b;
        adapter_status.link_state = LinkState::NoLink;
        adapter_status.auth_algorithm = AuthAlgorithm::Open;
        adapter_status.avg_rssi = 0;
        adapter_status.auth_type = AuthType::OPEN_NETWORK;
        adapter_status.tx_rate_code = TxRateCode::None;
        adapter_status.radio_state = RadioState::Idle;
    }
}
