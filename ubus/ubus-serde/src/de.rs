use crate::error::BlobSerializerError;
use serde::{
    Deserialize,
    de::{self, IntoDeserializer},
};
use std::{
    ffi::{CStr, c_char},
    marker::PhantomData,
    ptr::null,
};

macro_rules! check_type {
    ($this: ident, $expected: ident) => {
        paste::paste! {
            let type_ = unsafe { ubus_sys::blobmsg_type($this.blob_attr) as u32 };
            if type_ != ubus_sys::[<blobmsg_type_BLOBMSG_TYPE_ $expected:upper>] {
                return Err(BlobSerializerError::[<Expected $expected:camel>]);
            }
        }
    };
}

macro_rules! get_and_visit {
    ($this:ident, $visitor: ident, $typ: ident) => {
        paste::paste! {
            return $visitor.[<visit_ $typ>](unsafe { ubus_sys::[<blobmsg_get_ $typ>]($this.blob_attr) })
        }
    };
    ($this:ident, $visitor: ident, $alt: ident, $typ: ident) => {
        paste::paste! {
            return $visitor.[<visit_ $typ>](unsafe { ubus_sys::[<blobmsg_get_ $alt>]($this.blob_attr) })
        }
    };
    ($this:ident, $visitor: ident, $alt: ident, cast $typ: ident) => {
        paste::paste! {
            return $visitor.[<visit_ $typ>](unsafe { ubus_sys::[<blobmsg_get_ $alt>]($this.blob_attr) as $typ })
        }
    };
}

pub struct BlobAttrDeserializer<'de> {
    _lt: PhantomData<&'de ()>,
    tag: *const c_char,
    blob_attr: *mut ubus_sys::blob_attr,
}

impl<'de> BlobAttrDeserializer<'de> {
    pub fn from_blob_attr(blob_attr: *mut ubus_sys::blob_attr) -> Self {
        Self {
            _lt: PhantomData,
            tag: null(),
            blob_attr,
        }
    }

    pub fn from_blob_attr_and_tag(tag: *const c_char, blob_attr: *mut ubus_sys::blob_attr) -> Self {
        Self {
            _lt: PhantomData,
            tag,
            blob_attr,
        }
    }
}

pub fn from_blob_attr<'a, T: Deserialize<'a>>(
    blob_attr: *mut ubus_sys::blob_attr,
) -> Result<T, BlobSerializerError> {
    let mut deserializer = BlobAttrDeserializer::from_blob_attr(blob_attr);
    let t = T::deserialize(&mut deserializer)?;
    Ok(t)
}

pub fn from_blob_attr_and_tag<'a, T: Deserialize<'a>>(
    tag: *const c_char,
    blob_attr: *mut ubus_sys::blob_attr,
) -> Result<T, BlobSerializerError> {
    let mut deserializer = BlobAttrDeserializer::from_blob_attr_and_tag(tag, blob_attr);
    let t = T::deserialize(&mut deserializer)?;
    Ok(t)
}

