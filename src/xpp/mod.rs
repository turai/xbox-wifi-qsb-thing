use binrw::BinRead;
use libc::{AF_PACKET, SOCK_RAW, bind, sendto, sockaddr_ll};
use socket2::{Protocol, Socket};
use std::{
    io::{Cursor, Error, Read, Result},
    mem::zeroed,
    os::fd::AsRawFd,
};
use tokio::io::unix::AsyncFd;

const TAG: &str = "XPP";

mod bw_util;
mod packet;
pub use packet::*;

#[derive(Debug)]
pub struct XppProtocolHandler {
    sock: AsyncFd<Socket>,
    if_index: i32,
}

impl XppProtocolHandler {
    pub fn new(if_index: u32) -> Result<Self> {
        let sock = Socket::new(
            AF_PACKET.into(),
            SOCK_RAW.into(),
            Some(Protocol::from(0x886f_i32.to_be())),
        )?;
        let address = sockaddr_ll {
            sll_family: AF_PACKET as u16,
            sll_protocol: 0x886f_u16.to_be(),
            sll_ifindex: if_index as i32,
            sll_hatype: 0,
            sll_pkttype: 0,
            sll_halen: 0,
            sll_addr: [0; 8],
        };
        let result = unsafe {
            bind(
                sock.as_raw_fd(),
                &address as *const _ as *const _,
                size_of::<sockaddr_ll>() as u32,
            )
        };
        if result < 0 {
            return Err(Error::last_os_error());
        }
        if sock.set_nonblocking(true).is_err() {
            return Err(Error::other("error setting socket to nonblocking"));
        }
        let Ok(sock) = (unsafe { AsyncFd::register(sock) }) else {
            return Err(Error::other("error wrapping socket into a tokio async fd"));
        };
        Ok(Self {
            sock,
            if_index: if_index as i32,
        })
    }

    pub async fn next_packet(&mut self, recv_buf: &mut [u8]) -> Option<XppReqPacket> {
        let len = self.sock_read_async(recv_buf).await?;
        let packet = &recv_buf[..len];
        let mut reader = Cursor::new(packet);
        let xpp_raw_packet = match XppRawPacket::read_be(&mut reader) {
            Ok(packet) => packet,
            Err(err) => {
                log::error!(target: TAG, "Received malformed XPP data: {err}");
                return None;
            }
        };
        let xpp_packet = match xpp_raw_packet.into_packet() {
            Ok(packet) => {
                log::trace!(target: TAG, "Request: {packet:?}");
                packet
            },
            Err(err) => {
                log::error!(target: TAG, "Error deserializing raw packet into a specific request: {err}");
                return None;
            }
        };
        Some(xpp_packet)
    }

    pub async fn send_packet<R: XppRequest<Response = P>, P: XppResponse<Request = R>>(
        &mut self,
        mac: &[u8; 6],
        request: &R,
        packet: P,
    ) -> Result<usize> {
        log::trace!(target: TAG, "Response: {packet:?}");
        let raw_packet = packet.into_raw(mac, request)?;
        let raw_packet_bytes = raw_packet.into_bytes_with_checksum();
        self.sock_send_async(&raw_packet_bytes).await
    }

    async fn sock_read_async(&self, recv_buf: &mut [u8]) -> Option<usize> {
        let Ok(mut guard) = self.sock.readable().await else {
            panic!("xpp socket is broken")
        };
        match guard.try_io(|sock| {
            let mut sock = sock.get_ref();
            sock.read(recv_buf)
        }) {
            Ok(Ok(len)) => Some(len),
            Ok(Err(..)) => {
                panic!("xpp socket is broken")
            }
            Err(_) => None,
        }
    }

    async fn sock_send_async(&mut self, buf: &[u8]) -> Result<usize> {
        let mut addr: sockaddr_ll = unsafe { zeroed() };
        addr.sll_family = AF_PACKET as u16;
        addr.sll_ifindex = self.if_index;
        addr.sll_halen = 6;
        addr.sll_addr[..6].copy_from_slice(&buf[..6]);
        let Ok(mut guard) = self.sock.writable().await else {
            panic!("xpp socket is broken");
        };
        match guard.try_io(|sock| {
            let sock = sock.get_ref();
            let result = unsafe {
                sendto(
                    sock.as_raw_fd(),
                    buf.as_ptr() as *const _,
                    buf.len(),
                    0,
                    &addr as *const _ as *const _,
                    size_of::<sockaddr_ll>() as u32,
                )
            };
            if result < 0 {
                return Err(Error::last_os_error());
            }
            Ok(result as usize)
        }) {
            Ok(Ok(len)) => Ok(len),
            Err(..) | Ok(Err(..)) => {
                panic!("xpp socket is broken")
            }
        }
    }
}
