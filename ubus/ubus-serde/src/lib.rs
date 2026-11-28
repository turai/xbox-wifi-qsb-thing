#![feature(str_as_str)]

mod de;
mod error;
mod ser;

pub use de::{from_blob_attr, from_blob_attr_and_tag};
pub use ser::{BlobBufWrapper, to_blob_buf};
