//! Reads the numbers in a file of a tracker for the PC.

/// The file ends too soon.
#[derive(Debug)]
pub struct End;

pub struct Reader<'a> {
    pub data: &'a [u8],
    pub at: usize,
}

impl<'a> Reader<'a> {
    pub fn seek(&mut self, at: usize) -> &mut Self {
        self.at = at;
        self
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], End> {
        let part = self.at.checked_add(n).and_then(|end| self.data.get(self.at..end)).ok_or(End)?;
        self.at += n;
        Ok(part)
    }

    /// What there is of the next `n` bytes.
    pub fn most(&mut self, n: usize) -> &'a [u8] {
        let from = self.at.min(self.data.len());
        let end = from.saturating_add(n).min(self.data.len());
        self.at = end;
        &self.data[from..end]
    }

    pub fn skip(&mut self, n: usize) -> &mut Self {
        self.at += n;
        self
    }

    pub fn byte(&mut self) -> Result<u8, End> {
        Ok(self.take(1)?[0])
    }

    pub fn word(&mut self) -> Result<u16, End> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    pub fn long(&mut self) -> Result<u32, End> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    pub fn text(&mut self, n: usize) -> Result<String, End> {
        Ok(text(self.take(n)?))
    }
}

/// Text in the letters of DOS, as far as it goes.
pub fn text(b: &[u8]) -> String {
    const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}";
    let high: Vec<char> = HIGH.chars().collect();
    let end = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    let s: String = b[..end].iter().map(|&c| if c < 32 { ' ' } else if c < 128 { c as char } else { high[usize::from(c) - 128] }).collect();
    s.trim_end().to_owned()
}
