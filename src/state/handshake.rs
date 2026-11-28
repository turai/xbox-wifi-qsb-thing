use crate::{
    state::{AdapterStatus, Secrets},
    util::macaddr_to_string,
    xpp::{
        XppProtocolHandler, XppRequest,
        handshake::{HandshakeRequest, HandshakeResponse},
    },
};
use serde::{Deserialize, Serialize};
use ubus::{UbusConnection, UbusUciSet};

pub async fn process(
    ubus: &UbusConnection,
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    secrets: &Secrets,
    paired_console: &mut [u8; 6],
    adapter_status: &mut AdapterStatus,
    handshake_request: HandshakeRequest,
) {
    #[derive(Debug, Serialize, Deserialize)]
    struct ConsoleMacAddress {
        mac_addr: String,
    }
    #[derive(Debug, Serialize, Deserialize)]
    struct RadioMacAddress {
        macaddr: String,
    }
    let console_mac = macaddr_to_string(handshake_request.sender_mac());
    let response = HandshakeResponse::new(mac, secrets, adapter_status, &handshake_request);
    let uci = ubus.uci().expect("uci must be available");
    let _ = uci
        .set(UbusUciSet {
            config: "xboxd",
            section: "console",
            values: ConsoleMacAddress {
                mac_addr: console_mac.clone(),
            },
        })
        .await;
    let _ = uci.commit_config("xboxd").await;
    let _ = uci
        .set(UbusUciSet {
            config: "wireless",
            section: "wifinet0",
            values: RadioMacAddress {
                macaddr: console_mac,
            },
        })
        .await;
    let _ = uci.commit_config("wireless").await;
    *paired_console = *handshake_request.sender_mac();
    let _ = xpp_handler
        .send_packet(mac, &handshake_request, response)
        .await;
}
