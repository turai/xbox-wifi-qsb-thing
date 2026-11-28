use crate::{
    state::{AdapterSettings, AdapterStatus, IFNAME, RADIO, State},
    util::{bytes_to_hex, macaddr_to_string},
    xpp::{
        XppProtocolHandler,
        connect_to_ssid::{
            ConnectToSsidRequest, ConnectToSsidResponse, ConnectToSsidResult, EncodingType,
            OperatingMode, WpaAuthEncoding,
        },
        handshake::{AuthStatus, LinkState},
    },
};
use serde::{Deserialize, Serialize};
use std::{str, time::Duration};
use tokio::time::{Instant, timeout_at};
use ubus::{
    UbusConnection, UbusNetworkWirelessDevice, UbusSubscription, UbusUci, UbusUciGet,
    UbusUciGetOne, UbusUciSet, UbusWpaSupplicantIfaceStatusArgs,
    UbusWpaSupplicantSubscriptionEvent, UbusWpaSupplicantSubscriptionEventState,
};

#[derive(Debug, Serialize, Deserialize)]
struct WirelessRadioChannel {
    channel: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct WirelessIface {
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

#[derive(Serialize, Deserialize)]
struct Disabled {
    disabled: bool,
}

fn trim_nul<S: AsRef<[u8]>>(bytes: S) -> Option<String> {
    let bytes = bytes.as_ref();
    let nul = bytes.iter().position(|c| *c == 0).unwrap_or(bytes.len());
    str::from_utf8(&bytes[..nul]).ok().map(str::to_string)
}

pub async fn restart_wireless(ubus: &UbusConnection) {
    let network = ubus.network().expect("network must be available");
    let wireless = ubus
        .network_wireless()
        .expect("network.wireless must be available");
    let _ = wireless
        .down(UbusNetworkWirelessDevice { device: RADIO })
        .await;
    let _ = network.reload().await;
    let _ = wireless
        .up(UbusNetworkWirelessDevice { device: RADIO })
        .await;
}

pub async fn process<'a>(
    ubus: &UbusConnection,
    wpa_events: &mut UbusSubscription<'a, UbusWpaSupplicantSubscriptionEvent>,
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    paired_console: &[u8; 6],
    adapter_settings: &AdapterSettings,
    adapter_status: &mut AdapterStatus,
    req: ConnectToSsidRequest,
) {
    let deadline = Instant::now() + Duration::from_secs_f32(9.5);
    let uci = ubus.uci().expect("uci is always available");
    let Ok(Some(current_mode)) = uci
        .get_one::<String>(UbusUciGetOne {
            config: "wireless",
            section: "wifinet0",
            option: "mode",
        })
        .await
        .map(|result| match result.value.as_str() {
            "adhoc" => Some(OperatingMode::AdHoc),
            "sta" => Some(OperatingMode::Infrastructure),
            _ => None, // because it cant be anything else unless you tampered with the config
        })
    else {
        let _ = xpp_handler
            .send_packet(
                mac,
                &req,
                ConnectToSsidResponse::new(ConnectToSsidResult::Rejected),
            )
            .await;
        return;
    };
    let requested_mode = req.get_operating_mode().copied().unwrap_or(current_mode);
    let role_switch_requested = current_mode != requested_mode;
    let response;
    if matches!(requested_mode, OperatingMode::AdHoc) {
        response = process_adhoc(
            ubus,
            &uci,
            paired_console,
            adapter_status,
            role_switch_requested,
            &req,
        )
        .await;
    } else {
        response = process_infrastructure(
            ubus,
            &uci,
            role_switch_requested,
            deadline,
            paired_console,
            adapter_settings,
            adapter_status,
            &req,
            wpa_events,
        )
        .await;
    }
    let _ = xpp_handler.send_packet(mac, &req, response).await;
}

async fn process_adhoc(
    ubus: &UbusConnection,
    uci: &UbusUci<'_>,
    paired_console: &[u8; 6],
    adapter_status: &mut AdapterStatus,
    _is_role_switch: bool,
    req: &ConnectToSsidRequest,
) -> ConnectToSsidResponse {
    let Ok(current_interface_config) = uci
        .get::<WirelessIface>(UbusUciGet {
            config: "wireless",
            section: "wifinet0",
        })
        .await
    else {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
    };
    let Some(ssid) = req
        .get_ssid()
        .and_then(|ssid_bytes| trim_nul(ssid_bytes))
        .or_else(|| current_interface_config.values.ssid)
    else {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
    };
    let (encryption, key, key1) = match (req.get_wpa_auth_encoding(), req.get_initial_enc_type()) {
        (Some(WpaAuthEncoding::WpaEnterprise), Some(EncodingType::Unspecified)) => {
            // no support for wpa enterprise
            return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
        }
        (Some(WpaAuthEncoding::Open), Some(EncodingType::Wep64)) => {
            let Some(wep64_key) = req.get_wep_key_slot0().map(bytes_to_hex).or_else(|| {
                if current_interface_config
                    .values
                    .encryption
                    .starts_with("wep")
                {
                    return current_interface_config
                        .values
                        .key1
                        .filter(|key| key.len() == 10);
                }
                None
            }) else {
                return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
            };
            (
                "wep-open".to_string(),
                Some("1".to_string()),
                Some(wep64_key),
            )
        }
        (Some(WpaAuthEncoding::Open), Some(EncodingType::Wep128)) => {
            let Some(wep64_key) = req.get_wep128_key().map(bytes_to_hex).or_else(|| {
                if current_interface_config
                    .values
                    .encryption
                    .starts_with("wep")
                {
                    return current_interface_config
                        .values
                        .key1
                        .filter(|key| key.len() == 26);
                }
                None
            }) else {
                return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
            };
            (
                "wep-open".to_string(),
                Some("1".to_string()),
                Some(wep64_key),
            )
        }
        (Some(WpaAuthEncoding::Open), Some(EncodingType::Open | EncodingType::Unspecified)) => {
            ("none".to_string(), None, None)
        }
        (None, None) => {
            // partial request, use existing
            (
                current_interface_config.values.encryption.clone(),
                current_interface_config.values.key.clone(),
                current_interface_config.values.key1.clone(),
            )
        }
        (_a, _b) => {
            return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
        }
    };
    if encryption != "none" && key.is_none() {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
    }
    if let Some(channel) = req.get_channel() {
        if uci
            .set(UbusUciSet {
                config: "wireless",
                section: "radio0",
                values: WirelessRadioChannel { channel: channel.to_string() },
            })
            .await
            .is_err()
        {
            return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
        }
    }
    let _ = uci
        .delete_one(UbusUciGetOne {
            config: "wireless",
            section: "wifinet0",
            option: "bssid",
        })
        .await;
    // no xbdm when adhoc!
    let _ = uci
        .set(UbusUciSet {
            config: "wireless",
            section: "wifinet1",
            values: Disabled { disabled: true },
        })
        .await;
    if uci
        .set(UbusUciSet {
            config: "wireless",
            section: "wifinet0",
            values: WirelessIface {
                mode: "adhoc".to_string(),
                macaddr: Some(macaddr_to_string(paired_console)),
                bssid: None,
                ssid: Some(ssid.clone()),
                key,
                key1,
                encryption,
                disabled: false,
            },
        })
        .await
        .is_err()
    {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
    }
    let _ = uci.commit_config("wireless").await;
    restart_wireless(ubus).await;
    // skip checking if ibss came up, it takes too long and xonlinedash times out
    adapter_status.ssid = ssid;
    adapter_status.bssid = None;
    if let Some(channel) = req.get_channel() {
        adapter_status.channel = *channel;
    }
    adapter_status.auth_status = AuthStatus::Authenticated;
    adapter_status.avg_rssi = -71;
    adapter_status.link_state = LinkState::AdHoc;
    ConnectToSsidResponse::new(ConnectToSsidResult::Success)
}

async fn process_infrastructure(
    ubus: &UbusConnection,
    uci: &UbusUci<'_>,
    _is_role_switch: bool,
    deadline: Instant,
    paired_console: &[u8; 6],
    adapter_settings: &AdapterSettings,
    adapter_status: &mut AdapterStatus,
    req: &ConnectToSsidRequest,
    wpa_events: &mut UbusSubscription<'_, UbusWpaSupplicantSubscriptionEvent>,
) -> ConnectToSsidResponse {
    let Ok(current_interface_config) = uci
        .get::<WirelessIface>(UbusUciGet {
            config: "wireless",
            section: "wifinet0",
        })
        .await
    else {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
    };
    let existing = current_interface_config.values.clone();
    let Some(ssid) = req
        .get_ssid()
        .and_then(|ssid_bytes| trim_nul(ssid_bytes))
        .or_else(|| current_interface_config.values.ssid)
    else {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
    };
    let (encryption, key, key1) = match (req.get_wpa_auth_encoding(), req.get_initial_enc_type()) {
        (
            Some(WpaAuthEncoding::WpaEnterprise),
            Some(EncodingType::Open | EncodingType::Unspecified),
        ) => {
            // no support for wpa enterprise
            return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
        }
        (Some(WpaAuthEncoding::WpaRsn), Some(EncodingType::Open | EncodingType::Unspecified)) => {
            let Some(preshared_key) = req.get_wpa_passphrase().and_then(trim_nul).or_else(|| {
                // only fall back to existing psk if it was already wpa - not sure if this can happen
                if current_interface_config
                    .values
                    .encryption
                    .starts_with("psk")
                {
                    return current_interface_config.values.key;
                }
                None
            }) else {
                return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
            };
            ("psk2+sae".to_string(), Some(preshared_key), None)
        }
        (Some(WpaAuthEncoding::Open), Some(EncodingType::Wep64)) => {
            let Some(wep64_key) = req.get_wep_key_slot0().map(bytes_to_hex).or_else(|| {
                if current_interface_config
                    .values
                    .encryption
                    .starts_with("wep")
                {
                    return current_interface_config
                        .values
                        .key1
                        .filter(|key| key.len() == 10);
                }
                None
            }) else {
                return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
            };
            (
                "wep-open".to_string(),
                Some("1".to_string()),
                Some(wep64_key),
            )
        }
        (Some(WpaAuthEncoding::Open), Some(EncodingType::Wep128)) => {
            let Some(wep64_key) = req.get_wep128_key().map(bytes_to_hex).or_else(|| {
                if current_interface_config
                    .values
                    .encryption
                    .starts_with("wep")
                {
                    return current_interface_config
                        .values
                        .key1
                        .filter(|key| key.len() == 26);
                }
                None
            }) else {
                return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
            };
            (
                "wep-open".to_string(),
                Some("1".to_string()),
                Some(wep64_key),
            )
        }
        (Some(WpaAuthEncoding::Open), Some(EncodingType::Open | EncodingType::Unspecified)) => {
            ("none".to_string(), None, None)
        }
        (None, None) => {
            // partial request, use existing
            (
                current_interface_config.values.encryption.clone(),
                current_interface_config.values.key.clone(),
                current_interface_config.values.key1.clone(),
            )
        }
        (_a, _b) => {
            return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
        }
    };
    if encryption != "none" && key.is_none() {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
    }
    let ssid_changed = existing.ssid.as_ref().map(|s| *s != ssid).unwrap_or(true);
    let mut iface = WirelessIface {
        mode: "sta".to_string(),
        macaddr: Some(macaddr_to_string(paired_console)),
        bssid: None,
        ssid: Some(ssid),
        key,
        key1,
        encryption,
        disabled: false,
    };
    if let Some(bssid) = req.get_bssid() {
        iface.bssid = Some(macaddr_to_string(bssid));
    } else if ssid_changed {
        let _ = uci
            .delete_one(UbusUciGetOne {
                config: "wireless",
                section: "wifinet0",
                option: "bssid",
            })
            .await;
        let _ = uci
            .delete_one(UbusUciGetOne {
                config: "wireless",
                section: "wifinet1",
                option: "bssid",
            })
            .await;
    } else {
        iface.bssid = existing.bssid.clone();
    }
    let iface_changed = existing != iface;
    if uci
        .set(UbusUciSet {
            config: "wireless",
            section: "wifinet0",
            values: iface.clone(),
        })
        .await
        .is_err()
    {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
    }
    iface.disabled = !adapter_settings.xdk_compatibility;
    let mut xdk_macaddr = paired_console.clone();
    xdk_macaddr[5] = xdk_macaddr[5].overflowing_add(1).0;
    iface.macaddr = Some(macaddr_to_string(xdk_macaddr));
    if uci
        .set(UbusUciSet {
            config: "wireless",
            section: "wifinet1",
            values: iface,
        })
        .await
        .is_err()
    {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Error);
    }

