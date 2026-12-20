//! Pure-Rust EXIF and media capture-date extractor (zero external dependencies).
//!
//! Supports:
//! - JPEG (`.jpg`, `.jpeg`): APP1 `Exif\0\0` TIFF IFD0 -> `ExifIFD` (`DateTimeOriginal` `0x9003`,
//!   `DateTimeDigitized` `0x9004`, fallback `DateTime` `0x0132`).
//! - TIFF / DNG / RAW (`.dng`, `.tif`, `.tiff`, `.raw`): Direct TIFF header parsing.
//! - HEIC / MP4 / MOV (`.heic`, `.mp4`, `.mov`): Embedded `Exif\0\0` TIFF scan (HEIC) and
//!   ISO BMFF `moov` -> `mvhd` creation timestamp (seconds since 1904-01-01 UTC).
//!
//! All reads are strictly size-capped and bounds-checked so corrupt/truncated files never panic.

use std::{fs::File, io::Read, path::Path};

const MAX_HEAD_READ_BYTES: usize = 2 * 1024 * 1024; // 2 MiB head cap
const EXIF_TAG_DATE_TIME: u16 = 0x0132;
const EXIF_TAG_EXIF_IFD_POINTER: u16 = 0x8769;
const EXIF_TAG_DATE_TIME_ORIGINAL: u16 = 0x9003;
const EXIF_TAG_DATE_TIME_DIGITIZED: u16 = 0x9004;
const SECONDS_1904_TO_1970: i64 = 2_082_844_800;

/// Validated capture timestamp extracted from EXIF or ISO BMFF media metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExifDate {
    /// 4-digit year (`1970..=2100`).
    pub year: u16,
    /// Month (`1..=12`).
    pub month: u8,
    /// Day of month (`1..=31`).
    pub day: u8,
    /// Hour (`0..=23`).
    pub hour: u8,
    /// Minute (`0..=59`).
    pub minute: u8,
    /// Second (`0..=59`).
    pub second: u8,
}

impl ExifDate {
    /// Zero-padded 4-digit year string (e.g. `"2026"`).
    #[must_use]
    pub fn year_str(&self) -> String {
        format!("{:04}", self.year)
    }

    /// Zero-padded 2-digit month string (e.g. `"07"`).
    #[must_use]
    pub fn month_str(&self) -> String {
        format!("{:02}", self.month)
    }

    /// Zero-padded 2-digit day string (e.g. `"09"`).
    #[must_use]
    pub fn day_str(&self) -> String {
        format!("{:02}", self.day)
    }

    /// Compact `HHMMSS` capture time string (e.g. `"143509"`).
    #[must_use]
    pub fn time_str(&self) -> String {
        format!("{:02}{:02}{:02}", self.hour, self.minute, self.second)
    }
}

/// Returns `true` if the extension is eligible for EXIF/media capture-date extraction.
#[must_use]
pub fn is_exif_media_extension(ext: Option<&str>) -> bool {
    let Some(e) = ext else {
        return false;
    };
    matches!(
        e.trim()
            .trim_start_matches('.')
            .to_ascii_lowercase()
            .as_str(),
        "jpg" | "jpeg" | "tif" | "tiff" | "dng" | "raw" | "heic" | "heif" | "mp4" | "mov"
    )
}

/// Extracts a capture timestamp from a photo/video file on disk.
/// Returns `None` cleanly if the file has no valid EXIF/media date, is unreadable, or corrupt.
#[must_use]
pub fn extract_exif_date(path: &Path, extension: Option<&str>) -> Option<ExifDate> {
    if !is_exif_media_extension(extension) {
        return None;
    }
    let mut file = File::open(path).ok()?;
    let mut buf = Vec::new();
    file.by_ref()
        .take(MAX_HEAD_READ_BYTES as u64)
        .read_to_end(&mut buf)
        .ok()?;
    let ext_lower = extension
        .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
        .unwrap_or_default();
    extract_exif_date_from_bytes(&buf, &ext_lower)
}

/// Parses EXIF or ISO BMFF capture date from an in-memory byte slice.
#[must_use]
pub fn extract_exif_date_from_bytes(bytes: &[u8], ext_lower: &str) -> Option<ExifDate> {
    match ext_lower {
        "jpg" | "jpeg" => parse_jpeg_exif(bytes),
        "tif" | "tiff" | "dng" | "raw" => parse_tiff_exif(bytes),
        "heic" | "heif" => scan_embedded_exif_header(bytes).or_else(|| parse_bmff_mvhd_date(bytes)),
        "mp4" | "mov" => parse_bmff_mvhd_date(bytes),
        _ => None,
    }
}

