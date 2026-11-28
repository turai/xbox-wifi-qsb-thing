use serde::{Deserialize, Serialize};
use structstruck::strike;

#[derive(Debug, Serialize)]
pub struct UbusWpaSupplicantIfaceStatusArgs<'a> {
    pub name: &'a str,
}

strike! {
    #[allow(unused, clippy::enum_variant_names)]
    #[structstruck::each[derive(Debug, Serialize, Deserialize)]]
    pub enum UbusWpaSupplicantSubscriptionEvent {
        #[serde(rename = "iface.remove")]
        InterfaceRemoved {
            name: String,
        },
        #[serde(rename = "iface.add")]
        InterfaceAdded {
            name: String,
        },
        #[serde(rename = "iface.state")]
        InterfaceStateChanged {
            name: String,
            state: #[serde(rename_all = "SCREAMING_SNAKE_CASE")] pub enum UbusWpaSupplicantSubscriptionEventState {
                Scanning,
                Authenticating,
                Associating,
                Associated,
                #[serde(rename = "4WAY_HANDSHAKE")]
                FourWayHandshake,
                GroupHandshake,
                Completed,
                Disconnected,
                Inactive,
                InterfaceDisabled
            },
            sec_chan_offset: u32,
            frequency: u32
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UbusWpaSupplicantIfaceStatus {
    pub state: UbusWpaSupplicantSubscriptionEventState,
    pub sec_chan_offset: u32,
    pub frequency: u32,
    // pub links: ??? - don't care
}

super::ubus_intf!(WpaSupplicant, "wpa_supplicant");

impl<'a> UbusWpaSupplicant<'a> {
    super::ubus_rpc!(
        iface_status,
        UbusWpaSupplicantIfaceStatus,
        UbusWpaSupplicantIfaceStatusArgs<'_>
    );
}
