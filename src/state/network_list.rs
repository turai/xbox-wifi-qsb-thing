use crate::{
    state::RADIO,
    xpp::{
        XppProtocolHandler,
        network_list::{NetworkListRequest, NetworkListResponse},
    },
};
use ubus::{UbusConnection, UbusIwInfoInfoArgs};

pub async fn process(
    ubus: &UbusConnection,
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    network_list_request: NetworkListRequest,
) {
    let iwinfo = ubus.iwinfo().expect("iwinfo must be available");
    let networks = iwinfo
        .scan(UbusIwInfoInfoArgs { device: RADIO })
        .await
        .map(|scan_result| scan_result.results)
        .unwrap_or_default();
    let response = NetworkListResponse::new(&networks);
    let _ = xpp_handler
        .send_packet(mac, &network_list_request, response)
        .await;
}
