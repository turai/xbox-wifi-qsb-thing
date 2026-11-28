use crate::xpp::{
    XppRequest,
    handshake::{DhcpState, SecurityCapability},
    packet::XppRawPacket,
};
use binrw::{BinRead, BinResult, Error};
use std::{
    io::{Cursor, Read, Seek},
    mem::take,
    net::Ipv4Addr,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, BinRead)]
#[brw(repr = u8)]
pub enum WpaAuthEncoding {
    Open = 0x00,
    WpaRsn = 0x10,
    WpaEnterprise = 0x20,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, BinRead)]
#[brw(repr = u8)]
pub enum EncodingType {
    Unspecified = 0x00,
    Open = 0x01,
    Wep64 = 0x02,
    Wep128 = 0x04,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, BinRead)]
#[brw(repr = u8)]
pub enum OperatingMode {
    AdHoc = 0x00,
    Infrastructure = 0x01,
}

#[allow(unused)]
#[derive(Debug, BinRead)]
#[br(import(raw_packet: XppRawPacket))]
pub struct ConnectToSsidRequest {
    #[br(calc = raw_packet)]
    raw_packet: XppRawPacket,
    num_tlvs: u8,
    #[br(count = num_tlvs as usize)]
    tlvs: Vec<ConnectToSsidReqTLV>,
}

macro_rules! get_tlv {
    (has $variant:ident) => {
        paste::paste! {
            pub fn [<has_ $variant:snake>](&self) -> bool {
                self.tlvs.iter().any(|tlv| matches!(tlv, ConnectToSsidReqTLV::$variant))
            }
        }
    };
    ($variant:ident, $typ:ty) => {
        paste::paste! {
            pub fn [<get_ $variant:snake>](&self) -> Option<&$typ> {
                self.tlvs.iter()
                    .find(|tlv| matches!(tlv, ConnectToSsidReqTLV::$variant {..}))
                    .map(|tlv| {
                        let ConnectToSsidReqTLV::$variant(val) = tlv else {
                            unreachable!()
                        };
                        val
                    })
            }
        }
    };
}

macro_rules! read_tlv {
    ($variant:ident, $length:expr, $length_pos:ident) => {{
        read_tlv!(@fixed_len $variant, $length, $length_pos, 0);
        return Ok(Self::$variant)
    }};
    ($variant:ident, $reader:ident, $endian:ident, $typ:ident, $length:expr, $length_pos:ident, $exp_length:expr) => {{
        use binrw::BinReaderExt as _;
        read_tlv!(@fixed_len $variant, $length, $length_pos, $exp_length);
        let value: $typ = $reader.read_type($endian)?;
        return Ok(Self::$variant(value))
    }};
    (str $variant:ident, $reader:ident, $endian:ident, $length:ident, $length_pos:ident, $exp_length_s:expr, $exp_length_e:expr) => {{
        read_tlv!(@variable_len $variant, $length, $length_pos, $exp_length_s, $exp_length_e);
        let mut value = [0u8; $exp_length_e as usize];
        $reader.read_exact(&mut value[..$length as usize])?;
        return Ok(Self::$variant(value))
    }};
    (buf $variant:ident, $reader: ident, $length:expr, $length_pos:ident, $exp_length:expr) => {{
        read_tlv!(@fixed_len $variant, $length, $length_pos, $exp_length);
        let mut value = [0u8; $exp_length];
        $reader.read_exact(&mut value[..$length as usize])?;
        return Ok(Self::$variant(value))
    }};
    (ip $variant:ident, $reader: ident, $length:expr, $length_pos:ident) => {{
        read_tlv!(@fixed_len $variant, $length, $length_pos, 4);
        let mut ip_addr_bytes = [0u8; 4];
        $reader.read_exact(&mut ip_addr_bytes)?;
        let ip_addr = std::net::Ipv4Addr::from_octets(ip_addr_bytes);
        return Ok(Self::$variant(ip_addr))
    }};
    (@fixed_len $variant:ident, $length:expr, $length_pos:ident, $exp_length:expr) => {
        if $length != $exp_length {
            return Err(binrw::Error::AssertFail { pos: $length_pos, message: format!("{} TLV must be {} bytes long", stringify!($variant), $exp_length) });
        }
    };
    (@variable_len $variant:ident, $length:expr, $length_pos:expr, $exp_length_s:expr, $exp_length_e:expr) => {
        if !($exp_length_s..=$exp_length_e).contains(&$length) {
            return Err(binrw::Error::AssertFail { pos: $length_pos, message: format!("{} TLV must be {} to {} bytes long", stringify!($variant), $exp_length_s, $exp_length_e) });
        }
    }
}

