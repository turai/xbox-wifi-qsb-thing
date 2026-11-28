use binrw::{BinRead, BinWrite};
use internet_checksum::checksum;
use std::io::{Cursor, Error};

pub mod adapter_info;
pub mod bacon;
pub mod connect_to_ssid;
pub mod handshake;
pub mod network_list;

pub mod ext_factory_reset;
pub mod ext_fwupgrade_chunk;
pub mod ext_fwupgrade_commit;
pub mod ext_fwupgrade_start;
pub mod ext_reboot;
pub mod ext_settings;
pub mod ext_settings_update;

#[derive(Debug, Clone, Copy, BinRead, BinWrite)]
#[brw(big)]
pub struct EthernetHeader {
    pub destination: [u8; 6],
    pub source: [u8; 6],
    pub ethertype: u16,
}

#[derive(Debug, Clone, Copy, BinRead, BinWrite)]
#[brw(big)]
pub struct XppHeader {
    #[brw(magic = b"XBOX")]
    pub version: u8,
    pub subversion: u8,
    pub body_size: u8,
    pub packet_type: XppPacketType,
    pub xid: u16,
    pub checksum: u16,
}

#[derive(Debug, Clone, Copy, BinRead, BinWrite)]
#[brw(repr = u8)]
pub enum XppPacketType {
    Echo = 0x00,
    HandshakeReq = 0x01,
    HandshakeRsp = 0x02,
    NetworkListReq = 0x03,
    NetworkListRsp = 0x04,
    AdapterInfoReq = 0x05,
    AdapterInfoRsp = 0x06,
    ConnectToSsidReq = 0x07,
    ConnectToSsidRsp = 0x08,
    BeaconReq = 0x09,
    BeaconRsp = 0x0a,
    Unknown1 = 0x0b,
    Unknown2 = 0x0c,
    Unknown3 = 0x0f,
    WpaAssociateExchange = 0x11,

    ExtFWUpgradeStartReq = 0xfe,
    ExtFWUpgradeStartRsp = 0xfd,
    ExtFWUpgradeChunkReq = 0xfc,
    ExtFWUpgradeChunkRsp = 0xfb,
    ExtFWUpgradeCommitReq = 0xfa,
    ExtFWUpgradeCommitRsp = 0xf9,
    ExtRebootReq = 0xf8,
    ExtRebootRsp = 0xf7,
    ExtResetReq = 0xf6,
    ExtResetRsp = 0xf5,
    ExtSettingsReq = 0xf4,
    ExtSettingsRsp = 0xf3,
    ExtUpdateSettingsReq = 0xf2,
    ExtUpdateSettingsRsp = 0xf1,
}

#[derive(Debug, Clone, BinRead, BinWrite)]
#[brw(big)]
pub struct XppRawPacket {
    pub eth_header: EthernetHeader,
    #[brw(assert(eth_header.ethertype == 0x886f))]
    pub header: XppHeader,
    #[br(count = (header.body_size as usize * 4).saturating_sub(12), assert(header.body_size >= 3))]
    pub payload: Vec<u8>,
}

impl XppRawPacket {
    pub fn into_packet(self) -> Result<XppReqPacket, Error> {
        match self.header.packet_type {
            XppPacketType::HandshakeReq => {
                handshake::HandshakeRequest::from_raw_packet(self).map(XppReqPacket::Handshake)
            }
            XppPacketType::BeaconReq => {
                bacon::BeaconRequest::from_raw_packet(self).map(XppReqPacket::Bacon)
            }
            XppPacketType::NetworkListReq => {
                network_list::NetworkListRequest::from_raw_packet(self)
                    .map(XppReqPacket::NetworkList)
            }
            XppPacketType::ConnectToSsidReq => {
                connect_to_ssid::ConnectToSsidRequest::from_raw_packet(self)
                    .map(XppReqPacket::ConnectToSsid)
            }
            XppPacketType::AdapterInfoReq => {
                adapter_info::AdapterInfoRequest::from_raw_packet(self)
                    .map(XppReqPacket::AdapterInfo)
            }
            XppPacketType::ExtFWUpgradeStartReq => {
                ext_fwupgrade_start::FWUpgradeStartRequest::from_raw_packet(self)
                    .map(XppReqPacket::ExtFWUpgradeStartReq)
            }
            XppPacketType::ExtFWUpgradeChunkReq => {
                ext_fwupgrade_chunk::FWUpgradeChunkRequest::from_raw_packet(self)
                    .map(XppReqPacket::ExtFWUpgradeChunkReq)
            }
            XppPacketType::ExtFWUpgradeCommitReq => {
                ext_fwupgrade_commit::FWUpgradeCommitRequest::from_raw_packet(self)
                    .map(XppReqPacket::ExtFWUpgradeCommitReq)
            }
            XppPacketType::ExtResetReq => {
                ext_factory_reset::FactoryResetRequest::from_raw_packet(self)
                    .map(XppReqPacket::ExtResetReq)
            }
            XppPacketType::ExtRebootReq => {
                ext_reboot::RebootRequest::from_raw_packet(self).map(XppReqPacket::ExtRebootReq)
            }
            XppPacketType::ExtSettingsReq => ext_settings::SettingsRequest::from_raw_packet(self)
                .map(XppReqPacket::ExtSettingsReq),
            XppPacketType::ExtUpdateSettingsReq => {
                ext_settings_update::SettingsUpdateRequest::from_raw_packet(self)
                    .map(XppReqPacket::ExtUpdateSettingsReq)
            }
            _ => Err(Error::other("Unhandled opcode")),
        }
    }

