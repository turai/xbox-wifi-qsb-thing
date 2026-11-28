use crate::{
    state::FWUpgradeStatus,
    xpp::{
        XppProtocolHandler,
        ext_fwupgrade_chunk::FWUpgradeChunkRequest,
        ext_fwupgrade_commit::FWUpgradeCommitRequest,
        ext_fwupgrade_start::{FWUpgradeResult, FWUpgradeStartRequest},
    },
};
use libc::posix_fallocate;
use sha1::{Digest, Sha1};
use std::{
    fs::{OpenOptions, remove_file},
    io::{Read, Seek},
    os::{fd::AsRawFd, unix::fs::FileExt},
};
use ubus::{RpcSysUpgradeStart, UbusConnection, UbusSystemValidateFirmwareImage};

pub async fn process_start(
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    fw_upgrade_status: &mut Option<FWUpgradeStatus>,
    fw_upgrade_start_request: FWUpgradeStartRequest,
) {
    if fw_upgrade_status.is_some() {
        if !fw_upgrade_start_request.cancel_ongoing {
            let response = FWUpgradeResult::UpgradeInProgress.into();
            let _ = xpp_handler
                .send_packet(mac, &fw_upgrade_start_request, response)
                .await;
            return;
        }
        let _ = fw_upgrade_status.take();
        let _ = remove_file("/tmp/firmware.bin");
    }
    let Ok(sysupgrade_fd) = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(true)
        .open("/tmp/firmware.bin")
    else {
        let response = FWUpgradeResult::CouldntCreateTmpFile.into();
        let _ = xpp_handler
            .send_packet(mac, &fw_upgrade_start_request, response)
            .await;
        return;
    };
    let result = unsafe {
        posix_fallocate(
            sysupgrade_fd.as_raw_fd(),
            0,
            fw_upgrade_start_request.file_size as i64,
        )
    };
    if result != 0 {
        let response = FWUpgradeResult::NotEnoughFreeSpace.into();
        let _ = xpp_handler
            .send_packet(mac, &fw_upgrade_start_request, response)
            .await;
        return;
    }
    let _ = fw_upgrade_status.insert(FWUpgradeStatus {
        fd: sysupgrade_fd,
        expected_sha1: fw_upgrade_start_request.sha1_hash,
    });
    let response = FWUpgradeResult::Ok.into();
    let _ = xpp_handler
        .send_packet(mac, &fw_upgrade_start_request, response)
        .await;
}

pub async fn process_chunk(
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    fw_upgrade_status: &mut Option<FWUpgradeStatus>,
    fw_upgrade_chunk_request: FWUpgradeChunkRequest,
) {
    match fw_upgrade_status {
        Some(upgrade_status) => {
            if fw_upgrade_chunk_request.payload_size
                != fw_upgrade_chunk_request.payload.len() as u16
            {
                let response = FWUpgradeResult::LengthMismatch.into();
                let _ = xpp_handler
                    .send_packet(mac, &fw_upgrade_chunk_request, response)
                    .await;
                return;
            }

            let mut hasher = Sha1::default();
            hasher.update(&fw_upgrade_chunk_request.payload);
            let chunk_hash = hasher.finalize();

            if chunk_hash != fw_upgrade_chunk_request.sha1 {
                let response = FWUpgradeResult::ChecksumMismatch.into();
                let _ = xpp_handler
                    .send_packet(mac, &fw_upgrade_chunk_request, response)
                    .await;
                return;
            }

            if !upgrade_status
                .fd
                .write_all_at(
                    &fw_upgrade_chunk_request.payload,
                    fw_upgrade_chunk_request.offset as u64,
                )
                .is_ok()
            {
                let response = FWUpgradeResult::WriteError.into();
                let _ = xpp_handler
                    .send_packet(mac, &fw_upgrade_chunk_request, response)
                    .await;
                return;
            }

            let response = FWUpgradeResult::Ok.into();
            let _ = xpp_handler
                .send_packet(mac, &fw_upgrade_chunk_request, response)
                .await;
        }
        None => {
            let response = FWUpgradeResult::NoUpgradeInProgress.into();
            let _ = xpp_handler
                .send_packet(mac, &fw_upgrade_chunk_request, response)
                .await;
        }
    }
}

pub async fn process_commit(
    ubus: &UbusConnection,
    xpp_handler: &mut XppProtocolHandler,
    mac: &[u8; 6],
    fw_upgrade_status: &mut Option<FWUpgradeStatus>,
    fw_upgrade_commit_request: FWUpgradeCommitRequest,
) {
    match fw_upgrade_status {
        Some(upgrade_status) => {
            let mut read_buf = vec![0u8; 8192];
            let _ = upgrade_status.fd.rewind();
            let mut hasher = Sha1::default();
            while let Ok(len) = upgrade_status.fd.read(&mut read_buf) {
                if len == 0 {
                    break;
                }
                hasher.update(&read_buf[..len]);
            }
            let hash = hasher.finalize();
            if hash != upgrade_status.expected_sha1 {
                let response = FWUpgradeResult::ChecksumMismatch.into();
                let _ = xpp_handler
                    .send_packet(mac, &fw_upgrade_commit_request, response)
                    .await;
                let _ = fw_upgrade_status.take();
                let _ = remove_file("/tmp/firmware.bin");
                return;
            }
            let rpc_sys = ubus.rpc_sys().expect("rpc-sys must be available");
            let system = ubus.system().expect("system must be available");
            let validation_result = system
                .validate_firmware_image(UbusSystemValidateFirmwareImage {
                    path: "/tmp/firmware.bin",
                })
                .await;
            if validation_result.is_err() || validation_result.is_ok_and(|result| !result.valid) {
                let response = FWUpgradeResult::InvalidOrMalformedBinary.into();
                let _ = xpp_handler
                    .send_packet(mac, &fw_upgrade_commit_request, response)
                    .await;
                let _ = fw_upgrade_status.take();
                let _ = remove_file("/tmp/firmware.bin");
                return;
            }
            let response = FWUpgradeResult::Ok.into();
            let _ = xpp_handler
                .send_packet(mac, &fw_upgrade_commit_request, response)
                .await;
            let _ = rpc_sys
                .upgrade_start(RpcSysUpgradeStart { keep: true })
                .await;
        }
        None => {
            let response = FWUpgradeResult::NoUpgradeInProgress.into();
            let _ = xpp_handler
                .send_packet(mac, &fw_upgrade_commit_request, response)
                .await;
        }
    }
}
