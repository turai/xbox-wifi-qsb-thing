use crate::{
    state::AdapterSettings,
    xpp::{
        XppProtocolHandler, ext_settings::{SettingsRequest, SettingsResponse},
    },
};

pub async fn process(
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    adapter_settings: &AdapterSettings,
    settings_request: SettingsRequest,
) {
    let response = SettingsResponse::new(&settings_request, adapter_settings);
    let _ = xpp_handler
        .send_packet(mac, &settings_request, response)
        .await;
}
