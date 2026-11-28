use crate::xpp::{
    XppProtocolHandler,
    ext_factory_reset::{FactoryResetRequest, FactoryResetResponse},
};
use ubus::UbusConnection;

pub async fn process(
    ubus: &UbusConnection,
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    reset_request: FactoryResetRequest,
) {
    let rpc_sys = ubus.rpc_sys().expect("rpc-sys must be available");
    let _ = xpp_handler
        .send_packet(mac, &reset_request, FactoryResetResponse::from(true))
        .await;
    let _ = rpc_sys.factory(()).await;
}
