use crate::{
    state::AdapterStatus,
    xpp::{
        XppProtocolHandler,
        bacon::{BeaconRequest, BeaconResponse},
    },
};

pub async fn process(
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    adapter_status: &mut AdapterStatus,
    beacon_request: BeaconRequest,
) {
    let response = BeaconResponse::new(adapter_status);
    let _ = xpp_handler
        .send_packet(mac, &beacon_request, response)
        .await;
}
