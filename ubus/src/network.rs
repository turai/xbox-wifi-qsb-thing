super::ubus_intf!(Network, "network");

impl<'a> UbusNetwork<'a> {
    super::ubus_rpc!(reload, ());
    super::ubus_rpc!(restart, ());
}
