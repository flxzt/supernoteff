// Imports
use crate::{SnParseErr, SnParseErrKind};
use core::fmt::Debug;
use core::slice::SliceIndex;

pub(crate) struct Context<'input> {
    bytes: &'input [u8],
    pos: usize,
}

impl<'input> Debug for Context<'input> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("bytes", &format_args!("[..;{}]", self.bytes.len()))
            .field("pos", &format_args!("0x{:x}", self.pos))
            .finish()
    }
}

impl<'input> Context<'input> {
    pub(crate) fn new(bytes: &'input [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    pub(crate) fn bytes_len(&self) -> usize {
        self.bytes.len()
    }

    pub(crate) fn get_bytes<I: SliceIndex<[u8]>>(
        &self,
        index: I,
    ) -> Result<&'input <I as SliceIndex<[u8]>>::Output, SnParseErr<'input>> {
        self.bytes.get(index).ok_or(SnParseErr::oob(self.pos))
    }

    pub(crate) fn pos(&self) -> usize {
        self.pos
    }

    pub(crate) fn set_pos(&mut self, pos: usize) -> Result<usize, SnParseErr<'input>> {
        if pos > self.bytes_len() {
            return Err(SnParseErr::oob(self.pos));
        }
        self.pos = pos;
        Ok(pos)
    }

    pub(crate) fn pos_incr(&mut self, incr: usize) -> Result<usize, SnParseErr<'input>> {
        let pos = self
            .pos
            .checked_add(incr)
            .ok_or(SnParseErr::oob(self.pos))?;
        if pos > self.bytes_len() {
            return Err(SnParseErr::oob(self.pos));
        }
        self.pos = pos;
        Ok(self.pos)
    }

    pub(crate) fn ascii_peek(&mut self) -> Option<char> {
        self.get_bytes(self.pos()).map(|c| *c as char).ok()
    }

    pub(crate) fn ascii_next(&mut self) -> Result<char, SnParseErr<'input>> {
        let c = *self.get_bytes(self.pos())? as char;
        self.pos_incr(0x01)?;
        Ok(c)
    }

    pub(crate) fn parse_str(&mut self, len: usize) -> Result<&'input str, SnParseErr<'input>> {
        let start = self.pos();
        let range = start..start.checked_add(len).ok_or(SnParseErr::oob(start))?;
        let s = str::from_utf8(self.get_bytes(range)?)
            .map_err(|src| SnParseErr::from_kind(start, src))?;
        self.pos_incr(len)?;
        Ok(s.trim_end_matches('\0'))
    }

    pub(crate) fn parse_key_value(
        &mut self,
    ) -> Result<(&'input str, &'input str), SnParseErr<'input>> {
        let peek = self.ascii_peek().ok_or(SnParseErr::oob(self.pos()))?;
        if peek != '<' {
            return Err(SnParseErr::from_kind(
                self.pos(),
                SnParseErrKind::KeyValueError(format!("Expected '<', found '{peek}'",)),
            ));
        }
        self.ascii_next()?;
        let start = self.pos();
        while let Some(peek) = self.ascii_peek()
            && peek != ':'
        {
            self.ascii_next()?;
        }
        let key = str::from_utf8(self.get_bytes(start..self.pos())?)
            .map_err(|src| SnParseErr::from_kind(start, src))?;
        self.ascii_next()?;
        let start = self.pos();
        while let Some(peek) = self.ascii_peek()
            && peek != '>'
        {
            self.ascii_next()?;
        }
        let val = str::from_utf8(self.get_bytes(start..self.pos())?)
            .map_err(|src| SnParseErr::from_kind(start, src))?;
        self.ascii_next()?;
        Ok((key, val))
    }
}
