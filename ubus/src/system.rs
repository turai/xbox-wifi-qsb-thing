use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct UbusSystemValidateFirmwareImage<'a> {
    pub path: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct UbusSystemValidateFirmwareImageResult {
    pub valid: bool,
    #[serde(default)]
    pub forceable: bool,
    #[serde(default)]
    pub allow_backup: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct UbusSystemSysupgrade<'a> {
    pub path: &'a str,
    pub force: bool,
    pub backup: &'a str,
    pub prefix: &'a str,
    pub command: &'a str,
}

#[derive(Debug, Deserialize)]
pub struct UbusSystemSysupgradeResult {
    pub error: String,
}

super::ubus_intf!(System, "system");

impl<'a> UbusSystem<'a> {
    super::ubus_rpc!(
        validate_firmware_image,
        UbusSystemValidateFirmwareImageResult,
        UbusSystemValidateFirmwareImage<'_>
    );
    super::ubus_rpc!(
        sysupgrade,
        UbusSystemSysupgradeResult,
        UbusSystemSysupgrade<'_>
    );
}
