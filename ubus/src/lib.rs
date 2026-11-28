#![feature(const_trait_impl)]

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    io::{Error, Result},
    ptr::null,
};
use tokio::{
    io::unix::AsyncFd,
    task::{JoinHandle, spawn_local},
};

mod subscription;
pub use subscription::UbusSubscription;

mod iwinfo;
use iwinfo::UbusIwInfo;
pub use iwinfo::{UbusIwInfoAssocDir, UbusIwInfoInfo, UbusIwInfoInfoArgs, UbusIwInfoScanResult};

mod network;
use network::UbusNetwork;

mod network_wireless;
use network_wireless::UbusNetworkWireless;
pub use network_wireless::UbusNetworkWirelessDevice;

#[path = "rpc-sys.rs"]
mod rpc_sys;
pub use rpc_sys::RpcSysUpgradeStart;
use rpc_sys::UbusRpcSys;

mod system;
use system::UbusSystem;
pub use system::{UbusSystemSysupgrade, UbusSystemValidateFirmwareImage};

mod uci;
pub use uci::{
    UbusUci, UbusUciAdd, UbusUciAddResult, UbusUciCommit, UbusUciGet, UbusUciGetOne,
    UbusUciGetOneResult, UbusUciGetResult, UbusUciSet,
};

mod wpa_supplicant;
use wpa_supplicant::UbusWpaSupplicant;
pub use wpa_supplicant::{
    UbusWpaSupplicantIfaceStatusArgs, UbusWpaSupplicantSubscriptionEvent,
    UbusWpaSupplicantSubscriptionEventState,
};

#[macro_export]
macro_rules! ubus_intf {
    ($name: ident, $rpc_path:literal) => {
        use std::io::{Error, ErrorKind};
        use super::UbusConnection;
        paste::paste! {
            pub struct [<Ubus $name>]<'a> {
                parent: &'a UbusConnection,
                id: u32
            }
            #[allow(clippy::macro_metavars_in_unsafe)]
            impl<'a> TryFrom<&'a UbusConnection> for [<Ubus $name>]<'a> {
                type Error = Error;
                fn try_from(conn: &'a UbusConnection) -> std::result::Result<Self, Self::Error> {
                    let mut id = 0;
                    let path = std::ffi::CString::new($rpc_path).unwrap();
                    let result =
                        unsafe { ubus_sys::ubus_lookup_id(conn.ctx, path.as_ptr(), &mut id) };
                    if result != 0 {
                        return Err(Error::new(ErrorKind::NotFound, concat!($rpc_path, " object not found")));
                    }
                    Ok(Self { parent: conn, id })
                }
            }
        }
    };
}

