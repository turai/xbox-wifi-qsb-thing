use serde::{de, ser};
use std::fmt::{self, Display, Formatter, Result};

#[derive(Debug)]
pub enum BlobSerializerError {
    InvalidLength,
    ExpectedName,
    ExpectedValue,
    UnsupportedValueType,
    ExpectedArray,
    ExpectedBool,
    ExpectedInt8,
    ExpectedInt16,
    ExpectedInt32,
    ExpectedInt64,
    ExpectedDouble,
    ExpectedString,
    ExpectedTableOrString,
    NotEnoughMemory,
    InvalidName,
    InvalidValue,
    SerdeInternal(String),
}

impl Display for BlobSerializerError {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        match self {
            Self::InvalidLength => write!(f, "invalid blob attribute length"),
            Self::ExpectedName => write!(f, "expected attribute name"),
            Self::ExpectedValue => write!(f, "expected attribute value"),
            Self::UnsupportedValueType => write!(f, "unsupported value type"),
            Self::ExpectedArray => write!(f, "expected array"),
            Self::ExpectedBool => write!(f, "expected bool"),
            Self::ExpectedInt8 => write!(f, "expected i8"),
            Self::ExpectedInt16 => write!(f, "expected i16"),
            Self::ExpectedInt32 => write!(f, "expected i32"),
            Self::ExpectedInt64 => write!(f, "expected i64"),
            Self::ExpectedDouble => write!(f, "expected f64"),
            Self::ExpectedString => write!(f, "expected string"),
            Self::ExpectedTableOrString => write!(f, "expected table or string"),
            Self::NotEnoughMemory => write!(f, "not enough memory"),
            Self::InvalidName => write!(f, "invalid attribute name"),
            Self::InvalidValue => write!(f, "invalid attribute value"),
            Self::SerdeInternal(err) => write!(f, "serde error: {}", err),
        }
    }
}

impl std::error::Error for BlobSerializerError {}

impl de::Error for BlobSerializerError {
    fn custom<T>(msg: T) -> Self
    where
        T: fmt::Display,
    {
        Self::SerdeInternal(msg.to_string())
    }
}

impl ser::Error for BlobSerializerError {
    fn custom<T>(msg: T) -> Self
    where
        T: Display,
    {
        Self::SerdeInternal(msg.to_string())
    }
}
