use crate::xpp::{
    XppRequest,
    bacon::TxRateCode,
    handshake::{Cipher, DhcpState},
    packet::XppRawPacket,
};
use binrw::{BinRead, BinWrite};
use bitflags::bitflags;
use std::{
    io::{Cursor, Error, Seek, prelude::Read},
    mem::take,
    net::Ipv4Addr,
};

#[allow(unused)]
#[derive(Debug, BinRead)]
#[br(import(raw_packet: XppRawPacket))]
pub struct AdapterInfoRequest {
    #[br(calc = raw_packet)]
    raw_packet: XppRawPacket,
    num_tlvs: u8,
    #[br(count = num_tlvs as usize)]
    pub(super) requested_tlvs: Vec<AdapterInfoRequestTlv>,
}

impl XppRequest for AdapterInfoRequest {
    type Response = super::AdapterInfoResponse;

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

bitflags! {
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    pub struct AuthType: u8 {
        const OPEN_NETWORK = 0x02;
        const WEP = 0x04;
        const WPA_INFRASTRUCTURE = 0x10;
        const WPA_OSA = 0x20;
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, BinWrite)]
#[bw(big)]
#[bw(repr = u8)]
pub enum RadioState {
    #[default]
    Idle = 0x01,
    Associated = 0x02,
}

#[allow(dead_code)]
#[derive(Debug, Default, Clone, Copy, PartialEq, BinWrite)]
#[bw(big)]
#[bw(repr = u8)]
pub enum RegulatoryDomain {
    NorthAmerica = 0x10,
    Canada = 0x20,
    Europe = 0x30,
    Spain = 0x31,
    France = 0x32,
    Japan = 0x40,
    JapanAll = 0x41,
    #[default]
    Unknown = 0x00,
}

impl From<&str> for RegulatoryDomain {
    fn from(value: &str) -> Self {
        match value {
            "US" => Self::NorthAmerica,
            "CA" => Self::Canada,
            "ES" => Self::Spain,
            "FR" => Self::France,
            "JP" => Self::JapanAll,
            "AT" | "BE" | "BG" | "HR" | "CY" | "CZ" | "DK" | "EE" | "FI" | "DE" | "GR" | "HU"
            | "IE" | "IT" | "LV" | "LT" | "LU" | "MT" | "NL" | "PL" | "PT" | "RO" | "SK" | "SI"
            | "SE" => Self::Europe,
            _ => Self::Unknown,
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Default, Clone, Copy, PartialEq, BinWrite)]
#[bw(big)]
#[bw(repr = u8)]
pub enum ReconnectMode {
    Unknown0 = 0x0,
    #[default]
    Unknown1 = 0x1,
    Unknown2 = 0x2,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, BinWrite)]
#[bw(big)]
#[bw(repr = u8)]
pub enum AdHocChannel {
    #[default]
    NorthAmerica = 0x00,
    Japan = 0x01,
    Europe = 0x02,
    Australia = 0x03,
    Korea = 0x04,
}

impl From<&str> for AdHocChannel {
    fn from(value: &str) -> Self {
        match value {
            "JP" => Self::Japan,
            "AU" => Self::Australia,
            "KR" => Self::Korea,
            "US" | "CA" | "MX" => Self::NorthAmerica,
            "AT" | "BE" | "BG" | "HR" | "CY" | "CZ" | "DK" | "EE" | "FI" | "FR" | "DE" | "GR"
            | "HU" | "IE" | "IT" | "LV" | "LT" | "LU" | "MT" | "NL" | "PL" | "PT" | "RO" | "SK"
            | "SI" | "ES" | "SE" => Self::Europe,
            _ => Self::NorthAmerica,
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum AdapterInfoRequestTlv {
    IpAddress(Ipv4Addr),
    ConnectionState(DhcpState),
    AdminPassword([u8; 16]),
    NetworkMode(bool),
    RadioChannel(u8),
    Bssid([u8; 6]),
    Ssid([u8; 32]),
    AuthType(AuthType),
    EncTypeEcho(Cipher),
    WepKeySlot0(()),
    WepKeySlot1(()),
    WepKeySlot2(()),
    WepKeySlot3(()),
    CurrentChannel(AdHocChannel),
    Wep128Key(()),
    WpaPmk(()),
    RadioState(RadioState),
    AdapterMac([u8; 6]),
    RegulatoryDomain(RegulatoryDomain),
    NetResetParam(ReconnectMode),
    Channel(u8),
    TxRateCode(TxRateCode),
    EepromBlock0(()),
    EepromBlock1(()),
    EepromBlock2(()),
    EepromBlock3(()),
}

macro_rules! read_req_tlv {
    ($variant:ident, $length:ident, $length_pos:ident, $exp_len:expr) => {{
        if $length != $exp_len {
            return Err(binrw::Error::AssertFail {
                pos: $length_pos,
                message: format!(
                    "{} length hint must be {} bytes",
                    stringify!($variant),
                    $exp_len
                ),
            });
        }
        return Ok(Self::$variant(Default::default()));
    }};
    (sd $variant:ident, $length:ident, $length_pos:ident, $exp_len:expr, $default:expr) => {{
        if $length != $exp_len {
            return Err(binrw::Error::AssertFail {
                pos: $length_pos,
                message: format!(
                    "{} length hint must be {} bytes",
                    stringify!($variant),
                    $exp_len
                ),
            });
        }
        return Ok(Self::$variant($default));
    }};
    ($variant:ident, $length:ident, $length_pos:ident, $exp_length_s:expr, $exp_length_e:expr) => {{
        if !($exp_length_s..=$exp_length_e).contains(&$length) {
            return Err(binrw::Error::AssertFail {
                pos: $length_pos,
                message: format!(
                    "{} length hint must be {} to {} bytes",
                    stringify!($variant),
                    $exp_length_s,
                    $exp_length_e
                ),
            });
        }
        Ok(Self::$variant(Default::default()))
    }};
}

impl BinRead for AdapterInfoRequestTlv {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: binrw::Endian,
        _args: Self::Args<'_>,
    ) -> binrw::prelude::BinResult<Self> {
        let tag = u8::read_options(reader, endian, ())?;
        let length_pos = reader.stream_position()?;
        let length = u8::read_options(reader, endian, ())?;
        #[allow(overflowing_literals, unused_comparisons)]
        match tag {
            0x01 => read_req_tlv!(sd IpAddress, length, length_pos, 4, Ipv4Addr::UNSPECIFIED),
            0x02 => read_req_tlv!(ConnectionState, length, length_pos, 1),
            0x03 => read_req_tlv!(AdminPassword, length, length_pos, 1, 16),
            0x04 => read_req_tlv!(NetworkMode, length, length_pos, 1),
            0x05 => read_req_tlv!(RadioChannel, length, length_pos, 1),
            0x06 => read_req_tlv!(Bssid, length, length_pos, 6),
            0x07 => read_req_tlv!(Ssid, length, length_pos, 1, 32),
            0x08 => read_req_tlv!(AuthType, length, length_pos, 1),
            0x09 => read_req_tlv!(EncTypeEcho, length, length_pos, 1),
            0x0a => read_req_tlv!(WepKeySlot0, length, length_pos, 0),
            0x0b => read_req_tlv!(WepKeySlot1, length, length_pos, 0),
            0x0c => read_req_tlv!(WepKeySlot2, length, length_pos, 0),
            0x0d => read_req_tlv!(WepKeySlot3, length, length_pos, 0),
            0x0e => read_req_tlv!(CurrentChannel, length, length_pos, 1),
            0x0f => read_req_tlv!(Wep128Key, length, length_pos, 0),
            0x10 => read_req_tlv!(WpaPmk, length, length_pos, 0),
            0x11 => read_req_tlv!(RadioState, length, length_pos, 1),
            0x81 => read_req_tlv!(AdapterMac, length, length_pos, 6),
            0x82 => read_req_tlv!(RegulatoryDomain, length, length_pos, 1),
            0x83 => read_req_tlv!(NetResetParam, length, length_pos, 1),
            0x84 => read_req_tlv!(Channel, length, length_pos, 1),
            0x85 => read_req_tlv!(TxRateCode, length, length_pos, 1),
            0x86 => read_req_tlv!(EepromBlock0, length, length_pos, 512),
            0x87 => read_req_tlv!(EepromBlock1, length, length_pos, 512),
            0x88 => read_req_tlv!(EepromBlock2, length, length_pos, 512),
            0x89 => read_req_tlv!(EepromBlock3, length, length_pos, 512),
            _ => Err(binrw::Error::NoVariantMatch {
                pos: length_pos + 1,
            }),
        }
    }
}