    pub fn into_bytes_with_checksum(self) -> Vec<u8> {
        let mut out_buf = Vec::with_capacity(512);
        let mut out_buf_writer = Cursor::new(&mut out_buf);
        self.write_be(&mut out_buf_writer).unwrap();
        let checksum = checksum(&out_buf[14..]);
        out_buf[24..=25].copy_from_slice(&checksum);
        out_buf
    }
}

#[derive(Debug)]
pub enum XppReqPacket {
    Handshake(handshake::HandshakeRequest),
    Bacon(bacon::BeaconRequest),
    NetworkList(network_list::NetworkListRequest),
    ConnectToSsid(connect_to_ssid::ConnectToSsidRequest),
    AdapterInfo(adapter_info::AdapterInfoRequest),

    ExtFWUpgradeStartReq(ext_fwupgrade_start::FWUpgradeStartRequest),
    ExtFWUpgradeChunkReq(ext_fwupgrade_chunk::FWUpgradeChunkRequest),
    ExtFWUpgradeCommitReq(ext_fwupgrade_commit::FWUpgradeCommitRequest),
    ExtResetReq(ext_factory_reset::FactoryResetRequest),
    ExtRebootReq(ext_reboot::RebootRequest),
    ExtSettingsReq(ext_settings::SettingsRequest),
    ExtUpdateSettingsReq(ext_settings_update::SettingsUpdateRequest),
}

impl XppReqPacket {
    pub fn sender_mac(&self) -> &[u8; 6] {
        match self {
            XppReqPacket::Handshake(handshake_request) => handshake_request.sender_mac(),
            XppReqPacket::Bacon(beacon_request) => beacon_request.sender_mac(),
            XppReqPacket::NetworkList(network_list_request) => network_list_request.sender_mac(),
            XppReqPacket::ConnectToSsid(connect_to_ssid_request) => {
                connect_to_ssid_request.sender_mac()
            }
            XppReqPacket::AdapterInfo(adapter_info_request) => adapter_info_request.sender_mac(),
            XppReqPacket::ExtFWUpgradeStartReq(fw_upgrade_start_request) => {
                fw_upgrade_start_request.sender_mac()
            }
            XppReqPacket::ExtFWUpgradeChunkReq(fw_upgrade_chunk_request) => {
                fw_upgrade_chunk_request.sender_mac()
            }
            XppReqPacket::ExtFWUpgradeCommitReq(fw_upgrade_commit_request) => {
                fw_upgrade_commit_request.sender_mac()
            }
            XppReqPacket::ExtResetReq(reset_request) => reset_request.sender_mac(),
            XppReqPacket::ExtRebootReq(reboot_request) => reboot_request.sender_mac(),
            XppReqPacket::ExtSettingsReq(settings_request) => settings_request.sender_mac(),
            XppReqPacket::ExtUpdateSettingsReq(settings_update_request) => {
                settings_update_request.sender_mac()
            }
        }
    }
}

pub trait XppRequest: std::fmt::Debug + BinRead {
    type Response: XppResponse<Request = Self>;
    fn from_raw_packet(raw_packet: XppRawPacket) -> Result<Self, Error>;
    fn xid(&self) -> u16;
    fn version(&self) -> u8;
    fn subversion(&self) -> u8;
    fn sender_mac(&self) -> &[u8; 6];
}

pub trait XppResponse: std::fmt::Debug + for<'a> BinWrite<Args<'a> = ()> {
    type Request: XppRequest<Response = Self>;

    fn packet_type(&self) -> XppPacketType;
    fn len(&self) -> usize;
    fn into_raw(self, mac: &[u8], request: &Self::Request) -> Result<XppRawPacket, Error>
    where
        Self: Sized,
    {
        let mut payload = Vec::with_capacity(self.len());
        let mut cursor = Cursor::new(&mut payload);
        self.write_be(&mut cursor)
            .map_err(|err| Error::other(format!("binwrite error: {err}")))?;
        debug_assert_eq!(payload.len(), self.len());
        let mac = mac.try_into().map_err(|_| Error::other("invalid mac"))?;
        Ok(XppRawPacket {
            eth_header: EthernetHeader {
                destination: *request.sender_mac(),
                source: mac,
                ethertype: 0x886f,
            },
            header: XppHeader {
                version: request.version(),
                subversion: request.subversion(),
                body_size: ((12 + payload.len()) / 4) as u8,
                packet_type: self.packet_type(),
                xid: request.xid(),
                checksum: 0,
            },
            payload,
        })
    }
}
