use crate::xpp::{XppRawPacket, XppRequest};
use binrw::{BinRead, BinWrite, Endian, prelude::BinResult};
use std::{
    io::{Cursor, Error, Read, Seek},
    mem::take,
};

#[derive(Debug, Clone, Copy)]
pub enum SettingTLV {
    XDKCompatibility(bool),
}

impl SettingTLV {
    pub fn len(&self) -> usize {
        2 + match self {
            Self::XDKCompatibility(..) => 1,
        }
    }
}

impl BinRead for SettingTLV {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: Endian,
        _args: Self::Args<'_>,
    ) -> BinResult<Self> {
        let r#type: u8 = u8::read_options(reader, endian, ())?;
        let len: u8 = u8::read_options(reader, endian, ())?;
        let pos = reader.stream_position()?;
        match r#type {
            0x01 if len == 1 => {
                let value = u8::read_options(reader, endian, ())?;
                Ok(Self::XDKCompatibility(value == 1))
            }
            _ => Err(binrw::Error::NoVariantMatch { pos }),
        }
    }
}

impl BinWrite for SettingTLV {
    type Args<'a> = ();

    fn write_options<W: std::io::prelude::Write + Seek>(
        &self,
        writer: &mut W,
        endian: Endian,
        args: Self::Args<'_>,
    ) -> BinResult<()> {
        let (r#type, len) = match self {
            Self::XDKCompatibility(..) => (0x01, 1),
        };
        u8::write_options(&r#type, writer, endian, args)?;
        u8::write_options(&len, writer, endian, args)?;
        match self {
            Self::XDKCompatibility(enabled) => {
                let enabled_byte = if *enabled { 1 } else { 0 };
                u8::write_options(&enabled_byte, writer, endian, args)
            }
        }
    }
}

#[derive(Debug, BinRead)]
#[allow(unused)]
#[br(import(raw_packet: XppRawPacket))]
pub struct SettingsRequest {
    #[br(calc = raw_packet)]
    raw_packet: XppRawPacket,
    num_tlvs: u8,
    #[br(count = num_tlvs as usize)]
    pub tlvs: Vec<SettingTLV>,
}

impl XppRequest for SettingsRequest {
    type Response = super::SettingsResponse;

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
