use binrw::{BinRead, BinResult, BinWrite, parser, writer};
use std::{
    io::{Seek, Write},
    net::Ipv4Addr,
};

#[writer(writer, endian)]
pub fn brw_write_bitflags<BF: bitflags::Flags<Bits = B>, B>(bf: &BF) -> BinResult<()>
where
    B: binrw::BinWrite + for<'a> binrw::BinWrite<Args<'a> = ()>,
{
    bf.bits().write_options(writer, endian, ())
}

#[parser(reader, endian)]
pub fn brw_read_bool() -> BinResult<bool> {
    let value = u8::read_options(reader, endian, ())?;
    Ok(value != 0)
}

#[writer(writer, endian)]
pub fn brw_write_bool(b: &bool) -> BinResult<()> {
    if *b { 1u8 } else { 0u8 }.write_options(writer, endian, ())
}

pub fn brw_tlv_write_ipv4_addr<W: Write + Seek>(
    writer: &mut W,
    endian: binrw::Endian,
    tag: u8,
    value: &Ipv4Addr,
) -> BinResult<()> {
    [tag, 0x04].write_options(writer, endian, ())?;
    value.octets().write_options(writer, endian, ())
}

pub fn brw_tlv_write_t<W: Write + Seek, T>(
    writer: &mut W,
    endian: binrw::Endian,
    tag: u8,
    value: &T,
) -> BinResult<()>
where
    T: binrw::BinWrite + for<'a> binrw::BinWrite<Args<'a> = ()>,
{
    [tag, size_of::<T>() as u8].write_options(writer, endian, ())?;
    value.write_options(writer, endian, ())
}

pub fn brw_tlv_write_byte<W: Write + Seek>(
    writer: &mut W,
    endian: binrw::Endian,
    tag: u8,
    value: &u8,
) -> BinResult<()> {
    [tag, 0x01].write_options(writer, endian, ())?;
    value.write_options(writer, endian, ())
}

pub fn brw_tlv_write_bytes<W: Write + Seek>(
    writer: &mut W,
    endian: binrw::Endian,
    tag: u8,
    value: impl AsRef<[u8]>,
) -> BinResult<()> {
    let value = value.as_ref();
    [tag, value.len() as u8].write_options(writer, endian, ())?;
    value.write_options(writer, endian, ())
}

// pub fn brw_tlv_write_bytestr<W: Write + Seek>(
//     writer: &mut W,
//     endian: binrw::Endian,
//     tag: u8,
//     value: impl AsRef<[u8]>,
// ) -> BinResult<()> {
//     let value = value.as_ref();
//     let len = value.iter().position(|b| *b == 0).unwrap_or(value.len());
//     [tag, len as u8].write_options(writer, endian, ())?;
//     value[..len].write_options(writer, endian, ())
// }

pub fn brw_tlv_write_bitflag<BF: bitflags::Flags<Bits = B>, B, W: Write + Seek>(
    writer: &mut W,
    endian: binrw::Endian,
    tag: u8,
    bf: &BF,
) -> BinResult<()>
where
    B: binrw::BinWrite + for<'a> binrw::BinWrite<Args<'a> = ()>,
{
    [tag, size_of::<B>() as u8].write_options(writer, endian, ())?;
    brw_write_bitflags(bf, writer, endian, ())
}

pub fn brw_tlv_write_bool<W: Write + Seek>(
    writer: &mut W,
    endian: binrw::Endian,
    tag: u8,
    value: &bool,
) -> BinResult<()> {
    [tag, 0x01].write_options(writer, endian, ())?;
    if *value { 1u8 } else { 0u8 }.write_options(writer, endian, ())
}
