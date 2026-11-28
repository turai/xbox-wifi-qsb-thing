use crate::error::BlobSerializerError;
use serde::{Serialize, ser};
use std::{
    ffi::{CString, c_void},
    mem::zeroed,
    ops::{Deref, DerefMut},
    str::FromStr,
};

pub struct BlobBufWrapper(ubus_sys::blob_buf);

impl BlobBufWrapper {
    pub fn empty_uninit() -> Self {
        Self(unsafe { zeroed() })
    }
}

impl Deref for BlobBufWrapper {
    type Target = ubus_sys::blob_buf;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for BlobBufWrapper {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Drop for BlobBufWrapper {
    fn drop(&mut self) {
        unsafe {
            ubus_sys::blob_buf_free(&mut self.0);
        }
    }
}

pub struct BlobBufSerializer {
    blob_buf: BlobBufWrapper,
    key: Option<&'static str>,
}

impl BlobBufSerializer {
    fn open_nested(&mut self, key: &str, array: bool) -> Result<*mut c_void, BlobSerializerError> {
        let c_key = CString::from_str(key).map_err(|_| BlobSerializerError::InvalidName)?;
        let cookie = unsafe {
            ubus_sys::blobmsg_open_nested(self.blob_buf.deref_mut(), c_key.as_ptr(), array)
        };
        if cookie.is_null() {
            return Err(BlobSerializerError::NotEnoughMemory);
        }
        Ok(cookie)
    }

    fn close_nested(&mut self, cookie: *mut c_void) {
        unsafe { ubus_sys::blob_nest_end(self.blob_buf.deref_mut(), cookie) };
    }
}

pub fn to_blob_buf<T: Serialize>(value: &T) -> Result<BlobBufWrapper, BlobSerializerError> {
    let mut blob_buf = unsafe { zeroed() };
    let result = unsafe { ubus_sys::blob_buf_init(&mut blob_buf, 0) };
    if result < 0 {
        // https://lxr.openwrt.org/source/libubox/blob.c#L103
        return Err(BlobSerializerError::NotEnoughMemory);
    }
    let mut serializer = BlobBufSerializer {
        blob_buf: BlobBufWrapper(blob_buf),
        key: None,
    };
    value.serialize(&mut serializer)?;
    Ok(serializer.blob_buf)
}

macro_rules! set_key {
    ($this: ident, $typ: ident, $val: ident) => {{
        paste::paste! {
            let key = $this.key.take().ok_or(BlobSerializerError::ExpectedName)?;
            let c_key = CString::from_str(key).map_err(|_| BlobSerializerError::InvalidName)?;
            let result = unsafe {
                ubus_sys::[<blobmsg_add_ $typ>](
                    $this.blob_buf.deref_mut(),
                    c_key.as_ptr(),
                    $val
                )
            };
            if result < 0 {
                return Err(BlobSerializerError::NotEnoughMemory);
            }
            return Ok(())
        }
    }};
}

impl<'a> ser::Serializer for &'a mut BlobBufSerializer {
    type Ok = ();
    type Error = BlobSerializerError;

    type SerializeSeq = BlobBufSeqSerializer<'a>;
    type SerializeTuple = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeTupleStruct = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeTupleVariant = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeMap = ser::Impossible<Self::Ok, Self::Error>;
    type SerializeStruct = BlobBufStructSerializer<'a>;
    type SerializeStructVariant = ser::Impossible<Self::Ok, Self::Error>;

    fn serialize_bool(self, v: bool) -> Result<Self::Ok, Self::Error> {
        let key = self.key.take().ok_or(BlobSerializerError::ExpectedName)?;
        let c_key = CString::from_str(key).map_err(|_| BlobSerializerError::InvalidName)?;
        let result = unsafe {
            ubus_sys::blobmsg_add_field(
                self.blob_buf.deref_mut(),
                ubus_sys::blobmsg_type_BLOBMSG_TYPE_BOOL as i32,
                c_key.as_ptr(),
                &v as *const _ as *const _,
                size_of::<bool>() as u32,
            )
        };
        if result < 0 {
            return Err(BlobSerializerError::NotEnoughMemory);
        }
        Ok(())
    }

    fn serialize_u8(self, v: u8) -> Result<Self::Ok, Self::Error> {
        set_key!(self, u8, v)
    }

    fn serialize_u16(self, v: u16) -> Result<Self::Ok, Self::Error> {
        set_key!(self, u16, v)
    }

    fn serialize_u32(self, v: u32) -> Result<Self::Ok, Self::Error> {
        set_key!(self, u32, v)
    }

    fn serialize_u64(self, v: u64) -> Result<Self::Ok, Self::Error> {
        set_key!(self, u64, v)
    }

    fn serialize_i8(self, v: i8) -> Result<Self::Ok, Self::Error> {
        let v = v as u8;
        set_key!(self, u8, v)
    }

    fn serialize_i16(self, v: i16) -> Result<Self::Ok, Self::Error> {
        let v = v as u16;
        set_key!(self, u16, v)
    }

    fn serialize_i32(self, v: i32) -> Result<Self::Ok, Self::Error> {
        let v = v as u32;
        set_key!(self, u32, v)
    }

    fn serialize_i64(self, v: i64) -> Result<Self::Ok, Self::Error> {
        let v = v as u64;
        set_key!(self, u64, v)
    }

    fn serialize_f32(self, v: f32) -> Result<Self::Ok, Self::Error> {
        let v = v as f64;
        set_key!(self, double, v)
    }

    fn serialize_f64(self, v: f64) -> Result<Self::Ok, Self::Error> {
        set_key!(self, double, v)
    }

    fn serialize_str(self, v: &str) -> Result<Self::Ok, Self::Error> {
        let key = self.key.take().ok_or(BlobSerializerError::ExpectedName)?;
        let c_key = CString::from_str(key).map_err(|_| BlobSerializerError::InvalidName)?;
        let c_val = CString::from_str(v).map_err(|_| BlobSerializerError::InvalidValue)?;
        let result = unsafe {
            ubus_sys::blobmsg_add_string(self.blob_buf.deref_mut(), c_key.as_ptr(), c_val.as_ptr())
        };
        if result < 0 {
            return Err(BlobSerializerError::NotEnoughMemory);
        }
        Ok(())
    }

    fn serialize_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        let cookie = match self.key.take() {
            Some(key) => Some(self.open_nested(key, false)?),
            None => None,
        };
        Ok(BlobBufStructSerializer { ser: self, cookie })
    }

    fn serialize_seq(self, _len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
        let key = self.key.take().ok_or(BlobSerializerError::ExpectedName)?;
        let cookie = self.open_nested(key, true)?;
        Ok(BlobBufSeqSerializer { ser: self, cookie })
    }

    fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
        self.key = None;
        Ok(())
    }

