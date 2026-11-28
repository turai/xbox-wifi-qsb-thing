use crate::xpp::{XppPacketType, XppResponse, bw_util::brw_write_bool};
use binrw::BinWrite;

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct RebootResponse {
    #[bw(write_with = brw_write_bool, align_after = 4)]
    success: bool,
}

impl From<bool> for RebootResponse {
    fn from(result: bool) -> Self {
        Self { success: result }
    }
}

impl XppResponse for RebootResponse {
    type Request = super::RebootRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::ExtRebootRsp
    }

    fn len(&self) -> usize {
        4
    }
}
