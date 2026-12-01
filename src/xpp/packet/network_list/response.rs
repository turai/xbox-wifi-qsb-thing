use crate::{
    util::string_to_macaddr,
    xpp::{
        XppPacketType,
        bacon::TxRateCode,
        bw_util::{brw_write_bitflags, brw_write_bool},
        handshake::Cipher,
        packet::XppResponse,
    },
};
use binrw::BinWrite;
use bitflags::bitflags;
use ubus::UbusIwInfoScanResult;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[allow(dead_code)]
    pub struct NetworkSecurity: u8 {
        const OPEN = 0x02;
        const PRIVACY = 0x04;
        const WPA = 0x10;
        const WPA2 = 0x20;
    }
}

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct NetworkListResponse {
    num_networks: u8,
    #[bw(align_after = 4)]
    networks: Vec<Network>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, BinWrite)]
#[bw(repr = u8)]
pub enum PhyMode {
    B = 0x00,
    A = 0x01,
    G = 0x02,
}

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct Network {
    bssid: [u8; 6],
    #[bw(write_with = brw_write_bool)]
    is_infrastructure: bool,
    ssid_length: u8,
    ssid: [u8; 32],
    phy_mode: PhyMode,
    channel: u8,
    #[bw(write_with = brw_write_bitflags)]
    security_status: NetworkSecurity,
    #[bw(write_with = brw_write_bitflags)]
    cipher_capabilities: Cipher,
    signal: u8,
    #[bw(pad_after = 8)]
    supported_rates: [TxRateCode; 8],
}

impl NetworkListResponse {
    pub fn new(networks: &[UbusIwInfoScanResult]) -> Self {
        let mut networks: Vec<Network> = networks
            .iter()
            .take(16)
            .filter_map(|network| {
                let (sec_caps, ciphers) = if network.encryption.enabled {
                    if network
                        .encryption
                        .wpa
                        .as_ref()
                        .is_some_and(|wpa| !wpa.is_empty())
                    {
                        Self::wpa_security_bits(network)
                    } else {
                        Self::wep_security_bits(network)
                    }
                } else {
                    (NetworkSecurity::OPEN, Cipher::NONE)
                };
                let is_infrastructure = network.mode == "Master";
                let mut ssid_ = [0u8; 32];
                let (ssid, ssid_length) = network
                    .ssid
                    .as_ref()
                    .map(|ssid| (ssid, ssid.len()))
                    .filter(|(ssid, len)| (1..=32).contains(len) && !ssid.starts_with('\0'))?;
                ssid_[..ssid_length].copy_from_slice(&ssid.as_bytes()[..ssid_length]);
                Some(Network {
                    bssid: string_to_macaddr(&network.bssid),
                    is_infrastructure,
                    ssid_length: ssid_length as u8,
                    ssid: ssid_,
                    phy_mode: Self::phy_mode(network),
                    channel: network.channel as u8,
                    security_status: sec_caps,
                    cipher_capabilities: ciphers,
                    signal: if network.quality_max > 0 {
                        ((network.quality * 255 / network.quality_max).min(255)) as u8
                    } else {
                        0
                    },
                    supported_rates: [
                        TxRateCode::Mbps9,
                        TxRateCode::Mbps11,
                        TxRateCode::Mbps12,
                        TxRateCode::Mbps18,
                        TxRateCode::Mbps24,
                        TxRateCode::Mbps36,
                        TxRateCode::Mbps48,
                        TxRateCode::Mbps54,
                    ],
                })
            })
            .collect();
        networks.sort_by_key(|network| network.signal);
        networks.reverse();
        Self {
            num_networks: networks.len() as u8,
            networks,
        }
    }

    fn phy_mode(network: &UbusIwInfoScanResult) -> PhyMode {
        if (2412u32..=2484).contains(&network.mhz) {
            PhyMode::G
        } else if (5160u32..=7125).contains(&network.mhz) {
            PhyMode::A
        } else {
            PhyMode::B
        }
    }

    fn wep_security_bits(network: &UbusIwInfoScanResult) -> (NetworkSecurity, Cipher) {
        let has_cipher = |needle: &str| {
            network
                .encryption
                .wep
                .iter()
                .chain(network.encryption.ciphers.iter())
                .flatten()
                .any(|c| c == needle)
        };
        let wep_128 = has_cipher("wep-104");
        let wep_64 = has_cipher("wep-40");
        match (wep_128, wep_64) {
            (true, _) => (NetworkSecurity::PRIVACY, Cipher::WEP_128),
            (false, true) => (NetworkSecurity::PRIVACY, Cipher::WEP_64),
            (false, false) => (NetworkSecurity::empty(), Cipher::NONE),
        }
    }

    fn wpa_security_bits(network: &UbusIwInfoScanResult) -> (NetworkSecurity, Cipher) {
        let mut cipher_caps = Cipher::empty();
        if let Some(ciphers) = &network.encryption.ciphers {
            for cipher in ciphers {
                match cipher.as_str() {
                    "tkip" => cipher_caps |= Cipher::WPA2_TKIP,
                    "ccmp" | "ccmp-256" | "gcmp-256" | "aes-ocb" => {
                        cipher_caps |= Cipher::WPA_CCMP_AES | Cipher::WPA2_CCMP_AES;
                    }
                    _ => {}
                }
            }
        }
        (NetworkSecurity::WPA, cipher_caps)
    }
}

impl XppResponse for NetworkListResponse {
    type Request = super::NetworkListRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::NetworkListRsp
    }

    fn len(&self) -> usize {
        (1 + self.networks.len() * 61 + 3) & !3
    }
}
