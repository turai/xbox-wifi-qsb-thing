use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct RpcSysUpgradeStart {
    pub keep: bool,
}

super::ubus_intf!(RpcSys, "rpc-sys");

impl<'a> UbusRpcSys<'a> {
    super::ubus_rpc!(upgrade_start, (), RpcSysUpgradeStart);
    super::ubus_rpc!(reboot, (), ());
    super::ubus_rpc!(factory, (), ());
}
