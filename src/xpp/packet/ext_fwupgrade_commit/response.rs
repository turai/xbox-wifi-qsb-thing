use crate::xpp::{XppPacketType, XppResponse, ext_fwupgrade_start::FWUpgradeResult};
use binrw::BinWrite;

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct FWUpgradeCommitResponse {
    #[bw(align_after = 4)]
    result: FWUpgradeResult,
}

impl From<FWUpgradeResult> for FWUpgradeCommitResponse {
    fn from(result: FWUpgradeResult) -> Self {
        Self { result }
    }
}

impl XppResponse for FWUpgradeCommitResponse {
    type Request = super::FWUpgradeCommitRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::ExtFWUpgradeCommitRsp
    }

    fn len(&self) -> usize {
        4
    }
}
