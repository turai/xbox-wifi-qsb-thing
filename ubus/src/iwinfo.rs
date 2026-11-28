use serde::{Deserialize, Serialize};
use structstruck::strike;

#[derive(Serialize)]
pub struct UbusIwInfoInfoArgs<'a> {
    pub device: &'a str,
}
strike! {
    #[structstruck::each[allow(unused)]]
    #[structstruck::each[derive(Debug, Deserialize)]]
    pub struct UbusIwInfoInfo {
        pub phy: String,
        pub ssid: Option<String>,
        pub bssid: Option<String>,
        pub country: String,
        pub mode: Option<String>,
        pub channel: Option<u32>,
        pub center_chan1: Option<u32>,
        pub center_chan2: Option<u32>,
        pub frequency: Option<u32>,
        pub frequency_offset: Option<u32>,
        pub txpower: Option<u32>,
        pub txpower_offset: Option<u32>,
        pub quality: Option<u32>,
        pub quality_max: Option<u32>,
        pub signal: Option<i32>,
        pub noise: Option<i32>,
        pub bitrate: Option<u32>,
        pub encryption: Option<
        #[structstruck::each[derive(Clone)]]
        pub struct UbusIwInfoInfoEncryption {
            pub enabled: bool,
            pub wep: Option<Vec<String>>,
            pub wpa: Option<Vec<u32>>,
            pub authentication: Option<Vec<String>>,
            pub ciphers: Option<Vec<String>>,
        }>,
        pub htmodes: Vec<String>,
        pub hwmodes: Vec<String>,
        pub hwmode: Option<String>,
        pub htmode: Option<String>,
        pub hwmodes_text: Option<String>,
        pub hardware: struct UbusIwInfoInfoHardware {
            pub id: Vec<u32>,
            pub name: String,
        },
    }
}

strike! {
    #[structstruck::each[allow(unused)]]
    #[structstruck::each[derive(Debug, Deserialize)]]
    pub struct UbusIwInfoScan {
        pub results: Vec<
        #[structstruck::each[derive(Clone)]]
        pub struct UbusIwInfoScanResult {
            pub ssid: Option<String>,
            pub bssid: String,
            pub mode: String,
            pub band: Option<u32>,
            pub channel: u32,
            pub mhz: u32,
            pub signal: i32,
            pub quality: u32,
            pub quality_max: u32,
            pub ht_operation: Option<pub struct UbusIwInfoScanResultHtOperation {
                pub primary_channel: u32,
                pub secondary_channel_offset: String,
                pub channel_width: u32,
            }>,
            pub vht_operation: Option<pub struct UbusIwInfoScanResultVhtOperation {
                pub channel_width: u32,
                pub center_freq_1: u32,
                pub center_freq_2: u32,
            }>,
            pub he_operation: Option<pub struct UbusIwInfoScanResultHeOperation {
                pub channel_width: u32,
                pub center_freq_1: u32,
                pub center_freq_2: u32,
            }>,
            pub eht_operation: Option<pub struct UbusIwInfoScanResultEhtOperation {
                pub channel_width: u32,
                pub center_freq_1: u32,
                pub center_freq_2: u32,
            }>,
            pub encryption: UbusIwInfoInfoEncryption
        }>
    }
}

#[allow(unused)]
#[derive(Debug, Deserialize)]
pub struct UbusIwInfoDevices {
    results: Vec<String>,
}

strike! {
    #[structstruck::each[allow(unused)]]
    #[structstruck::each[derive(Debug, Deserialize)]]
    pub struct UbusIwInfoAssocList {
        pub results: Vec<pub struct UbusIwInfoAssocEntry {
            pub mac: String,
            pub signal: Option<i32>,
            pub signal_avg: Option<i32>,
            pub noise: Option<i32>,
            pub inactive: Option<u32>,
            pub connected_time: Option<u32>,
            pub thr: Option<u32>,
            pub authorized: Option<bool>,
            pub authenticated: Option<bool>,
            pub preamble: Option<String>,
            pub wme: Option<bool>,
            pub mfp: Option<bool>,
            pub tdls: Option<bool>,
            #[serde(rename = "mesh llid")]
            pub mesh_llid: Option<u16>,
            #[serde(rename = "mesh plid")]
            pub mesh_plid: Option<u16>,
            #[serde(rename = "mesh plink")]
            pub mesh_plink: Option<String>,
            #[serde(rename = "mesh local PS")]
            pub mesh_local_ps: Option<String>,
            #[serde(rename = "mesh peer PS")]
            pub mesh_peer_ps: Option<String>,
            #[serde(rename = "mesh non-peer PS")]
            pub mesh_nonpeer_ps: Option<String>,
            pub rx: Option<pub struct UbusIwInfoAssocDir {
                pub drop_misc: Option<u64>,
                pub failed: Option<u32>,
                pub retries: Option<u32>,
                pub packets: Option<u32>,
                pub bytes: Option<u64>,
                pub ht: Option<bool>,
                pub vht: Option<bool>,
                pub he: Option<bool>,
                pub eht: Option<bool>,
                pub mhz: Option<u32>,
                pub rate: Option<u32>,
                pub mcs: Option<u32>,
                #[serde(rename = "40mhz")]
                pub mhz_40: Option<bool>,
                pub short_gi: Option<bool>,
                pub nss: Option<u32>,
                pub he_gi: Option<u32>,
                pub he_dcm: Option<u32>,
                pub eht_gi: Option<u32>,
            }>,
            pub tx: Option<UbusIwInfoAssocDir>,
        }>,
    }
}

super::ubus_intf!(IwInfo, "iwinfo");

impl<'a> UbusIwInfo<'a> {
    super::ubus_rpc!(devices, UbusIwInfoDevices);
    super::ubus_rpc!(info, UbusIwInfoInfo, UbusIwInfoInfoArgs<'_>);
    super::ubus_rpc!(assoclist, UbusIwInfoAssocList, UbusIwInfoInfoArgs<'_>);
    super::ubus_rpc!(scan, UbusIwInfoScan, UbusIwInfoInfoArgs<'_>);
}
