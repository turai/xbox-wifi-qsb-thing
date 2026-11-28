use crate::{
    state::AdapterStatus,
    xpp::{
        XppPacketType,
        adapter_info::AdapterInfoRequestTlv,
        bw_util::{
            brw_tlv_write_bitflag, brw_tlv_write_bool, brw_tlv_write_byte, brw_tlv_write_bytes,
            brw_tlv_write_ipv4_addr, brw_tlv_write_t,
        },
        handshake::LinkState,
        packet::XppResponse,
    },
};
use binrw::{BinResult, BinWrite};
use std::{
    io::{Seek, Write},
    net::Ipv4Addr,
};

#[derive(Debug, PartialEq, BinWrite)]
#[bw(big)]
pub struct AdapterInfoResponse {
    #[bw(magic = b"\x00")]
    num_tlvs: u8,
    #[bw(align_after = 4)]
    requested_tlvs: Vec<AdapterInfoRequestTlv>,
}

impl AdapterInfoResponse {
    pub fn new(
        request: &mut super::AdapterInfoRequest,
        adapter_status: &AdapterStatus,
        xpp_if_mac: &[u8; 6],
    ) -> Self {
        let mut this = Self {
            num_tlvs: 0,
            requested_tlvs: Vec::with_capacity(request.requested_tlvs.len()),
        };
        for mut requested in request.requested_tlvs.drain(..) {
            match &mut requested {
                AdapterInfoRequestTlv::IpAddress(addr) => {
                    *addr = Ipv4Addr::from_octets(adapter_status.current_ip);
                }
                AdapterInfoRequestTlv::ConnectionState(state) => {
                    *state = adapter_status.dhcp_state;
                }
                AdapterInfoRequestTlv::AdminPassword(password) => {
                    password[..5].copy_from_slice(b"admin");
                }
                AdapterInfoRequestTlv::NetworkMode(network_mode) => {
                    *network_mode = adapter_status.link_state == LinkState::Infrastructure;
                }
                AdapterInfoRequestTlv::RadioChannel(channel) => {
                    *channel = adapter_status.channel;
                }
                AdapterInfoRequestTlv::Bssid(bssid) => {
                    *bssid = adapter_status.bssid.unwrap_or_default();
                }
                AdapterInfoRequestTlv::Ssid(ssid) => {
                    let len = adapter_status.ssid.len().min(32);
                    ssid[..len].copy_from_slice(&adapter_status.ssid.as_bytes()[..len]);
                }
                AdapterInfoRequestTlv::AuthType(auth_type) => {
                    *auth_type = adapter_status.auth_type;
                }
                AdapterInfoRequestTlv::EncTypeEcho(enc_type) => {
                    *enc_type = adapter_status.auth_cipher;
                }
                AdapterInfoRequestTlv::CurrentChannel(channel) => {
                    *channel = adapter_status.adhoc_channel;
                }
                AdapterInfoRequestTlv::RadioState(radio_state) => {
                    *radio_state = adapter_status.radio_state;
                }
                AdapterInfoRequestTlv::AdapterMac(mac) => {
                    mac.copy_from_slice(xpp_if_mac);
                }
                AdapterInfoRequestTlv::RegulatoryDomain(regulatory_domain) => {
                    *regulatory_domain = adapter_status.regulatory_domain;
                }
                AdapterInfoRequestTlv::NetResetParam(reconnect_mode) => {
                    *reconnect_mode = adapter_status.reconnect_mode;
                }
                AdapterInfoRequestTlv::Channel(channel) => {
                    *channel = adapter_status.channel;
                }
                AdapterInfoRequestTlv::TxRateCode(tx_rate_code) => {
                    *tx_rate_code = adapter_status.tx_rate_code;
                }
                // Let the request fail for these
                AdapterInfoRequestTlv::WepKeySlot0(_)
                | AdapterInfoRequestTlv::WepKeySlot1(_)
                | AdapterInfoRequestTlv::WepKeySlot2(_)
                | AdapterInfoRequestTlv::WepKeySlot3(_)
                | AdapterInfoRequestTlv::Wep128Key(_)
                | AdapterInfoRequestTlv::WpaPmk(_)
                | AdapterInfoRequestTlv::EepromBlock0(_)
                | AdapterInfoRequestTlv::EepromBlock1(_)
                | AdapterInfoRequestTlv::EepromBlock2(_)
                | AdapterInfoRequestTlv::EepromBlock3(_) => continue,
            }
            this.num_tlvs += 1;
            this.requested_tlvs.push(requested);
        }
        this
    }
}

