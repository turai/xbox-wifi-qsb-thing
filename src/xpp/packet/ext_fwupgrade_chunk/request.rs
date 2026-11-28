use crate::xpp::{XppRawPacket, XppRequest};
use binrw::BinRead;
use std::{
    io::{Cursor, Error},
    mem::take,
};

#[derive(Debug, BinRead)]
#[br(import(raw_packet: XppRawPacket))]
pub struct FWUpgradeChunkRequest {
    #[br(calc = raw_packet)]
    raw_packet: XppRawPacket,
    pub offset: u32,
    pub payload_size: u16,
    #[br(assert(payload_size <= 982), count = payload_size as usize)]
    pub payload: Vec<u8>,
    #[br(align_after = 4)]
    pub sha1: [u8; 20],
}

impl XppRequest for FWUpgradeChunkRequest {
    type Response = super::FWUpgradeChunkResponse;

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