    // in case there was no changes, immediately reply with the current status if its associated
    // if not assicated continue resetting in case the ssid became available or password changed etc
    let wpa_supplicant = ubus
        .wpa_supplicant()
        .expect("wpa_supplicant is always available");
    let mut current_state = wpa_supplicant
        .iface_status(UbusWpaSupplicantIfaceStatusArgs { name: IFNAME })
        .await
        .ok()
        .map(|status| status.state);
    if !iface_changed
        && current_state.is_some_and(|state| {
            matches!(state, UbusWpaSupplicantSubscriptionEventState::Completed)
        })
    {
        return ConnectToSsidResponse::new(ConnectToSsidResult::Success);
    }
    let _ = uci.commit_config("wireless").await;
    wpa_events.drain();
    restart_wireless(ubus).await;
    loop {
        match timeout_at(deadline, wpa_events.next()).await {
            Ok(Some(event)) => {
                State::process_wpa_supplicant_event(adapter_status, &event);
                if let UbusWpaSupplicantSubscriptionEvent::InterfaceStateChanged {
                    name, state, ..
                } = &event
                    && name == IFNAME
                    && matches!(state, UbusWpaSupplicantSubscriptionEventState::Completed)
                {
                    return ConnectToSsidResponse::new(ConnectToSsidResult::Success);
                }
            }
            Ok(None) => {
                return ConnectToSsidResponse::new(ConnectToSsidResult::Rejected);
            }
            Err(..) => {
                current_state = wpa_supplicant
                    .iface_status(UbusWpaSupplicantIfaceStatusArgs { name: IFNAME })
                    .await
                    .ok()
                    .map(|status| status.state);
                if current_state.is_some_and(|state| {
                    matches!(state, UbusWpaSupplicantSubscriptionEventState::Completed)
                }) {
                    return ConnectToSsidResponse::new(ConnectToSsidResult::Success);
                }
                return ConnectToSsidResponse::new(ConnectToSsidResult::Timeout);
            }
        }
    }
}