impl<'de> de::Deserializer<'de> for &mut BlobAttrDeserializer<'de> {
    type Error = BlobSerializerError;

    fn deserialize_any<V>(self, _visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_bytes<V>(self, _visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_byte_buf<V>(self, _visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_char<V>(self, _visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_i128<V>(self, _visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_identifier<V>(self, _visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_newtype_struct<V>(
        self,
        _name: &'static str,
        _visitor: V,
    ) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_tuple<V>(self, _len: usize, _visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_unit_struct<V>(
        self,
        _name: &'static str,
        _visitor: V,
    ) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_tuple_struct<V>(
        self,
        _name: &'static str,
        _len: usize,
        _visitor: V,
    ) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn deserialize_bool<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        let type_ = unsafe { ubus_sys::blobmsg_type(self.blob_attr) as u32 };
        match type_ {
            ubus_sys::blobmsg_type_BLOBMSG_TYPE_BOOL => {
                get_and_visit!(self, visitor, bool)
            }
            ubus_sys::blobmsg_type_BLOBMSG_TYPE_STRING => {
                let value = unsafe { ubus_sys::blobmsg_get_string(self.blob_attr) };
                let value = unsafe { CStr::from_ptr(value) }.to_bytes();
                match value {
                    b"0" => visitor.visit_bool(false),
                    b"1" => visitor.visit_bool(true),
                    _ => Err(BlobSerializerError::InvalidValue),
                }
            }
            _ => Err(BlobSerializerError::ExpectedBool),
        }
    }

    fn deserialize_u8<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, int8);
        get_and_visit!(self, visitor, u8)
    }

    fn deserialize_i8<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, int8);
        get_and_visit!(self, visitor, u8, cast i8)
    }

    fn deserialize_u16<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, int16);
        get_and_visit!(self, visitor, u16)
    }

    fn deserialize_i16<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, int16);
        get_and_visit!(self, visitor, u8, cast i16)
    }

    fn deserialize_u32<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, int32);
        get_and_visit!(self, visitor, u32)
    }

    fn deserialize_i32<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, int32);
        get_and_visit!(self, visitor, u32, cast i32)
    }

    fn deserialize_u64<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, int64);
        get_and_visit!(self, visitor, u64)
    }

    fn deserialize_i64<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, int64);
        get_and_visit!(self, visitor, u64, cast i64)
    }

    fn deserialize_f32<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, double);
        get_and_visit!(self, visitor, double, cast f32)
    }

    fn deserialize_f64<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, double);
        get_and_visit!(self, visitor, double, f64)
    }

    fn deserialize_str<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, string);
        let value = unsafe { ubus_sys::blobmsg_get_string(self.blob_attr) };
        let cstr_value = unsafe { CStr::from_ptr(value) };
        visitor.visit_str(cstr_value.to_string_lossy().as_str())
    }

    fn deserialize_string<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, string);
        let value = unsafe { ubus_sys::blobmsg_get_string(self.blob_attr) };
        let cstr_value = unsafe { CStr::from_ptr(value) };
        visitor.visit_string(cstr_value.to_string_lossy().to_string())
    }

    fn deserialize_map<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        visitor.visit_map(BlobAttrMapAccessor {
            current: unsafe { ubus_sys::blobmsg_data(self.blob_attr) as *mut _ },
            remaining: unsafe { ubus_sys::blobmsg_data_len(self.blob_attr) },
        })
    }

    fn deserialize_struct<V>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        self.deserialize_map(visitor)
    }

    fn deserialize_seq<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        check_type!(self, array);
        visitor.visit_seq(BlobAttrTableAccessor {
            current: unsafe { ubus_sys::blobmsg_data(self.blob_attr) as *mut _ },
            remaining: unsafe { ubus_sys::blobmsg_data_len(self.blob_attr) },
        })
    }

    fn deserialize_enum<V>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        let type_ = unsafe { ubus_sys::blobmsg_type(self.blob_attr) as u32 };
        match type_ {
            ubus_sys::blobmsg_type_BLOBMSG_TYPE_STRING => {
                let variant = unsafe { ubus_sys::blobmsg_get_string(self.blob_attr) };
                let variant = unsafe { CStr::from_ptr(variant).to_str() }
                    .map_err(|_| BlobSerializerError::ExpectedString)?;
                visitor.visit_enum(BlobAttrEnumAccessor {
                    variant,
                    value: None,
                })
            }
            ubus_sys::blobmsg_type_BLOBMSG_TYPE_TABLE if self.tag.is_null() => {
                let tag = unsafe { ubus_sys::blobmsg_name(self.blob_attr) };
                if tag.is_null() {
                    return Err(BlobSerializerError::ExpectedName);
                }
                let tag = unsafe { CStr::from_ptr(tag) };
                let tag = tag.to_str().map_err(|_| BlobSerializerError::InvalidName)?;
                visitor.visit_enum(BlobAttrEnumAccessor {
                    variant: tag,
                    value: Some(self.blob_attr),
                })
            }
            _ if !self.tag.is_null() => {
                let tag = unsafe { CStr::from_ptr(self.tag) };
                let tag = tag.to_str().map_err(|_| BlobSerializerError::InvalidName)?;
                visitor.visit_enum(BlobAttrEnumAccessor {
                    variant: tag,
                    value: Some(self.blob_attr),
                })
            }
            _ => Err(BlobSerializerError::ExpectedTableOrString),
        }
    }

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        visitor.visit_some(self)
    }

    fn deserialize_ignored_any<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        visitor.visit_unit()
    }

    fn deserialize_unit<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        visitor.visit_unit()
    }
}

struct BlobAttrMapAccessor {
    current: *mut ubus_sys::blob_attr,
    remaining: usize,
}

