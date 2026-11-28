use crate::xpp::{XppRawPacket, XppRequest, bw_util::brw_read_bool};
use binrw::BinRead;
use std::{
    io::{Cursor, Error},
    mem::take,
};

#[derive(Debug, BinRead)]
#[br(import(raw_packet: XppRawPacket))]
pub struct FWUpgradeStartRequest {
    #[br(calc = raw_packet)]
    raw_packet: XppRawPacket,
    #[br(parse_with = brw_read_bool)]
    pub cancel_ongoing: bool,
    pub file_size: u32,
    pub sha1_hash: [u8; 20],
}

impl XppRequest for FWUpgradeStartRequest {
    type Response = super::FWUpgradeStartResponse;

    fn from_raw_packet(mut raw_packet: XppRawPacket) -> Result<Self, Error> {
        let payload = take(&mut raw_packet.payload);
        let mut reader = Cursor::new(payload);
        Self::read_be_args(&mut reader, (raw_packet,)).map_err(|err| Error::other(err.to_string()))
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
