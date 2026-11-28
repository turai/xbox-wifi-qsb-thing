use crate::UbusConnection;
use serde::de::DeserializeOwned;
use std::{
    ffi::{CString, c_char, c_void},
    fmt::Debug,
    io::{Error, ErrorKind, Result},
    mem::{offset_of, zeroed},
};
use tokio::sync::mpsc::{Receiver, Sender, channel};
use ubus_serde::from_blob_attr_and_tag;

#[derive(Debug)]
pub struct UbusSubscription<'a, M: Debug + DeserializeOwned, const QUEUE: usize = 32> {
    conn: &'a UbusConnection,
    subscription: *mut UbusSubscriptionHolder<M>,
    rx: Receiver<M>,
}

impl<'a, M: Debug + DeserializeOwned, const QUEUE: usize> Drop for UbusSubscription<'a, M, QUEUE> {
    fn drop(&mut self) {
        let ubus_subscriber = unsafe { &mut (*self.subscription).subscriber as *mut _ };
        unsafe {
            if ubus_sys::ubus_unregister_subscriber(self.conn.ctx, ubus_subscriber) == 0 {
                let _ = Box::from_raw(self.subscription);
            }
        };
    }
}

impl<'a, M: Debug + DeserializeOwned, const QUEUE: usize> UbusSubscription<'a, M, QUEUE> {
    pub(super) fn new(conn: &'a UbusConnection, target: &str) -> Result<Self> {
        let mut id = 0;
        let path = CString::new(target).unwrap();
        let mut result = unsafe { ubus_sys::ubus_lookup_id(conn.ctx, path.as_ptr(), &mut id) };
        if result != 0 {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!("{target} object not found"),
            ));
        }
        let (tx, rx) = channel(QUEUE);
        let subscription = UbusSubscriptionHolder::new(tx);
        let subscription_ptr = Box::into_raw(Box::new(subscription));
        let ubus_subscriber = unsafe { &mut (*subscription_ptr).subscriber };
        result = unsafe { ubus_sys::ubus_register_subscriber(conn.ctx, ubus_subscriber) };
        if result != 0 {
            let _ = unsafe { Box::from_raw(subscription_ptr) };
            return Err(Error::other("error registering a new subscriber"));
        }
        result = unsafe { ubus_sys::ubus_subscribe(conn.ctx, ubus_subscriber, id) };
        if result != 0 {
            unsafe { ubus_sys::ubus_unregister_subscriber(conn.ctx, ubus_subscriber) };
            let _ = unsafe { Box::from_raw(subscription_ptr) };
            return Err(Error::other("error subscribing to object"));
        }
        Ok(Self {
            conn,
            subscription: subscription_ptr,
            rx,
        })
    }

    pub async fn next(&mut self) -> Option<M> {
        self.rx.recv().await
    }

    pub fn drain(&mut self) {
        while self.rx.try_recv().is_ok() {}
    }
}

#[repr(C)]
struct UbusSubscriptionHolder<M: DeserializeOwned> {
    subscriber: ubus_sys::ubus_subscriber,
    tx: Sender<M>,
}

impl<M: Debug + DeserializeOwned> UbusSubscriptionHolder<M> {
    fn new(tx: Sender<M>) -> Self {
        let mut this = Self {
            subscriber: unsafe { zeroed() },
            tx,
        };
        this.subscriber.cb = Some(Self::ubus_subscription_common_cb);
        this
    }

    unsafe extern "C" fn ubus_subscription_common_cb(
        _ctx: *mut ubus_sys::ubus_context,
        obj: *mut ubus_sys::ubus_object,
        _request_data: *mut ubus_sys::ubus_request_data,
        method: *const c_char,
        message: *mut ubus_sys::blob_attr,
    ) -> i32 {
        let obj_offset = offset_of!(ubus_sys::ubus_subscriber, obj);
        let offset = obj_offset + offset_of!(Self, subscriber);
        let this = unsafe { &*(((obj as *mut c_void).sub(offset)) as *mut Self) };
        let des_message = from_blob_attr_and_tag(method, message);
        let Ok(des_message) = des_message else {
            return 0;
        };
        let _ = this.tx.try_send(des_message);
        0
    }
}
