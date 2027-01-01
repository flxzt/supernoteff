#![deny(missing_docs)]
#![deny(unsafe_code)]

//! Experimental Supernote file parser.

// Modules
pub(crate) mod context;
pub(crate) mod error;
/// Supernote '.note' note parsing.
pub mod note;

// Re-Exports
pub use error::{SnParseErr, SnParseErrKind};

// Imports
use context::Context;
use core::array::TryFromSliceError;
use core::iter;

/// The size of the Supernote A6X2 (Nomad) screen in px.
pub const A6X2_SIZE_PX: (u16, u16) = (1404, 1872);
/// The DPI of the Supernote A6X2 screen.
pub const A6X2_DPI: f64 = 300.;
/// The resolution of pressures on the Supernote A6X2.
pub const A6X2_PRESSURE_RES: u16 = 4096;

/// The size of the Supernote A5X2 (Manta) screen in px.
pub const A5X2_SIZE_PX: (u16, u16) = (1920, 2560);
/// The DPI of the Supernote A5X2 screen.
pub const A5X2_DPI: f64 = 300.;
/// The resolution of pressures on the Supernote A5X2.
pub const A5X2_PRESSURE_RES: u16 = 4096;

pub(crate) trait Parse<'input>
where
    Self: Sized,
{
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>>;
}

impl<'input> Parse<'input> for u8 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let val = *ctx.get_bytes(ctx.pos())?;
        ctx.pos_incr(0x01)?;
        Ok(val)
    }
}

impl<'input> Parse<'input> for i8 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let val = *ctx.get_bytes(ctx.pos())? as i8;
        ctx.pos_incr(0x01)?;
        Ok(val)
    }
}

impl<'input> Parse<'input> for u16 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let start = ctx.pos();
        let range = start..start.checked_add(0x02).ok_or(SnParseErr::oob(start))?;
        let val = ctx
            .get_bytes(range)?
            .try_into()
            .map_err(|src: TryFromSliceError| SnParseErr::from_kind(start, src))?;
        ctx.pos_incr(0x02)?;
        Ok(u16::from_le_bytes(val))
    }
}

impl<'input> Parse<'input> for i16 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let start = ctx.pos();
        let range = start..start.checked_add(0x02).ok_or(SnParseErr::oob(start))?;
        let val = ctx
            .get_bytes(range)?
            .try_into()
            .map_err(|src: TryFromSliceError| SnParseErr::from_kind(start, src))?;
        ctx.pos_incr(0x02)?;
        Ok(i16::from_le_bytes(val))
    }
}

impl<'input> Parse<'input> for u32 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let start = ctx.pos();
        let range = start..start.checked_add(0x04).ok_or(SnParseErr::oob(start))?;
        let val = ctx
            .get_bytes(range)?
            .try_into()
            .map_err(|src: TryFromSliceError| SnParseErr::from_kind(start, src))?;
        ctx.pos_incr(0x04)?;
        Ok(u32::from_le_bytes(val))
    }
}

impl<'input> Parse<'input> for i32 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let start = ctx.pos();
        let range = start..start.checked_add(0x04).ok_or(SnParseErr::oob(start))?;
        let val = ctx
            .get_bytes(range)?
            .try_into()
            .map_err(|src: TryFromSliceError| SnParseErr::from_kind(start, src))?;
        ctx.pos_incr(0x04)?;
        Ok(i32::from_le_bytes(val))
    }
}

impl<'input> Parse<'input> for u64 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let start = ctx.pos();
        let range = start..start.checked_add(0x08).ok_or(SnParseErr::oob(start))?;
        let val = ctx
            .get_bytes(range)?
            .try_into()
            .map_err(|src: TryFromSliceError| SnParseErr::from_kind(start, src))?;
        ctx.pos_incr(0x08)?;
        Ok(u64::from_le_bytes(val))
    }
}

impl<'input> Parse<'input> for i64 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let start = ctx.pos();
        let range = start..start.checked_add(0x08).ok_or(SnParseErr::oob(start))?;
        let val = ctx
            .get_bytes(range)?
            .try_into()
            .map_err(|src: TryFromSliceError| SnParseErr::from_kind(start, src))?;
        ctx.pos_incr(0x08)?;
        Ok(i64::from_le_bytes(val))
    }
}

impl<'input> Parse<'input> for f32 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let start = ctx.pos();
        let range = start..start.checked_add(0x04).ok_or(SnParseErr::oob(start))?;
        let val = ctx
            .get_bytes(range)?
            .try_into()
            .map_err(|src: TryFromSliceError| SnParseErr::from_kind(start, src))?;
        ctx.pos_incr(0x04)?;
        Ok(f32::from_le_bytes(val))
    }
}

impl<'input> Parse<'input> for f64 {
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let start = ctx.pos();
        let range = start..start.checked_add(0x08).ok_or(SnParseErr::oob(start))?;
        let val = ctx
            .get_bytes(range)?
            .try_into()
            .map_err(|src: TryFromSliceError| SnParseErr::from_kind(start, src))?;
        ctx.pos_incr(0x08)?;
        Ok(f64::from_le_bytes(val))
    }
}

impl<'input, T, const N: usize> Parse<'input> for [T; N]
where
    T: Parse<'input>,
{
    fn parse(ctx: &mut Context<'input>) -> Result<Self, SnParseErr<'input>> {
        let start = ctx.pos();
        (0..N)
            .into_iter()
            .map(|_| T::parse(ctx))
            .collect::<Result<Vec<T>, SnParseErr<'input>>>()?
            .try_into()
            .map_err(|_| SnParseErr::from_kind(start, SnParseErrKind::CastVecArrayError))
    }
}

/// Decode an image that is encoded with special run-length encoding.
pub fn decode_run_length_encoded_image(bytes: &[u8]) -> Vec<u8> {
    let mut bytes_iter = bytes.iter();
    let mut decoded = Vec::new();

    while let Some(&color) = bytes_iter.next()
        && let Some(&len) = bytes_iter.next()
    {
        let color = map_color(color);
        let len = match len {
            0xff => 0x4000,
            _ if len & 0x80 != 0x00 => {
                let (Some(&next_color), Some(&next_len)) = (bytes_iter.next(), bytes_iter.next())
                else {
                    break;
                };
                let next_color = map_color(next_color);
                if color == next_color {
                    1 + next_len as usize + (((len as usize & 0x7f) + 1) << 7)
                } else {
                    ((len as usize & 0x7f) + 1) << 7
                }
            }
            _ => (len as usize) + 1,
        };
        decoded.extend(iter::repeat_n(color, len));
    }
    decoded
}

fn map_color(color: u8) -> u8 {
    match color {
        0x61 => 0x00,
        0x62 => 0xff,
        0x63 => 0x9d,
        0x64 => 0xc9,
        0x65 => 0xff,
        0x66 => 0x00,
        0x67 => 0x9d,
        0x68 => 0xc9,
        _ => color,
    }
}
