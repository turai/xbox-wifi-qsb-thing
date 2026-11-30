use crate::xpp::{XppPacketType, packet::XppResponse};
use binrw::BinWrite;

#[allow(dead_code)]
#[derive(Debug, PartialEq, Eq, BinWrite)]
#[bw(repr = u8)]
pub enum ConnectToSsidResult {
    Success = 0x00,
    Rejected = 0x01,
    Retry = 0x02,
    Rejected2 = 0x03,
    Error = 0x04,
    Timeout = 0x05,
    Unknown = 0xff,
}

#[derive(Debug, PartialEq, Eq, BinWrite)]
#[bw(big)]
pub struct ConnectToSsidResponse {
    #[bw(pad_after = 3)]
    result: ConnectToSsidResult,
}

impl ConnectToSsidResponse {
    pub fn new(result: ConnectToSsidResult) -> Self {
        Self { result }
    }
}

impl XppResponse for ConnectToSsidResponse {
    type Request = super::ConnectToSsidRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::ConnectToSsidRsp
    }

    fn len(&self) -> usize {
        4
    }
}
