use crate::{
    state::AdapterStatus,
    xpp::{XppPacketType, handshake::AuthStatus, packet::XppResponse},
};
use binrw::BinWrite;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, BinWrite)]
#[bw(repr = u8)]
pub enum TxRateCode {
    #[default]
    None = 0x00,
    Mbps1 = 0x02,
    Mbps2 = 0x04,
    Mbps5_5 = 0x0B,
    Mbps11 = 0x16,
    Mbps6 = 0x0C,
    Mbps9 = 0x12,
    Mbps12 = 0x18,
    Mbps18 = 0x24,
    Mbps24 = 0x30,
    Mbps36 = 0x48,
    Mbps48 = 0x60,
    Mbps54 = 0x6C,
}

impl TxRateCode {
    pub fn from_tx_rate(rate: u32) -> Self {
        let rate = (rate / 500).min(0x6c) as u8;
        [
            Self::Mbps54,
            Self::Mbps48,
            Self::Mbps36,
            Self::Mbps24,
            Self::Mbps18,
            Self::Mbps12,
            Self::Mbps11,
            Self::Mbps9,
            Self::Mbps6,
            Self::Mbps5_5,
            Self::Mbps2,
            Self::Mbps1,
        ]
        .into_iter()
        .find(|code| *code as u8 <= rate)
        .unwrap_or(Self::Mbps1)
    }
}

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct BeaconResponse {
    auth_status: AuthStatus,
    smoothed_rssi: i8,
    #[bw(pad_after = 1)]
    tx_rate_code: TxRateCode,
}

impl BeaconResponse {
    pub fn new(adapter_status: &AdapterStatus) -> Self {
        Self {
            auth_status: adapter_status.auth_status,
            smoothed_rssi: adapter_status.avg_rssi,
            tx_rate_code: adapter_status.tx_rate_code,
        }
    }
}

impl XppResponse for BeaconResponse {
    type Request = super::BeaconRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::BeaconRsp
    }

    fn len(&self) -> usize {
        4
    }
}
