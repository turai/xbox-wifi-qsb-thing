use crate::xpp::{XppRawPacket, XppRequest, ext_settings::SettingTLV};
use binrw::BinRead;
use std::{
    io::{Cursor, Error},
    mem::take,
};

#[derive(Debug, BinRead)]
#[allow(unused)]
#[br(import(raw_packet: XppRawPacket))]
pub struct SettingsUpdateRequest {
    #[br(calc = raw_packet)]
    raw_packet: XppRawPacket,
    num_tlvs: u8,
    #[br(count = num_tlvs as usize)]
    pub tlvs: Vec<SettingTLV>,
}

impl XppRequest for SettingsUpdateRequest {
    type Response = super::SettingsUpdateResponse;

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