/// Parses JPEG APP1 (`0xFF 0xE1`) segments for `"Exif\0\0"` TIFF payloads.
fn parse_jpeg_exif(bytes: &[u8]) -> Option<ExifDate> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut pos = 2usize;
    while pos + 4 <= bytes.len() {
        if bytes[pos] != 0xFF {
            pos += 1;
            continue;
        }
        // Skip padding 0xFF bytes.
        while pos < bytes.len() && bytes[pos] == 0xFF {
            pos += 1;
        }
        if pos >= bytes.len() {
            break;
        }
        let marker = bytes[pos];
        pos += 1;
        // Start of Scan (0xDA) or End of Image (0xD9): metadata segments finished.
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        // Standalone markers without length field (RST0..7, SOI, TEM).
        if matches!(marker, 0x01 | 0xD0..=0xD8) {
            continue;
        }
        let len_hi = *bytes.get(pos)?;
        let len_lo = *bytes.get(pos + 1)?;
        let seg_len = u16::from_be_bytes([len_hi, len_lo]) as usize;
        if seg_len < 2 {
            break;
        }
        let seg_start = pos + 2;
        let seg_end = pos.checked_add(seg_len)?;
        if seg_end > bytes.len() {
            break;
        }
        if marker == 0xE1 {
            let payload = &bytes[seg_start..seg_end];
            if let Some(tiff) = payload.strip_prefix(b"Exif\0\0")
                && let Some(dt) = parse_tiff_exif(tiff)
            {
                return Some(dt);
            }
        }
        pos = seg_end;
    }
    None
}

/// Scans an HEIC/HEIF container head for an embedded `Exif\0\0` TIFF block.
fn scan_embedded_exif_header(bytes: &[u8]) -> Option<ExifDate> {
    let needle = b"Exif\0\0";
    let mut start = 0usize;
    while start + needle.len() + 8 <= bytes.len() {
        let rel = bytes[start..]
            .windows(needle.len())
            .position(|w| w == needle)?;
        let tiff_start = start + rel + needle.len();
        if let Some(dt) = parse_tiff_exif(&bytes[tiff_start..]) {
            return Some(dt);
        }
        start = tiff_start;
    }
    None
}

