use crate::xpp::{XppPacketType, XppResponse, ext_fwupgrade_start::FWUpgradeResult};
use binrw::BinWrite;

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct FWUpgradeChunkResponse {
    #[bw(align_after = 4)]
    result: FWUpgradeResult,
}

impl From<FWUpgradeResult> for FWUpgradeChunkResponse {
    fn from(result: FWUpgradeResult) -> Self {
        Self { result }
    }
}

impl XppResponse for FWUpgradeChunkResponse {
    type Request = super::FWUpgradeChunkRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::ExtFWUpgradeChunkRsp
    }

    fn len(&self) -> usize {
        4
    }
}
