use crate::{
    state::AdapterStatus,
    xpp::{
        XppProtocolHandler,
        adapter_info::{AdapterInfoRequest, AdapterInfoResponse},
    },
};

pub async fn process(
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    adapter_status: &mut AdapterStatus,
    mut adapter_info_request: AdapterInfoRequest,
) {
    let response = AdapterInfoResponse::new(&mut adapter_info_request, adapter_status, mac);
    let _ = xpp_handler
        .send_packet(mac, &adapter_info_request, response)
        .await;
}