#[allow(unused)]
#[derive(Debug)]
pub enum ConnectToSsidReqTLV {
    SaveAndReboot,
    IpAddress(Ipv4Addr),
    ConnectionState(DhcpState),
    AdminPassword([u8; 16]),
    OperatingMode(OperatingMode),
    Channel(u8),
    Bssid([u8; 6]),
    Ssid([u8; 32]),
    WpaAuthEncoding(WpaAuthEncoding),
    InitialEncType(EncodingType),
    WepKeySlot0([u8; 5]),
    WepKeySlot1([u8; 5]),
    WepKeySlot2([u8; 5]),
    WepKeySlot3([u8; 5]),
    RadioChannel(u8),
    Wep128Key([u8; 13]),
    WpaPmk([u8; 32]),
    AuthenticationMode(SecurityCapability),
    WpaPassphrase([u8; 63]),
}

#[allow(dead_code)]
impl ConnectToSsidRequest {
    get_tlv!(has SaveAndReboot);
    get_tlv!(IpAddress, Ipv4Addr);
    get_tlv!(ConnectionState, DhcpState);
    get_tlv!(AdminPassword, [u8; 16]);
    get_tlv!(OperatingMode, OperatingMode);
    get_tlv!(Channel, u8);
    get_tlv!(Bssid, [u8; 6]);
    get_tlv!(Ssid, [u8; 32]);
    get_tlv!(WpaAuthEncoding, WpaAuthEncoding);
    get_tlv!(InitialEncType, EncodingType);
    get_tlv!(WepKeySlot0, [u8; 5]);
    get_tlv!(WepKeySlot1, [u8; 5]);
    get_tlv!(WepKeySlot2, [u8; 5]);
    get_tlv!(WepKeySlot3, [u8; 5]);
    get_tlv!(RadioChannel, u8);
    get_tlv!(Wep128Key, [u8; 13]);
    get_tlv!(WpaPmk, [u8; 32]);
    get_tlv!(AuthenticationMode, SecurityCapability);
    get_tlv!(WpaPassphrase, [u8; 63]);
}

impl BinRead for ConnectToSsidReqTLV {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: binrw::Endian,
        _args: Self::Args<'_>,
    ) -> BinResult<Self> {
        let tag = u8::read_options(reader, endian, ())?;
        let length_pos = reader.stream_position().unwrap();
        let length = u8::read_options(reader, endian, ())?;
        match tag {
            0x00 => read_tlv!(SaveAndReboot, length, length_pos),
            0x01 => read_tlv!(ip IpAddress, reader, length, length_pos),
            0x02 => read_tlv!(
                ConnectionState,
                reader,
                endian,
                DhcpState,
                length,
                length_pos,
                1
            ),
            0x03 => read_tlv!(str AdminPassword, reader, endian, length, length_pos, 0, 16),
            0x04 => read_tlv!(
                OperatingMode,
                reader,
                endian,
                OperatingMode,
                length,
                length_pos,
                1
            ),
            0x05 => read_tlv!(Channel, reader, endian, u8, length, length_pos, 1),
            0x06 => read_tlv!(buf Bssid, reader, length, length_pos, 6),
            0x07 => read_tlv!(str Ssid, reader, endian, length, length_pos, 1, 32),
            0x08 => read_tlv!(
                WpaAuthEncoding,
                reader,
                endian,
                WpaAuthEncoding,
                length,
                length_pos,
                1
            ),
            0x09 => read_tlv!(
                InitialEncType,
                reader,
                endian,
                EncodingType,
                length,
                length_pos,
                1
            ),
            0x0a => read_tlv!(buf WepKeySlot0, reader, length, length_pos, 5),
            0x0b => read_tlv!(buf WepKeySlot1, reader, length, length_pos, 5),
            0x0c => read_tlv!(buf WepKeySlot2, reader, length, length_pos, 5),
            0x0d => read_tlv!(buf WepKeySlot3, reader, length, length_pos, 5),
            0x0e => read_tlv!(RadioChannel, reader, endian, u8, length, length_pos, 1),
            0x0f => read_tlv!(buf Wep128Key, reader, length, length_pos, 13),
            0x10 => read_tlv!(buf WpaPmk, reader, length, length_pos, 32),
            0x11 => read_tlv!(
                AuthenticationMode,
                reader,
                endian,
                SecurityCapability,
                length,
                length_pos,
                1
            ),
            0x12 => read_tlv!(str WpaPassphrase, reader, endian, length, length_pos, 0, 63),
            _ => Err(Error::AssertFail {
                pos: length_pos - 1,
                message: format!("Unknown TLV tag: {tag}"),
            }),
        }
    }
}

impl XppRequest for ConnectToSsidRequest {
    type Response = super::ConnectToSsidResponse;

    fn from_raw_packet(mut raw_packet: XppRawPacket) -> Result<Self, std::io::Error> {
        let payload = take(&mut raw_packet.payload);
        let mut reader = Cursor::new(payload);
        Self::read_be_args(&mut reader, (raw_packet,))
            .map_err(|err| std::io::Error::other(err.to_string()))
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
