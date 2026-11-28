use std::{
    ffi::CStr,
    fs::read_to_string,
    io::{Error, Result},
};

pub fn if_nametomac(name: &CStr) -> Result<[u8; 6]> {
    let addr_str = read_to_string(format!("/sys/class/net/{}/address", name.to_string_lossy()))?;
    let addr_bytes: Vec<u8> = addr_str
        .trim()
        .split(":")
        .filter_map(|part| u8::from_str_radix(part, 16).ok())
        .collect();
    addr_bytes
        .try_into()
        .map_err(|_| Error::other("bad macaddr format"))
}

pub fn string_to_macaddr(mac_str: impl AsRef<str>) -> [u8; 6] {
    let mut mac = [0u8; 6];
    mac_str
        .as_ref()
        .split(":")
        .enumerate()
        .take(6)
        .for_each(|(i, b)| {
            mac[i] = u8::from_str_radix(b, 16).unwrap_or_default();
        });
    mac
}

pub fn macaddr_to_string(mac: impl AsRef<[u8]>) -> String {
    let mac = mac.as_ref();
    assert!(mac.len() == 6);
    format!(
        "{:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
        mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
    )
}

pub fn bytes_to_hex(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}