impl XppResponse for AdapterInfoResponse {
    type Request = super::AdapterInfoRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::AdapterInfoRsp
    }

    fn len(&self) -> usize {
        let payload_len = self
            .requested_tlvs
            .iter()
            .map(AdapterInfoRequestTlv::len)
            .sum::<usize>();
        ((2 + payload_len) + 3) & !3
    }
}

impl AdapterInfoRequestTlv {
    fn len(&self) -> usize {
        2 + match self {
            Self::IpAddress(_) => 4,
            Self::ConnectionState(_) => 1,
            Self::AdminPassword(value) => value.len(),
            Self::NetworkMode(_) => 1,
            Self::RadioChannel(_) => 1,
            Self::Bssid(_) => 6,
            Self::Ssid(value) => value.len(),
            Self::AuthType(_) => 1,
            Self::EncTypeEcho(_) => 1,
            Self::CurrentChannel(_) => 1,
            Self::RadioState(_) => 1,
            Self::AdapterMac(_) => 6,
            Self::RegulatoryDomain(_) => 1,
            Self::NetResetParam(_) => 1,
            Self::Channel(_) => 1,
            Self::TxRateCode(_) => 1,
            _ => unreachable!(),
        }
    }
}

impl BinWrite for AdapterInfoRequestTlv {
    type Args<'a> = ();

    fn write_options<W: Write + Seek>(
        &self,
        writer: &mut W,
        endian: binrw::Endian,
        _args: Self::Args<'_>,
    ) -> BinResult<()> {
        match self {
            Self::IpAddress(address) => brw_tlv_write_ipv4_addr(writer, endian, 0x01, address),
            Self::ConnectionState(state) => brw_tlv_write_t(writer, endian, 0x02, state),
            Self::AdminPassword(password) => brw_tlv_write_bytes(writer, endian, 0x03, password),
            Self::NetworkMode(flag) => brw_tlv_write_bool(writer, endian, 0x04, flag),
            Self::RadioChannel(channel) => brw_tlv_write_byte(writer, endian, 0x05, channel),
            Self::Bssid(bssid) => brw_tlv_write_bytes(writer, endian, 0x06, bssid),
            Self::Ssid(ssid) => brw_tlv_write_bytes(writer, endian, 0x07, ssid), // TODO brw_tlv_write_bytestr
            Self::AuthType(auth_type) => brw_tlv_write_bitflag(writer, endian, 0x08, auth_type),
            Self::EncTypeEcho(enc_type) => brw_tlv_write_bitflag(writer, endian, 0x09, enc_type),
            Self::CurrentChannel(channel) => brw_tlv_write_t(writer, endian, 0x0e, channel),
            Self::RadioState(state) => brw_tlv_write_t(writer, endian, 0x11, state),
            Self::AdapterMac(mac) => brw_tlv_write_bytes(writer, endian, 0x81, mac),
            Self::RegulatoryDomain(reg) => brw_tlv_write_t(writer, endian, 0x82, reg),
            Self::NetResetParam(param) => brw_tlv_write_t(writer, endian, 0x83, param),
            Self::Channel(channel) => brw_tlv_write_byte(writer, endian, 0x84, channel),
            Self::TxRateCode(rate) => brw_tlv_write_t(writer, endian, 0x85, rate),
            _ => unreachable!(),
        }
    }
}