    fn serialize_some<T>(self, value: &T) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + Serialize,
    {
        value.serialize(self)
    }

    fn serialize_map(self, _len: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_tuple_struct(
        self,
        _name: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleStruct, Self::Error> {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_char(self, _v: char) -> Result<Self::Ok, Self::Error> {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_bytes(self, _v: &[u8]) -> Result<Self::Ok, Self::Error> {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
        Ok(())
    }

    fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_unit_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
    ) -> Result<Self::Ok, Self::Error> {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_newtype_struct<T>(
        self,
        _name: &'static str,
        _value: &T,
    ) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + Serialize,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_newtype_variant<T>(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<Self::Ok, Self::Error>
    where
        T: ?Sized + Serialize,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_tuple(self, _len: usize) -> Result<Self::SerializeTuple, Self::Error> {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_tuple_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeTupleVariant, Self::Error> {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn serialize_struct_variant(
        self,
        _name: &'static str,
        _variant_index: u32,
        _variant: &'static str,
        _len: usize,
    ) -> Result<Self::SerializeStructVariant, Self::Error> {
        Err(BlobSerializerError::UnsupportedValueType)
    }
}

pub struct BlobBufStructSerializer<'a> {
    ser: &'a mut BlobBufSerializer,
    cookie: Option<*mut c_void>,
}

impl<'a> ser::SerializeStruct for BlobBufStructSerializer<'a> {
    type Ok = ();
    type Error = BlobSerializerError;

    fn serialize_field<T>(&mut self, key: &'static str, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        self.ser.key = Some(key);
        value.serialize(&mut *self.ser)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        if let Some(cookie) = self.cookie {
            self.ser.close_nested(cookie);
        }
        Ok(())
    }
}

pub struct BlobBufSeqSerializer<'a> {
    ser: &'a mut BlobBufSerializer,
    cookie: *mut c_void,
}

impl<'a> ser::SerializeSeq for BlobBufSeqSerializer<'a> {
    type Ok = ();
    type Error = BlobSerializerError;

    fn serialize_element<T>(&mut self, value: &T) -> Result<(), Self::Error>
    where
        T: ?Sized + Serialize,
    {
        self.ser.key = Some("");
        value.serialize(&mut *self.ser)
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        self.ser.close_nested(self.cookie);
        Ok(())
    }
}
