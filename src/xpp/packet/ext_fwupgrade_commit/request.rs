use std::io::Error;

use crate::xpp::{XppRawPacket, XppRequest};
use binrw::BinRead;

#[derive(Debug, BinRead)]
#[br(import(raw_packet: XppRawPacket))]
pub struct FWUpgradeCommitRequest {
    #[br(calc = raw_packet)]
    raw_packet: XppRawPacket,
}

impl XppRequest for FWUpgradeCommitRequest {
    type Response = super::FWUpgradeCommitResponse;

    fn from_raw_packet(raw_packet: XppRawPacket) -> Result<Self, Error> {
        Ok(Self { raw_packet })
    }

    fn xid(&self) -> u16 {
        self.raw_packet.header.xid
    }

    fn version(&self) -> u8 {
        self.raw_packet.header.version
    }

    fn subversion(&self) -> u8 {
        self.raw_packet.header.subversion
    }

    fn sender_mac(&self) -> &[u8; 6] {
        &self.raw_packet.eth_header.source
    }
}
