use crate::{
    state::AdapterSettings,
    xpp::{XppPacketType, XppResponse, ext_settings::SettingTLV},
};
use binrw::BinWrite;

#[derive(Debug, BinWrite)]
#[bw(big)]
pub struct SettingsUpdateResponse {
    num_tlvs: u8,
    #[bw(align_after = 4)]
    tlvs: Vec<SettingTLV>,
}

impl SettingsUpdateResponse {
    pub fn new(request: &super::SettingsUpdateRequest, adapter_settings: &AdapterSettings) -> Self {
        let rsp_tlvs: Vec<SettingTLV> = request
            .tlvs
            .iter()
            .copied()
            .map(|mut tlv| {
                match &mut tlv {
                    SettingTLV::XDKCompatibility(enabled) => {
                        *enabled = adapter_settings.xdk_compatibility;
                    }
                }
                tlv
            })
            .collect();
        Self {
            num_tlvs: rsp_tlvs.len() as u8,
            tlvs: rsp_tlvs,
        }
    }
}

impl XppResponse for SettingsUpdateResponse {
    type Request = super::SettingsUpdateRequest;

    fn packet_type(&self) -> XppPacketType {
        XppPacketType::ExtUpdateSettingsRsp
    }

    fn len(&self) -> usize {
        ((1 + self.tlvs.iter().fold(0, |acc, tlv| acc + tlv.len())) + 3) & !3
    }
}
