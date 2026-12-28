//! Minimal bounded TIFF/EXIF readout. No IFD recursion, GPS, thumbnails or writes.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Exif(pub Vec<(&'static str, String)>);
struct Tiff<'a> {
    data: &'a [u8],
    little: bool,
}
impl Tiff<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        let v = self.data.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(if self.little {
            u16::from_le_bytes(v)
        } else {
            u16::from_be_bytes(v)
        })
    }
    fn u32(&self, at: usize) -> Option<u32> {
        let v = self.data.get(at..at.checked_add(4)?)?.try_into().ok()?;
        Some(if self.little {
            u32::from_le_bytes(v)
        } else {
            u32::from_be_bytes(v)
        })
    }
    fn values(&self, at: usize) -> Option<(u16, u32, usize)> {
        let kind = self.u16(at + 2)?;
        let count = self.u32(at + 4)?;
        let unit = match kind {
            2 => 1,
            3 => 2,
            4 => 4,
            5 => 8,
            _ => return None,
        };
        let len = (count as usize).checked_mul(unit)?;
        if len == 0 || len > 1024 {
            return None;
        }
        let offset = if len <= 4 {
            at + 8
        } else {
            self.u32(at + 8)? as usize
        };
        self.data.get(offset..offset.checked_add(len)?)?;
        Some((kind, count, offset))
    }
    fn show(&self, at: usize) -> Option<String> {
        let (kind, n, offset) = self.values(at)?;
        match kind {
            2 => {
                let text = String::from_utf8_lossy(self.data.get(offset..offset + n as usize)?)
                    .trim_matches('\0')
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(160)
                    .collect::<String>();
                if text.is_empty() { None } else { Some(text) }
            }
            3 => Some(self.u16(offset)?.to_string()),
            4 => Some(self.u32(offset)?.to_string()),
            5 => {
                let num = self.u32(offset)?;
                let den = self.u32(offset + 4)?;
                if den == 0 {
                    None
                } else {
                    Some(format!(
                        "{:.3} ({num}/{den})",
                        f64::from(num) / f64::from(den)
                    ))
                }
            }
            _ => None,
        }
    }
    fn read_ifd(&self, at: usize, tags: &[(u16, &'static str)], out: &mut Exif) -> Option<usize> {
        let count = usize::from(self.u16(at)?.min(512));
        let mut exif = None;
        for i in 0..count {
            let pos = at.checked_add(2usize.checked_add(i.checked_mul(12)?)?)?;
            if self.data.get(pos..pos.checked_add(12)?).is_none() {
                break;
            }
            let tag = self.u16(pos)?;
            if tag == 0x8769 && self.u16(pos + 2) == Some(4) && self.u32(pos + 4) == Some(1) {
                exif = self.u32(pos + 8).map(|x| x as usize);
            }
            if let Some((_, label)) = tags.iter().find(|(id, _)| *id == tag)
                && let Some(value) = self.show(pos)
            {
                out.0.push((label, value));
            }
        }
        exif
    }
}
pub fn parse(bytes: &[u8]) -> Exif {
    let bytes = bytes.strip_prefix(b"Exif\0\0").unwrap_or(bytes);
    let little = match bytes.get(..2) {
        Some(b"II") => true,
        Some(b"MM") => false,
        _ => return Exif::default(),
    };
    let t = Tiff {
        data: bytes,
        little,
    };
    let mut result = Exif::default();
    if t.u16(2) != Some(42) {
        return result;
    }
    if let Some(offset) = t.u32(4) {
        let fields = [
            (0x010f, "Camera make"),
            (0x0110, "Camera model"),
            (0x0112, "Orientation"),
            (0x0131, "Software"),
            (0x0132, "Modified"),
        ];
        if let Some(exif) = t.read_ifd(offset as usize, &fields, &mut result) {
            let fields = [
                (0x9003, "Date taken"),
                (0x829a, "Exposure seconds"),
                (0x829d, "F-number"),
                (0x8827, "ISO"),
                (0x920a, "Focal length mm"),
                (0xa434, "Lens model"),
            ];
            t.read_ifd(exif, &fields, &mut result);
        }
    }
    result
}
#[cfg(test)]
mod tests {
    #[test]
    fn bounded_exif() {
        let bytes = b"II\x2a\0\x08\0\0\0\x01\0\x0f\x01\x02\0\x04\0\0\0CAM\0\0\0\0\0";
        assert_eq!(super::parse(bytes).0, vec![("Camera make", "CAM".into())]);
        for end in 0..bytes.len() {
            let _ = super::parse(&bytes[..end]);
        }
        assert!(super::parse(b"II\x2a\0\xff\xff\xff\xff").0.is_empty());
    }
}
