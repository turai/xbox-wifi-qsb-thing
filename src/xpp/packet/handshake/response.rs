use crate::{
    state::{AdapterStatus, Secrets},
    xpp::{
        XppPacketType,
        bw_util::{brw_write_bitflags, brw_write_bool},
        packet::XppResponse,
    },
};
use binrw::{BinRead, BinWrite, prelude::BinResult};
use bitflags::bitflags;
use hmac::{Hmac, KeyInit as _, Mac as _};
use sha1::Sha1;
use std::io::prelude::{Read, Seek};

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SecurityCapability: u8 {
        const WPA_TKIP = 0x02;
        const WPA_CCMP_AES = 0x04;
        const WPA1_RSN_CAPABLE = 0x10;
        const WPA2_ENTERPRISE_CAPABLE = 0x20;
    }
}

impl BinRead for SecurityCapability {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: binrw::Endian,
        args: Self::Args<'_>,
    ) -> BinResult<Self> {
        let bits = u8::read_options(reader, endian, args)?;
        Ok(SecurityCapability::from_bits_retain(bits))
    }
}

bitflags! {
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct Cipher: u8 {
        const NONE = 0x01;
        const WEP_64 = 0x02;
        const WEP_128 = 0x04;
        const WPA_CCMP_AES = 0x08;
        const WPA2_TKIP = 0x10;
        const WPA2_CCMP_AES = 0x20;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ChannelAllowList: u32 {
        const CHANNEL_1 = 1 << 1;
        const CHANNEL_2 = 1 << 2;
        const CHANNEL_3 = 1 << 3;
        const CHANNEL_4 = 1 << 4;
        const CHANNEL_5 = 1 << 5;
        const CHANNEL_6 = 1 << 6;
        const CHANNEL_7 = 1 << 7;
        const CHANNEL_8 = 1 << 8;
        const CHANNEL_9 = 1 << 9;
        const CHANNEL_10 = 1 << 10;
        const CHANNEL_11 = 1 << 11;
        const CHANNEL_12 = 1 << 12;
        const CHANNEL_13 = 1 << 13;
        const CHANNEL_14 = 1 << 14;
    }
}

bitflags! {
    #[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
    pub struct RadioModeCapability: u8 {
        const CAP_802_11_B = 0x01;
        const CAP_802_11_A = 0x02;
        const CAP_802_11_G = 0x04;
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, BinRead, BinWrite)]
#[brw(repr = u8)]
pub enum DhcpState {
    #[default]
    NoDhcp = 0x00,
    HaveDhcp = 0x01,
    Manual = 0x02,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, BinWrite)]
#[bw(repr = u8)]
pub enum AuthStatus {
    Authenticated = 0x00, // <- hs rsp maybe invalid
    Associating = 0x01,   // this too
    OpenOrIdle = 0x02,
    WepAssocInProgress = 0x03,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, BinWrite)]
#[bw(repr = u8)]
pub enum AuthAlgorithm {
    Open = 0x00,
    SharedKey = 0x01,
    WpaEap = 0x02,
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct OpMode: u8 {
        const WPA_TKIP = 0x02;
        const WPA_CCMP_AES = 0x04;
        const WPA1_RSN_CAPABLE = 0x10;
        const WPA2_ENTERPRISE_CAPABLE = 0x20;
    }
}

impl BinRead for OpMode {
    type Args<'a> = ();

    fn read_options<R: Read + Seek>(
        reader: &mut R,
        endian: binrw::Endian,
        args: Self::Args<'_>,
    ) -> BinResult<Self> {
        u8::read_options(reader, endian, args).map(Self::from_bits_retain)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, BinRead, BinWrite)]
#[brw(repr = u8)]
pub enum LinkState {
    Unknown = 0x00, // connect to ssid sends this
    NoLink = 0x01,
    Infrastructure = 0x02,
    AdHoc = 0x04,
}

#[derive(Debug, PartialEq, Eq, BinWrite)]
#[bw(big)]
pub struct HandshakeResponse {
    hmac: [u8; 20],
    compat_string: [u8; 84],
    adapter_name: [u8; 32],
    firmware_version: [u8; 32],
    bssid: [u8; 6],
    #[bw(write_with = brw_write_bitflags)]
    security_capability: SecurityCapability,
    #[bw(write_with = brw_write_bitflags)]
    cipher_capability: Cipher,
    #[bw(write_with = brw_write_bitflags)]
    channel_allow_list: ChannelAllowList,
    channel_allow_list_extended: [u8; 28],
    #[bw(write_with = brw_write_bitflags)]
    radio_mode_capability: RadioModeCapability,
    dhcp_state: DhcpState,
    current_ip: [u8; 4],
    #[bw(write_with = brw_write_bool)]
    radio_active: bool,
    auth_status: AuthStatus,
    #[bw(write_with = brw_write_bool)]
    radio_active_flag: bool,
    current_channel: u8,
    auth_algorithm: AuthAlgorithm,
    ssid_length: u8,
    ssid: [u8; 32],
    #[bw(write_with = brw_write_bitflags)]
    opmode_mask: OpMode,
    #[bw(pad_after = 2)]
    link_state: LinkState,
}

impl HandshakeResponse {
    pub fn new(
        adapter_mac: &[u8],
        secrets: &Secrets,
        adapter_status: &AdapterStatus,
        request: &super::HandshakeRequest,
    ) -> Self {
        let mut hmac = Hmac::<Sha1>::new_from_slice(&secrets.hmac_key).unwrap();
        hmac.update(&request.challenge);
        hmac.update(adapter_mac);
        hmac.update(&secrets.hmac_salt);
        let mac = hmac.finalize();
        let mac_bytes = mac.into_bytes().into();
        Self {
            hmac: mac_bytes,
            compat_string: secrets.copyright,
            adapter_name: adapter_status.os_name,
            firmware_version: adapter_status.sw_name,
            bssid: adapter_status.bssid.unwrap_or_default(),
            security_capability: adapter_status.security_capability,
            cipher_capability: adapter_status.cipher_capability,
            channel_allow_list: adapter_status.allowed_channels,
            channel_allow_list_extended: [0u8; 28],
            radio_mode_capability: adapter_status.radio_mode_capability,
            dhcp_state: adapter_status.dhcp_state,
            current_ip: adapter_status.current_ip,
            radio_active: adapter_status.radio_active,
            auth_status: adapter_status.auth_status,
            radio_active_flag: adapter_status.radio_active,
            current_channel: adapter_status.channel,
            auth_algorithm: adapter_status.auth_algorithm,
            ssid_length: adapter_status.ssid.len().min(32) as u8,
            ssid: {
                let mut buf = [0u8; 32];
                let chars = adapter_status.ssid.as_bytes();
                let len = adapter_status.ssid.len().min(32);
                buf[..len].copy_from_slice(&chars[..len]);
                buf
            },
            opmode_mask: adapter_status.opmode_mask,
            link_state: adapter_status.link_state,
        }
    }
}

impl XppResponse for HandshakeResponse {
    type Request = super::HandshakeRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::HandshakeRsp
    }

    fn len(&self) -> usize {
        256
    }
}