#[macro_export]
macro_rules! ubus_rpc {
    ($call:ident, $rt:ty $(, $arg:ty)?) => {
        $crate::ubus_rpc!(@rpc_impl $call, stringify!($call), [], $rt $(, $arg)?);
    };
    ($call:ident[$($g:ident),+], $rt:ty $(, $arg:ty)?) => {
        $crate::ubus_rpc!(@rpc_impl $call, stringify!($call), [<$($g: 'static + serde::de::DeserializeOwned + serde::Serialize),+>], $rt $(, $arg)?);
    };
    ($call:ident => $wire:literal, $rt:ty $(, $arg:ty)?) => {
        $crate::ubus_rpc!(@rpc_impl $call, $wire, [], $rt $(, $arg)?);
    };
    ($call:ident => $wire:literal [$($g:ident),+], $rt:ty $(, $arg:ty)?) => {
        $crate::ubus_rpc!(@rpc_impl $call, $wire,
            [<$($g: 'static + serde::de::DeserializeOwned + serde::Serialize),+>], $rt $(, $arg)?);
    };
    (@rpc_impl $call:ident, $wire:expr, [$($gen:tt)*], $rt:ty $(, $arg:ty)?) => {
        $crate::ubus_rpc!(@callback $call);
        $crate::ubus_rpc!(@rpc_impl_real $call, $wire, [$($gen)*], $rt $(, $arg)?);
    };
    (@rpc_impl_real $call:ident, $wire:expr, [$($gen:tt)*], $rt:ty $(, $arg:ty)?) => {
        paste::paste! {
            pub async fn $call $($gen)* (&self $(, arg: $arg)?) -> std::io::Result<$rt> {
                use std::ops::Deref as _;
                const UBUS_CALL_TIMEOUT_MS: i32 = 10_000;

                let no_reply: bool = std::any::TypeId::of::<$rt>() == std::any::TypeId::of::<()>();
                let method = std::ffi::CString::new($wire).unwrap();
                #[allow(unused, unused_mut)]
                let mut message: ubus_serde::BlobBufWrapper = ubus_serde::BlobBufWrapper::empty_uninit();
                $(
                    let arg: $arg = arg;
                    message = ubus_serde::to_blob_buf(&arg)
                        .map_err(|err| std::io::Error::other(err.to_string()))?;
                )?
                let mut slot: Option<std::io::Result<$rt>> = None;
                let priv_ptr: *mut std::ffi::c_void = if no_reply {
                    std::ptr::null_mut()
                } else {
                    &mut slot as *mut Option<std::io::Result<$rt>> as *mut _
                };

                let call_result = unsafe {
                    ubus_sys::ubus_invoke_fd(
                        self.parent.ctx,
                        self.id,
                        method.as_ptr(),
                        message.deref().head,
                        if !no_reply {
                            Some(Self::[<$call _callback>]::<$rt>)
                        } else {
                            None
                        },
                        priv_ptr as *mut _,
                        UBUS_CALL_TIMEOUT_MS,
                        -1,
                    )
                };
                if call_result != 0 {
                    let ubus_error = unsafe { ubus_sys::ubus_strerror(call_result) };
                    if ubus_error.is_null() {
                        return Err(std::io::Error::other("unknown error"));
                    }
                    let ubus_error = unsafe { std::ffi::CStr::from_ptr(ubus_error) };
                    return Err(std::io::Error::other(ubus_error.to_string_lossy()));
                }

                if no_reply {
                    let unit: Box<dyn std::any::Any> = Box::new(());
                    return match unit.downcast::<$rt>() {
                        Ok(unit) => Ok(*unit),
                        Err(_) => unreachable!("no reply calls must return a unit"),
                    };
                }

                match slot {
                    Some(response) => response,
                    None => Err(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        "ubus call succeeded but returned no data",
                    )),
                }
            }
        }
    };
    (@callback $call:ident) => {
        paste::paste! {
            unsafe extern "C" fn [<$call _callback>]<T: serde::de::DeserializeOwned>(
                request: *mut ubus_sys::ubus_request,
                _type: i32,
                message: *mut ubus_sys::blob_attr,
            ) {
                let slot = unsafe { &mut *((*request).priv_ as *mut Option<std::io::Result<T>>) };
                if slot.is_some() {
                    return;
                }
                *slot = Some(
                    ubus_serde::from_blob_attr(message)
                        .map_err(|err| std::io::Error::other(err.to_string())),
                );
            }
        }
    };
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct UbusEmpty {}

#[derive(Debug)]
pub struct UbusConnection {
    pub(crate) ctx: *mut ubus_sys::ubus_context,
    task: JoinHandle<()>,
}

impl Drop for UbusConnection {
    fn drop(&mut self) {
        self.task.abort();
        unsafe {
            ubus_sys::ubus_free(self.ctx);
        }
    }
}

impl UbusConnection {
    pub fn new() -> Result<Self> {
        let ctx = unsafe { ubus_sys::ubus_connect(null()) };
        if ctx.is_null() {
            return Err(Error::other("Error connecting to ubus"));
        }
        // I don't think anyone is supposed to do this btw
        let uloop_fd = unsafe { (*ctx).sock };
        let task = spawn_local(async move {
            let async_uloop_fd = unsafe { AsyncFd::register(uloop_fd.fd).unwrap() };
            loop {
                let mut guard = async_uloop_fd.readable().await.unwrap();
                unsafe {
                    ubus_sys::ubus_handle_event(ctx);
                };
                guard.clear_ready();
            }
        });
        Ok(Self { ctx, task })
    }

    pub fn subscribe<M: std::fmt::Debug + DeserializeOwned>(
        &self,
        target: &str,
    ) -> Result<UbusSubscription<'_, M>> {
        UbusSubscription::<M>::new(self, target)
    }

    pub fn network<'a>(&'a self) -> Result<UbusNetwork<'a>> {
        UbusNetwork::try_from(self)
    }

    pub fn network_wireless<'a>(&'a self) -> Result<UbusNetworkWireless<'a>> {
        UbusNetworkWireless::try_from(self)
    }

    pub fn iwinfo<'a>(&'a self) -> Result<UbusIwInfo<'a>> {
        UbusIwInfo::try_from(self)
    }

    pub fn uci<'a>(&'a self) -> Result<UbusUci<'a>> {
        UbusUci::try_from(self)
    }

    pub fn wpa_supplicant<'a>(&'a self) -> Result<UbusWpaSupplicant<'a>> {
        UbusWpaSupplicant::try_from(self)
    }

    pub fn system<'a>(&'a self) -> Result<UbusSystem<'a>> {
        UbusSystem::try_from(self)
    }

    pub fn rpc_sys<'a>(&'a self) -> Result<UbusRpcSys<'a>> {
        UbusRpcSys::try_from(self)
    }
}
