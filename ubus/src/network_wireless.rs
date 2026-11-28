use crate::UbusEmpty;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use structstruck::strike;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct UbusNetworkWirelessDevice<'a> {
    pub device: &'a str,
}

strike! {
    #[structstruck::each[allow(unused)]]
    #[structstruck::each[derive(Debug, Default, Deserialize)]]
    pub struct UbusNetworkWirelessStatusEntry {
        pub up: bool,
        pub pending: bool,
        pub autostart: bool,
        #[serde(default)]
        pub disabled: bool,
        pub retry_setup_failed: bool,
        pub config: struct UbusNetworkWirelessStatusEntryConfig {
            #[serde(default)]
            pub disabled: bool,
            #[serde(rename = "type")]
            pub type_: String,
            pub channel: String,
            pub htmode: Option<String>,
            pub hwmode: Option<String>,
            pub path: String
        },
        pub interfaces: Vec<pub struct UbusNetworkWirelessStatusInterface {
            pub section: String,
            pub ifname: Option<String>,
            pub config: pub struct UbusNetworkWirelessStatusInterfaceConfig {
                pub mode: Option<String>,
                pub ssid: Option<String>,
                pub bssid: Option<String>,
                pub encryption: Option<String>,
                pub key: Option<String>,
                pub network: Option<Vec<String>>,
                pub ifname: Option<String>,
                pub macaddr: Option<String>,
                pub disabled: Option<bool>,
                pub wds: Option<bool>,
                pub hidden: Option<bool>,
                pub isolate: Option<bool>,
                pub wmm: Option<bool>,
                pub powersave: Option<bool>,
                pub short_preamble: Option<bool>,
                pub ieee80211w: Option<u32>,
                pub maxassoc: Option<u32>,
            },
            pub vlans: Vec<pub struct UbusNetworkWirelessStatusVlans {
                pub section: String,
                pub ifname: Option<String>,
            }>,
            pub stations: Vec<UbusNetworkWirelessStatusVlans>,
        }>,
    }
}

super::ubus_intf!(NetworkWireless, "network.wireless");

impl<'a> UbusNetworkWireless<'a> {
    super::ubus_rpc!(status, BTreeMap<String, UbusNetworkWirelessStatusEntry>, UbusEmpty);
    super::ubus_rpc!(down, (), UbusNetworkWirelessDevice<'_>);
    super::ubus_rpc!(up, (), UbusNetworkWirelessDevice<'_>);
    super::ubus_rpc!(reconf, (), UbusNetworkWirelessDevice<'_>);
}
