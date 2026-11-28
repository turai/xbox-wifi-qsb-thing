use crate::xpp::handshake::DhcpState;
use binrw::Endian;
use libc::{AF_PACKET, SOCK_RAW, bind, sockaddr_ll};
use socket2::{Protocol, Socket};
use std::{
    io::{Cursor, Error, Read as _, Result},
    os::fd::AsRawFd as _,
};
use tokio::io::unix::AsyncFd;

const TAG: &str = "DHCPSnoop";

mod packet;

#[derive(Debug)]
pub struct DHCPSnooper {
    sock: AsyncFd<Socket>,
}

impl DHCPSnooper {
    pub fn new(if_index: u32) -> Result<Self> {
        let sock = Socket::new(
            AF_PACKET.into(),
            SOCK_RAW.into(),
            Some(Protocol::from(0x0800_i32.to_be())),
        )?;
        let address = sockaddr_ll {
            sll_family: AF_PACKET as u16,
            sll_protocol: 0x0800_u16.to_be(),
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
        let Ok(sock) = AsyncFd::new(sock) else {
            return Err(Error::other("error wrapping socket into a tokio async fd"));
        };
        Ok(Self { sock })
    }

    pub async fn process(
        &mut self,
        dhcp_recv_buf: &mut [u8; 1024],
        paired_console: &[u8; 6],
        console_ip: &mut [u8; 4],
        dhcp_state: &mut DhcpState,
    ) -> bool {
        let Ok(len) = self.sock_read_async(dhcp_recv_buf).await else {
            return false;
        };
        let Some(len) = len else {
            return false;
        };
        if paired_console.iter().all(|byte| *byte == 0) {
            return false;
        }
        let mut reader = Cursor::new(&dhcp_recv_buf[..len]);
        let Ok((dhcp_message_eth_header, dhcp_message)) =
            packet::parse_dhcp_message(&mut reader, Endian::Big, (0,))
        else {
            return false;
        };
        if !dhcp_message.is_interesting() {
            return false;
        }
        let dhcp_client_mac = &dhcp_message.ch_addr[..6];
        if paired_console != dhcp_client_mac
            && paired_console != &dhcp_message_eth_header.destination
        {
            return false;
        }
        // ACK is sent by the DHCP server - never ignore.
        if dhcp_message.is_ack() {
            let address = dhcp_message.yi_addr;
            *console_ip = address.octets();
            *dhcp_state = DhcpState::HaveDhcp;
            log::debug!(target: TAG, "Remembered the IP address of the paired Xbox: {address}");
            return true;
        }
        // If this is a request but has a requested IP, treat it as assigned
        if let Some(address) = dhcp_message.requested_ip_addr() {
            *console_ip = address.octets();
            *dhcp_state = DhcpState::HaveDhcp;
            log::debug!(target: TAG, "Remembered the requested IP address of the paired Xbox: {address}");
            return true;
        }
        log::debug!(target: TAG, "Paired Xbox has requested an IP");
        *dhcp_state = DhcpState::NoDhcp;
        false
    }

    async fn sock_read_async(&self, recv_buf: &mut [u8]) -> Result<Option<usize>> {
        let mut guard = match self.sock.readable().await {
            Ok(guard) => guard,
            Err(err) => return Err(err),
        };
        match guard.try_io(|sock| {
            let mut sock = sock.get_ref();
            sock.read(recv_buf)
        }) {
            Ok(Ok(len)) => Ok(Some(len)),
            Ok(Err(err)) => {
                log::error!("dhcp sock err = {err:?}");
                Err(err)
            }
            Err(_) => Ok(None),
        }
    }
}
