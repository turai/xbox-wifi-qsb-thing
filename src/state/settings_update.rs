use crate::{
    state::{AdapterSettings, AdapterStatus, State, connect_to_ssid::restart_wireless},
    xpp::{
        XppProtocolHandler,
        ext_settings::SettingTLV,
        ext_settings_update::{SettingsUpdateRequest, SettingsUpdateResponse},
        handshake::LinkState,
    },
};
use serde::{Deserialize, Serialize};
use ubus::{UbusConnection, UbusUciSet};

pub async fn process(
    ubus: &UbusConnection,
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    adapter_settings: &mut AdapterSettings,
    adapter_status: &AdapterStatus,
    settings_update_request: SettingsUpdateRequest,
) {
    let mut requires_wireless_restart = false;
    let uci = ubus.uci().expect("uci unavailable");
    for tlv in &settings_update_request.tlvs {
        match tlv {
            SettingTLV::XDKCompatibility(enabled) => {
                if adapter_settings.xdk_compatibility != *enabled
                    && adapter_status.link_state != LinkState::AdHoc
                {
                    #[derive(Debug, Serialize, Deserialize)]
                    struct ToggleXDKCompatibility {
                        xdk_mode: bool,
                    }
                    #[derive(Debug, Serialize, Deserialize)]
                    struct ToggleXDKInterface {
                        disabled: bool,
                    }
                    let _ = uci
                        .set(UbusUciSet {
                            config: "xboxd",
                            section: "settings",
                            values: ToggleXDKCompatibility { xdk_mode: *enabled },
                        })
                        .await;
                    // if phy0 is disabled, not associated or adhoc then skip enabling
                    if adapter_status.link_state == LinkState::Infrastructure {
                        let _ = uci
                            .set(UbusUciSet {
                                config: "wireless",
                                section: "wifinet1",
                                values: ToggleXDKInterface {
                                    disabled: !*enabled,
                                },
                            })
                            .await;
                        requires_wireless_restart = true;
                    }
                }
            }
        }
    }
    let _ = uci.commit(ubus::UbusUciCommit { config: "xboxd" }).await;
    if requires_wireless_restart {
        let _ = uci.commit(ubus::UbusUciCommit { config: "wireless" }).await;
        restart_wireless(ubus).await;
    }
    // required for replying with actual values since there's no fail condition on sets
    State::update_settings(ubus, adapter_settings).await;
    let response = SettingsUpdateResponse::new(&settings_update_request, adapter_settings);
    let _ = xpp_handler
        .send_packet(mac, &settings_update_request, response)
        .await;
}
