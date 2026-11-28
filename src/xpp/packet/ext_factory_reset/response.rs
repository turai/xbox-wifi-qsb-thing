use crate::xpp::{XppPacketType, XppResponse, bw_util::brw_write_bool};
use binrw::BinWrite;

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct FactoryResetResponse {
    #[bw(write_with = brw_write_bool, align_after = 4)]
    success: bool,
}

impl From<bool> for FactoryResetResponse {
    fn from(result: bool) -> Self {
        Self { success: result }
    }
}

impl XppResponse for FactoryResetResponse {
    type Request = super::FactoryResetRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::ExtResetRsp
    }

    fn len(&self) -> usize {
        4
    }
}
