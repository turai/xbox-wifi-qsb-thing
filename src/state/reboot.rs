use crate::xpp::{
    XppProtocolHandler, ext_reboot::{RebootRequest, RebootResponse},
};
use ubus::UbusConnection;

pub async fn process(
    ubus: &UbusConnection,
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    reboot_request: RebootRequest,
) {
    let rpc_sys = ubus.rpc_sys().expect("rpc-sys must be available");
    let _ = xpp_handler
        .send_packet(mac, &reboot_request, RebootResponse::from(true))
        .await;
    let _ = rpc_sys.reboot(()).await;
}
