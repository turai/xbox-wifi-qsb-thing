use crate::xpp::EthernetHeader;
use binrw::{BinRead, BinResult, Error as BError};
use std::{
    io::{Read, Seek, SeekFrom},
    net::Ipv4Addr,
};

#[binrw::parser(reader, endian)]
pub fn parse_dhcp_message(i: u8) -> BinResult<(EthernetHeader, DhcpMessage)> {
    if i > 10 {
        return Err(BError::AssertFail {
            pos: reader.stream_position()?,
            message: "encapsulation is too deep".to_string(),
        });
    }
    let ethernet_header = EthernetHeader::read_be(reader)?;
    // fixme: there are eth encapsulations that change ethertype
    if ethernet_header.ethertype != 0x0800 {
        find_next_ethernet_header(reader)?;
        return parse_dhcp_message(reader, endian, (i + 1,));
    }
    let ver_ihl = u8::read_options(reader, endian, ())?;
    let ver = ver_ihl >> 4;
    let ihl = (ver_ihl & 0xf) as usize;
    if ver != 4 {
        return Err(BError::AssertFail {
            pos: reader.stream_position()?,
            message: "Expected IPv4".to_string(),
        });
    }
    if ihl < 5 {
        return Err(BError::AssertFail {
            pos: reader.stream_position()?,
            message: "Invalid IHL".to_string(),
        });
    }
    let mut header_rest = [0u8; 19];
    reader.read_exact(&mut header_rest)?;
    reader.seek(SeekFrom::Current(((ihl * 4) - 20) as i64))?;
    if header_rest[8] != 17 {
        find_next_ethernet_header(reader)?;
        return parse_dhcp_message(reader, endian, (i + 1,));
    }
    let udp_src_port = u16::read_be(reader)?;
    let udp_dst_port = u16::read_be(reader)?;
    reader.seek(SeekFrom::Current(4))?;
    if matches!((udp_src_port, udp_dst_port), (67, 68) | (68, 67)) {
        return DhcpMessage::read_options(reader, endian, ())
            .map(|dhcp_message| (ethernet_header, dhcp_message));
    }
    find_next_ethernet_header(reader)?;
    parse_dhcp_message(reader, endian, (i + 1,))
}

fn find_next_ethernet_header<R: Read + Seek>(reader: &mut R) -> Result<EthernetHeader, BError> {
    let mut ethernet_header;
    loop {
        ethernet_header = EthernetHeader::read_be(reader)?;
        if ethernet_header.ethertype == 0x0800 {
            break;
        }
        reader.seek_relative(-(size_of::<EthernetHeader>() as i64 - 1))?;
    }
    reader
        .seek_relative(-(size_of::<EthernetHeader>() as i64))
        .map(|_| ethernet_header)
        .map_err(|err| err.into())
}

#[allow(unused)]
#[derive(Debug, PartialEq, Eq, BinRead)]
#[br(big)]
pub struct DhcpMessage {
    pub op: u8,
    pub htype: u8,
    pub hlen: u8,
    pub hops: u8,
    pub xid: u32,
    pub secs: u16,
    pub flags: u16,
    #[br(parse_with = brw_read_ipv4)]
    pub ci_addr: Ipv4Addr,
    #[br(parse_with = brw_read_ipv4)]
    pub yi_addr: Ipv4Addr,
    #[br(parse_with = brw_read_ipv4)]
    pub si_addr: Ipv4Addr,
    #[br(parse_with = brw_read_ipv4)]
    pub gi_addr: Ipv4Addr,
    pub ch_addr: [u8; 16],
    pub s_name: [u8; 64],
    pub file: [u8; 128],
    #[br(magic = b"\x63\x82\x53\x63")]
    #[br(parse_with = brw_read_dhcp_options)]
    pub options: Vec<DhcpOption>,
}

#[binrw::parser(reader, endian)]
fn brw_read_ipv4() -> BinResult<Ipv4Addr> {
    Ok(Ipv4Addr::from_bits(u32::read_options(reader, endian, ())?))
}

#[binrw::parser(reader, endian)]
fn brw_read_dhcp_options() -> BinResult<Vec<DhcpOption>> {
    let mut dhcp_options = vec![];
    loop {
        let code = u8::read_options(reader, endian, ())?;
        if code == 0 {
            continue;
        }
        if code == 255 {
            break;
        }
        let len = u8::read_options(reader, endian, ())?;
        match code {
            50 if len == 4 => {
                let requested_ip_addr = u32::read_options(reader, endian, ())?;
                dhcp_options.push(DhcpOption::RequestedIpAddress(Ipv4Addr::from_bits(
                    requested_ip_addr,
                )));
            }
            51 if len == 4 => {
                let lease_time = u32::read_options(reader, endian, ())?;
                dhcp_options.push(DhcpOption::LeaseTime(lease_time));
            }
            53 if len == 1 => {
                let msg_type = DhcpMsgType::read_options(reader, endian, ())?;
                dhcp_options.push(DhcpOption::MsgType(msg_type));
            }
            54 if len == 4 => {
                let server_identifier = u32::read_options(reader, endian, ())?;
                dhcp_options.push(DhcpOption::ServerIdentifier(Ipv4Addr::from_bits(
                    server_identifier,
                )))
            }
            _ => {
                reader.seek_relative(len as i64)?;
            }
        }
    }
    Ok(dhcp_options)
}

impl DhcpMessage {
    pub fn is_interesting(&self) -> bool {
        self.options.iter().any(|option| {
            matches!(
                option,
                DhcpOption::MsgType(DhcpMsgType::Request | DhcpMsgType::Ack)
            )
        })
    }

    pub fn is_ack(&self) -> bool {
        self.options
            .iter()
            .any(|option| matches!(option, DhcpOption::MsgType(DhcpMsgType::Ack)))
    }

    // pub fn server_identifier(&self) -> Option<Ipv4Addr> {
    //     self.options.iter().find_map(|option| {
    //         let DhcpOption::ServerIdentifier(ip) = option else {
    //             return None;
    //         };
    //         Some(*ip)
    //     })
    // }

    pub fn requested_ip_addr(&self) -> Option<Ipv4Addr> {
        self.options.iter().find_map(|option| {
            let DhcpOption::RequestedIpAddress(ip) = option else {
                return None;
            };
            Some(*ip)
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DhcpOption {
    MsgType(DhcpMsgType),
    LeaseTime(u32),
    ServerIdentifier(Ipv4Addr),
    RequestedIpAddress(Ipv4Addr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, BinRead)]
#[br(repr = u8)]
pub enum DhcpMsgType {
    Discover = 1,
    Offer = 2,
    Request = 3,
    Decline = 4,
    Ack = 5,
    Nak = 6,
    Release = 7,
    Inform = 8,
}
