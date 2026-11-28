use crate::xpp::{XppPacketType, XppResponse};
use binrw::BinWrite;

#[derive(Debug, Default, Clone, Copy, BinWrite)]
#[bw(big, repr = u8)]
pub enum FWUpgradeResult {
    Ok = 0x00,
    UpgradeInProgress = 0x01,
    NoUpgradeInProgress = 0x02,
    CouldntCreateTmpFile = 0x03,
    NotEnoughFreeSpace = 0x04,
    LengthMismatch = 0x05,
    ChecksumMismatch = 0x06,
    WriteError = 0x07,
    InvalidOrMalformedBinary = 0x08,

    #[default]
    Unknown = 0xff,
}

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct FWUpgradeStartResponse {
    #[bw(align_after = 4)]
    result: FWUpgradeResult,
}

impl From<FWUpgradeResult> for FWUpgradeStartResponse {
    fn from(result: FWUpgradeResult) -> Self {
        Self { result }
    }
}

impl XppResponse for FWUpgradeStartResponse {
    type Request = super::FWUpgradeStartRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::ExtFWUpgradeStartRsp
    }

    fn len(&self) -> usize {
        4
    }
}
