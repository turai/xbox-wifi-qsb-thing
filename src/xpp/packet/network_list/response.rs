use crate::{
    util::string_to_macaddr,
    xpp::{
        XppPacketType,
        bacon::TxRateCode,
        bw_util::{brw_write_bitflags, brw_write_bool},
        handshake::{Cipher, SecurityCapability},
        packet::XppResponse,
    },
};
use binrw::BinWrite;
use ubus::UbusIwInfoScanResult;

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct NetworkListResponse {
    num_networks: u8,
    #[bw(align_after = 4)]
    networks: Vec<Network>,
}

#[derive(Debug, Clone, Copy, BinWrite)]
#[bw(repr = u8)]
pub enum PhyMode {
    A = 0x00,
    B = 0x01,
    G = 0x02,
}

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct Network {
    bssid: [u8; 6],
    #[bw(write_with = brw_write_bool)]
    has_authentication: bool,
    ssid_length: u8,
    ssid: [u8; 32],
    phy_mode: PhyMode,
    channel: u8,
    #[bw(write_with = brw_write_bitflags)]
    security_capabilities: SecurityCapability,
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
                let (sec_caps, ciphers, has_authentication) = if network.encryption.enabled {
                    if network
                        .encryption
                        .wpa
                        .as_ref()
                        .is_some_and(|wpa| !wpa.is_empty())
                    {
                        let (security_capabilities, cipher_capabilities) =
                            Self::wpa_security_bits(network);
                        (security_capabilities, cipher_capabilities, true)
                    } else if network.encryption.ciphers.as_ref().is_some_and(|ciphers| {
                        ciphers
                            .iter()
                            .any(|cipher| cipher == "wep-40" || cipher == "wep-104")
                    }) {
                        let wep_cipher = network
                            .encryption
                            .ciphers
                            .as_ref()
                            .map(|ciphers| {
                                if ciphers.iter().any(|c| c == "wep-104") {
                                    Cipher::WEP_128
                                } else {
                                    Cipher::WEP_64
                                }
                            })
                            .unwrap_or(Cipher::WEP_64);
                        (SecurityCapability::empty(), wep_cipher, true)
                    } else {
                        (SecurityCapability::empty(), Cipher::NONE, false)
                    }
                } else {
                    (SecurityCapability::empty(), Cipher::NONE, false)
                };
                let mut ssid_ = [0u8; 32];
                let (ssid, ssid_length) = network
                    .ssid
                    .as_ref()
                    .map(|ssid| (ssid, ssid.len()))
                    .filter(|(ssid, len)| (1..=32).contains(len) && !ssid.starts_with('\0'))?;
                ssid_[..ssid_length].copy_from_slice(&ssid.as_bytes()[..ssid_length]);
                Some(Network {
                    bssid: string_to_macaddr(&network.bssid),
                    has_authentication,
                    ssid_length: ssid_length as u8,
                    ssid: ssid_,
                    phy_mode: PhyMode::G, // Default to G, not visible anyway
                    channel: network.channel as u8,
                    security_capabilities: sec_caps,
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

    fn wpa_security_bits(network: &UbusIwInfoScanResult) -> (SecurityCapability, Cipher) {
        let mut security_caps = SecurityCapability::WPA1_RSN_CAPABLE;
        let mut cipher_caps = Cipher::empty();
        if let Some(ciphers) = &network.encryption.ciphers {
            for cipher in ciphers {
                match cipher.as_str() {
                    "tkip" => {
                        security_caps |= SecurityCapability::WPA_TKIP;
                        cipher_caps |= Cipher::WPA2_TKIP;
                    }
                    "ccmp" | "ccmp-256" | "gcmp-256" | "aes-ocb" => {
                        security_caps |= SecurityCapability::WPA_CCMP_AES;
                        cipher_caps |= Cipher::WPA_CCMP_AES | Cipher::WPA2_CCMP_AES;
                    }
                    _ => {}
                }
            }
        }
        (security_caps, cipher_caps)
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
