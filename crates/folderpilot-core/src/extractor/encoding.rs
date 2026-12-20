//! Encoding detection (UTF-8, UTF-16 BOM, CP949/EUC-KR via `chardetng` + `encoding_rs`).

use chardetng::EncodingDetector;
use encoding_rs::{EUC_KR, UTF_16BE, UTF_16LE};

/// Decoded text buffer paired with the detected encoding label.
#[derive(Debug, Clone)]
pub struct DecodedText {
    /// Decoded UTF-8 string.
    pub text: String,
    /// Detected encoding label (e.g. `"UTF-8"`, `"EUC-KR"`, `"UTF-16LE"`).
    pub encoding: String,
}

/// Returns `true` when raw bytes appear to be binary (e.g. disguised executable or image).
#[must_use]
pub fn looks_like_binary(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
        return false;
    }
    // UTF-16/UTF-32 BOM files legitimately contain NUL bytes.
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return false;
    }
    let sample = &bytes[..bytes.len().min(4096)];
    let nul_count = sample.iter().filter(|&&b| b == 0).count();
    nul_count * 10 > sample.len()
}

/// Decodes raw bytes to UTF-8, prioritizing BOM and valid UTF-8 before statistical detection.
#[must_use]
pub fn decode_bytes(bytes: &[u8]) -> Option<DecodedText> {
    if bytes.is_empty() {
        return Some(DecodedText {
            text: String::new(),
            encoding: "UTF-8".to_string(),
        });
    }

    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        let text = String::from_utf8_lossy(rest).into_owned();
        return Some(DecodedText {
            text,
            encoding: "UTF-8-BOM".to_string(),
        });
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let (decoded, _, _) = UTF_16LE.decode(rest);
        return Some(DecodedText {
            text: decoded.into_owned(),
            encoding: "UTF-16LE".to_string(),
        });
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let (decoded, _, _) = UTF_16BE.decode(rest);
        return Some(DecodedText {
            text: decoded.into_owned(),
            encoding: "UTF-16BE".to_string(),
        });
    }

    if looks_like_binary(bytes) {
        return None;
    }

    if let Ok(valid) = std::str::from_utf8(bytes) {
        return Some(DecodedText {
            text: valid.to_string(),
            encoding: "UTF-8".to_string(),
        });
    }

    // Use Korean-friendly hint via chardetng (handles CP949 / EUC-KR gracefully).
    let mut detector = EncodingDetector::new();
    detector.feed(bytes, true);
    let guessed = detector.guess(None, true);

    // For short Korean CP949/EUC-KR buffers, `chardetng` occasionally picks legacy ISO-8859/Windows-1252.
    let chosen = if guessed == encoding_rs::WINDOWS_1252 {
        let (kr_text, _, had_errors) = EUC_KR.decode(bytes);
        if !had_errors
            && kr_text
                .chars()
                .any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c))
        {
            return Some(DecodedText {
                text: kr_text.into_owned(),
                encoding: EUC_KR.name().to_string(),
            });
        }
        guessed
    } else {
        guessed
    };

    let (decoded, _, _) = chosen.decode(bytes);
    Some(DecodedText {
        text: decoded.into_owned(),
        encoding: chosen.name().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf8_utf16_and_cp949_korean() {
        let utf8 = "임베디드 리눅스 드라이버".as_bytes();
        let d1 = decode_bytes(utf8);
        assert_eq!(d1.as_ref().map(|d| d.encoding.as_str()), Some("UTF-8"));
        assert_eq!(
            d1.as_ref().map(|d| d.text.as_str()),
            Some("임베디드 리눅스 드라이버")
        );

        let (cp949_bytes, _, _) = EUC_KR.encode("하드웨어 회로 설계 문서");
        let d2 = decode_bytes(&cp949_bytes);
        assert!(d2.is_some());
        if let Some(decoded) = d2 {
            assert!(decoded.text.contains("하드웨어"));
        }

        let mut utf16 = vec![0xFF, 0xFE];
        for unit in "Hello".encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        let d3 = decode_bytes(&utf16);
        assert_eq!(d3.as_ref().map(|d| d.text.as_str()), Some("Hello"));
    }

    #[test]
    fn rejects_binary_disguised_as_text() {
        let binary = vec![0u8, 1, 2, 0, 0, 3, 0, 0, 4, 0];
        assert!(looks_like_binary(&binary));
        assert!(decode_bytes(&binary).is_none());
    }
}