impl<'de> de::MapAccess<'de> for BlobAttrMapAccessor {
    type Error = BlobSerializerError;

    fn next_key_seed<K: de::DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Self::Error> {
        if self.current.is_null() || self.remaining == 0 {
            return Ok(None);
        }
        let len = unsafe { ubus_sys::blob_pad_len(self.current) };
        if len < size_of::<ubus_sys::blob_attr>() || len > self.remaining {
            return Err(BlobSerializerError::InvalidLength);
        }
        let name = unsafe { ubus_sys::blobmsg_name(self.current) };
        if name.is_null() {
            return Err(BlobSerializerError::ExpectedName);
        }
        let name = unsafe { CStr::from_ptr(name) };
        seed.deserialize(name.to_string_lossy().into_deserializer())
            .map(Some)
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value, Self::Error>
    where
        V: de::DeserializeSeed<'de>,
    {
        if self.current.is_null() || self.remaining == 0 {
            return Err(BlobSerializerError::ExpectedValue);
        }
        let len = unsafe { ubus_sys::blob_pad_len(self.current) };
        if len < size_of::<ubus_sys::blob_attr>() || len > self.remaining {
            return Err(BlobSerializerError::InvalidLength);
        }
        let current = self.current;
        self.remaining -= len;
        self.current = unsafe { ubus_sys::blob_next(current) };
        seed.deserialize(&mut BlobAttrDeserializer::from_blob_attr(current))
    }
}

struct BlobAttrTableAccessor {
    current: *mut ubus_sys::blob_attr,
    remaining: usize,
}

impl<'de> de::SeqAccess<'de> for BlobAttrTableAccessor {
    type Error = BlobSerializerError;

    fn next_element_seed<T>(&mut self, seed: T) -> Result<Option<T::Value>, Self::Error>
    where
        T: de::DeserializeSeed<'de>,
    {
        if self.current.is_null() || self.remaining == 0 {
            return Ok(None);
        }
        let len = unsafe { ubus_sys::blob_pad_len(self.current) };
        if len < size_of::<ubus_sys::blob_attr>() || len > self.remaining {
            return Err(BlobSerializerError::InvalidLength);
        }
        let current = self.current;
        self.current = unsafe { ubus_sys::blob_next(current) };
        self.remaining -= len;
        seed.deserialize(&mut BlobAttrDeserializer::from_blob_attr(current))
            .map(Some)
    }
}

struct BlobAttrEnumAccessor<'a> {
    variant: &'a str,
    value: Option<*mut ubus_sys::blob_attr>,
}

impl<'de> de::EnumAccess<'de> for BlobAttrEnumAccessor<'de> {
    type Error = BlobSerializerError;
    type Variant = BlobAttrEnumVariantAccessor;

    fn variant_seed<V>(self, seed: V) -> Result<(V::Value, Self::Variant), Self::Error>
    where
        V: de::DeserializeSeed<'de>,
    {
        let variant = seed.deserialize(self.variant.into_deserializer())?;
        Ok((variant, BlobAttrEnumVariantAccessor { value: self.value }))
    }
}

struct BlobAttrEnumVariantAccessor {
    value: Option<*mut ubus_sys::blob_attr>,
}

impl<'de> de::VariantAccess<'de> for BlobAttrEnumVariantAccessor {
    type Error = BlobSerializerError;

    fn unit_variant(self) -> Result<(), Self::Error> {
        if self.value.is_none() {
            Ok(())
        } else {
            Err(BlobSerializerError::InvalidValue)
        }
    }

    fn newtype_variant_seed<T>(self, seed: T) -> Result<T::Value, Self::Error>
    where
        T: de::DeserializeSeed<'de>,
    {
        seed.deserialize(&mut BlobAttrDeserializer::from_blob_attr(
            self.value.ok_or(BlobSerializerError::ExpectedValue)?,
        ))
    }

    fn tuple_variant<V>(self, _len: usize, _visitor: V) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        Err(BlobSerializerError::UnsupportedValueType)
    }

    fn struct_variant<V>(
        self,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error>
    where
        V: de::Visitor<'de>,
    {
        let blob_attr = self.value.ok_or(BlobSerializerError::ExpectedValue)?;
        let mut deserializer = BlobAttrDeserializer::from_blob_attr(blob_attr);
        de::Deserializer::deserialize_struct(&mut deserializer, "", fields, visitor)
    }
}