/// Parses a TIFF byte block (little-endian `II` or big-endian `MM`) for EXIF capture dates.
fn parse_tiff_exif(tiff: &[u8]) -> Option<ExifDate> {
    if tiff.len() < 8 {
        return None;
    }
    let little_endian = match &tiff[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    if read_u16(tiff, 2, little_endian)? != 0x002A {
        return None;
    }
    let ifd0_offset = read_u32(tiff, 4, little_endian)? as usize;

    let (ifd0_date, exif_ifd_offset) = scan_ifd(tiff, ifd0_offset, little_endian)?;
    if let Some(exif_off) = exif_ifd_offset
        && let Some((exif_date, _)) = scan_ifd(tiff, exif_off, little_endian)
        && exif_date.is_some()
    {
        return exif_date;
    }
    ifd0_date
}

/// Scans one TIFF IFD and returns `(best_date_found, optional_exif_sub_ifd_offset)`.
fn scan_ifd(tiff: &[u8], ifd_offset: usize, le: bool) -> Option<(Option<ExifDate>, Option<usize>)> {
    let count = read_u16(tiff, ifd_offset, le)? as usize;
    if count > 512 {
        return None;
    }
    let mut best_priority = 0u8;
    let mut best_date: Option<ExifDate> = None;
    let mut exif_sub_offset: Option<usize> = None;

    for i in 0..count {
        let entry_off = ifd_offset.checked_add(2)?.checked_add(i.checked_mul(12)?)?;
        if entry_off.checked_add(12)? > tiff.len() {
            break;
        }
        let tag = read_u16(tiff, entry_off, le)?;
        let field_type = read_u16(tiff, entry_off + 2, le)?;
        let num_values = read_u32(tiff, entry_off + 4, le)? as usize;

        if tag == EXIF_TAG_EXIF_IFD_POINTER && field_type == 4 && num_values >= 1 {
            exif_sub_offset = Some(read_u32(tiff, entry_off + 8, le)? as usize);
            continue;
        }

        let prio = match tag {
            EXIF_TAG_DATE_TIME_ORIGINAL => 3,
            EXIF_TAG_DATE_TIME_DIGITIZED => 2,
            EXIF_TAG_DATE_TIME => 1,
            _ => 0,
        };
        if prio == 0 || prio <= best_priority || field_type != 2 || num_values < 19 {
            continue;
        }
        let str_off = if num_values <= 4 {
            entry_off + 8
        } else {
            read_u32(tiff, entry_off + 8, le)? as usize
        };
        let end = str_off.checked_add(num_values.min(32))?;
        let raw_ascii = tiff.get(str_off..end)?;
        if let Some(parsed) = parse_exif_datetime_ascii(raw_ascii) {
            best_priority = prio;
            best_date = Some(parsed);
        }
    }
    Some((best_date, exif_sub_offset))
}

/// Parses EXIF ASCII `"YYYY:MM:DD HH:MM:SS"` (also accepts `-` date separators).
fn parse_exif_datetime_ascii(raw: &[u8]) -> Option<ExifDate> {
    let s = std::str::from_utf8(raw).ok()?.trim_matches('\0').trim();
    if s.len() < 19 {
        return None;
    }
    let b = s.as_bytes();
    if !matches!(b[4], b':' | b'-')
        || !matches!(b[7], b':' | b'-')
        || !matches!(b[10], b' ' | b'T')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let year: u16 = s.get(0..4)?.parse().ok()?;
    let month: u8 = s.get(5..7)?.parse().ok()?;
    let day: u8 = s.get(8..10)?.parse().ok()?;
    let hour: u8 = s.get(11..13)?.parse().ok()?;
    let minute: u8 = s.get(14..16)?.parse().ok()?;
    let second: u8 = s.get(17..19)?.parse().ok()?;

    if !(1970..=2100).contains(&year)
        || !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    Some(ExifDate {
        year,
        month,
        day,
        hour,
        minute,
        second,
    })
}

/// Reads creation timestamp from ISO BMFF (`mp4`, `mov`, `heic`) `moov` -> `mvhd` box.
fn parse_bmff_mvhd_date(bytes: &[u8]) -> Option<ExifDate> {
    let mut pos = 0usize;
    while pos + 8 <= bytes.len() {
        let size32 =
            u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                as usize;
        let box_type = &bytes[pos + 4..pos + 8];
        let header_len = if size32 == 1 {
            if pos + 16 > bytes.len() {
                break;
            }
            16
        } else {
            8
        };
        let box_len = if size32 == 1 {
            let ext = u64::from_be_bytes([
                bytes[pos + 8],
                bytes[pos + 9],
                bytes[pos + 10],
                bytes[pos + 11],
                bytes[pos + 12],
                bytes[pos + 13],
                bytes[pos + 14],
                bytes[pos + 15],
            ]);
            usize::try_from(ext).ok()?
        } else if size32 == 0 {
            bytes.len() - pos
        } else {
            size32
        };
        if box_len < header_len {
            break;
        }
        let body_start = pos + header_len;
        let body_end = pos.checked_add(box_len)?.min(bytes.len());
        if box_type == b"moov" {
            return parse_bmff_mvhd_date(&bytes[body_start..body_end]);
        }
        if box_type == b"mvhd" {
            let body = &bytes[body_start..body_end];
            let version = *body.first()?;
            let secs_since_1904: i64 = if version == 0 && body.len() >= 8 {
                i64::from(u32::from_be_bytes([body[4], body[5], body[6], body[7]]))
            } else if version == 1 && body.len() >= 12 {
                let raw = u64::from_be_bytes([
                    body[4], body[5], body[6], body[7], body[8], body[9], body[10], body[11],
                ]);
                i64::try_from(raw).ok()?
            } else {
                return None;
            };
            let unix_secs = secs_since_1904.checked_sub(SECONDS_1904_TO_1970)?;
            return unix_secs_to_exif_date(unix_secs);
        }
        pos = pos.checked_add(box_len)?;
    }
    None
}

fn unix_secs_to_exif_date(unix_secs: i64) -> Option<ExifDate> {
    if unix_secs <= 0 {
        return None;
    }
    let dt = time::OffsetDateTime::from_unix_timestamp(unix_secs).ok()?;
    let year = u16::try_from(dt.year()).ok()?;
    if !(1970..=2100).contains(&year) {
        return None;
    }
    Some(ExifDate {
        year,
        month: dt.month() as u8,
        day: dt.day(),
        hour: dt.hour(),
        minute: dt.minute(),
        second: dt.second(),
    })
}

fn read_u16(bytes: &[u8], off: usize, le: bool) -> Option<u16> {
    let slice = bytes.get(off..off.checked_add(2)?)?;
    Some(if le {
        u16::from_le_bytes([slice[0], slice[1]])
    } else {
        u16::from_be_bytes([slice[0], slice[1]])
    })
}

fn read_u32(bytes: &[u8], off: usize, le: bool) -> Option<u32> {
    let slice = bytes.get(off..off.checked_add(4)?)?;
    Some(if le {
        u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])
    } else {
        u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Constructs a minimal valid JPEG containing an APP1 EXIF `DateTimeOriginal` tag.
    fn build_sample_jpeg(datetime: &[u8; 20], little_endian: bool) -> Vec<u8> {
        let mut tiff = Vec::new();
        let put_u16 = |buf: &mut Vec<u8>, v: u16| {
            buf.extend_from_slice(&if little_endian {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            });
        };
        let put_u32 = |buf: &mut Vec<u8>, v: u32| {
            buf.extend_from_slice(&if little_endian {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            });
        };

        // Header (8 bytes): II/MM + 0x002A + IFD0 offset (8)
        tiff.extend_from_slice(if little_endian { b"II" } else { b"MM" });
        put_u16(&mut tiff, 0x002A);
        put_u32(&mut tiff, 8);

        // IFD0 at offset 8: 1 entry (ExifIFD pointer at offset 26)
        put_u16(&mut tiff, 1);
        put_u16(&mut tiff, EXIF_TAG_EXIF_IFD_POINTER);
        put_u16(&mut tiff, 4); // LONG
        put_u32(&mut tiff, 1);
        put_u32(&mut tiff, 26);
        put_u32(&mut tiff, 0); // next IFD

        // ExifIFD at offset 26: 1 entry (DateTimeOriginal pointing to offset 44)
        put_u16(&mut tiff, 1);
        put_u16(&mut tiff, EXIF_TAG_DATE_TIME_ORIGINAL);
        put_u16(&mut tiff, 2); // ASCII
        put_u32(&mut tiff, 20);
        put_u32(&mut tiff, 44);
        put_u32(&mut tiff, 0);

        // ASCII value at offset 44
        tiff.extend_from_slice(datetime);

        let mut app1 = Vec::new();
        app1.extend_from_slice(b"Exif\0\0");
        app1.extend_from_slice(&tiff);
        let seg_len = (app1.len() + 2) as u16;

        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpeg.extend_from_slice(&seg_len.to_be_bytes());
        jpeg.extend_from_slice(&app1);
        jpeg.extend_from_slice(&[0xFF, 0xD9]);
        jpeg
    }

    #[test]
    fn extracts_jpeg_exif_little_and_big_endian() {
        let jpg_le = build_sample_jpeg(b"2026:07:14 15:32:09\0", true);
        let dt_le = extract_exif_date_from_bytes(&jpg_le, "jpg");
        assert_eq!(
            dt_le,
            Some(ExifDate {
                year: 2026,
                month: 7,
                day: 14,
                hour: 15,
                minute: 32,
                second: 9,
            })
        );

        let jpg_be = build_sample_jpeg(b"2025:12:03 08:05:44\0", false);
        let dt_be = extract_exif_date_from_bytes(&jpg_be, "jpeg");
        assert_eq!(
            dt_be,
            Some(ExifDate {
                year: 2025,
                month: 12,
                day: 3,
                hour: 8,
                minute: 5,
                second: 44,
            })
        );
    }

    #[test]
    fn extracts_mp4_mvhd_creation_date_and_rejects_corrupt() {
        // 2026-08-21 12:00:00 UTC -> unix 1787313600
        let unix_secs: i64 = 1_787_313_600;
        let mp4_epoch = (unix_secs + SECONDS_1904_TO_1970) as u32;
        let mut mvhd = vec![0u8; 24];
        mvhd[0..4].copy_from_slice(&(24u32).to_be_bytes());
        mvhd[4..8].copy_from_slice(b"mvhd");
        // version 0, flags 0 at [8..12], creation_time at [12..16]
        mvhd[12..16].copy_from_slice(&mp4_epoch.to_be_bytes());

        let mut moov = Vec::new();
        moov.extend_from_slice(&((8 + mvhd.len()) as u32).to_be_bytes());
        moov.extend_from_slice(b"moov");
        moov.extend_from_slice(&mvhd);

        let dt = extract_exif_date_from_bytes(&moov, "mp4");
        assert_eq!(dt.map(|d| (d.year, d.month, d.day)), Some((2026, 8, 21)));

        // Corrupt / empty / zeroed dates must return None without panicking.
        assert!(extract_exif_date_from_bytes(&[], "jpg").is_none());
        let zeroed = build_sample_jpeg(b"0000:00:00 00:00:00\0", true);
        assert!(extract_exif_date_from_bytes(&zeroed, "jpg").is_none());
    }
}
