//! A minimal zip writer: stored (uncompressed) entries, UTF-8 names, one
//! fixed modification time. Small and dependency-free for the Worker; the
//! tests read its output with the `zip` crate. Markdown is small, so no
//! compression is needed; the limits are those of classic zip (65 535
//! entries, 4 GiB), far above one person's bookmarks.

use bookmarks_core::parse_micros;

/// MS-DOS date and time of `iso` (UTC), or 1980-01-01 00:00 when it does not parse.
fn dos_time(iso: &str) -> (u16, u16) {
    let Ok(micros) = parse_micros(iso) else {
        return (0, (1 << 5) | 1);
    };
    let text = bookmarks_core::format_micros(micros);
    let num = |range: std::ops::Range<usize>| -> u16 {
        text.get(range)
            .and_then(|s| s.parse().ok())
            .unwrap_or_default()
    };
    let (year, month, day) = (num(0..4), num(5..7), num(8..10));
    let (hour, minute, second) = (num(11..13), num(14..16), num(17..19));
    let time = (hour << 11) | (minute << 5) | (second / 2);
    let date = (year.saturating_sub(1980) << 9) | (month << 5) | day;
    (time, date)
}

fn u16_le(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn u32_le(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Fields shared by the local header and the central directory entry.
fn common(out: &mut Vec<u8>, time: (u16, u16), crc: u32, size: u32, name_len: u16) {
    u16_le(out, 20); // version needed: 2.0
    u16_le(out, 1 << 11); // flags: UTF-8 names
    u16_le(out, 0); // method: stored
    u16_le(out, time.0);
    u16_le(out, time.1);
    u32_le(out, crc);
    u32_le(out, size); // compressed size
    u32_le(out, size); // uncompressed size
    u16_le(out, name_len);
    u16_le(out, 0); // extra field length
}

/// A zip archive of `entries` (path, bytes), all stamped with `modified`
/// (ISO 8601). `None` when the archive would pass the classic zip limits.
#[must_use]
pub fn stored(entries: &[(String, &[u8])], modified: &str) -> Option<Vec<u8>> {
    let time = dos_time(modified);
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = u32::try_from(out.len()).ok()?;
        let size = u32::try_from(data.len()).ok()?;
        let name_len = u16::try_from(name.len()).ok()?;
        let crc = crc32fast::hash(data);
        u32_le(&mut out, 0x0403_4b50);
        common(&mut out, time, crc, size, name_len);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);

        u32_le(&mut central, 0x0201_4b50);
        u16_le(&mut central, 20); // version made by
        common(&mut central, time, crc, size, name_len);
        u16_le(&mut central, 0); // comment length
        u16_le(&mut central, 0); // disk number
        u16_le(&mut central, 0); // internal attributes
        u32_le(&mut central, 0); // external attributes
        u32_le(&mut central, offset);
        central.extend_from_slice(name.as_bytes());
    }
    let count = u16::try_from(entries.len()).ok()?;
    let central_offset = u32::try_from(out.len()).ok()?;
    let central_size = u32::try_from(central.len()).ok()?;
    out.extend_from_slice(&central);
    u32_le(&mut out, 0x0605_4b50);
    u16_le(&mut out, 0); // this disk
    u16_le(&mut out, 0); // disk with the central directory
    u16_le(&mut out, count);
    u16_le(&mut out, count);
    u32_le(&mut out, central_size);
    u32_le(&mut out, central_offset);
    u16_le(&mut out, 0); // comment length
    Some(out)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read};

    use super::*;

    #[test]
    fn readable_by_the_zip_crate() {
        let files = [
            ("knowledge/index.md".to_owned(), "# Root\n".as_bytes()),
            (
                "knowledge/japan/東京-1a2b3c4.md".to_owned(),
                "日本\n".as_bytes(),
            ),
        ];
        let bytes = stored(&files, "2026-12-06T09:30:15.123Z").unwrap();
        let mut archive = ::zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert_eq!(archive.len(), 2);
        for (name, data) in &files {
            let mut entry = archive.by_name(name).unwrap();
            let mut text = Vec::new();
            entry.read_to_end(&mut text).unwrap();
            assert_eq!(&text, data);
            let t = entry.last_modified().unwrap();
            assert_eq!(
                (t.year(), t.month(), t.day(), t.hour(), t.minute()),
                (2026, 12, 6, 9, 30)
            );
        }
    }
}
