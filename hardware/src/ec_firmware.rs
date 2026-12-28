//! What the EC's version, chip and board commands answer, apart from `ec` so
//! the decoding is testable without an EC.

use frameguin_contract::{EcBuild, EcChip, EcCopy};

use crate::build_info;

/// `EC_CMD_GET_CHIP_INFO`.
pub(crate) const CHIP_INFO_COMMAND: u16 = 0x0005;
/// `EC_CMD_GET_BOARD_VERSION`.
pub(crate) const BOARD_VERSION_COMMAND: u16 = 0x0006;

const STRING_LEN: usize = 32;

/// `ec_response_get_version`. A copy the EC could not read, or that holds no
/// firmware, is an empty string.
pub struct RawVersions {
    pub ro: [u8; STRING_LEN],
    pub rw: [u8; STRING_LEN],
    /// The EC's `ec_image`.
    pub running: u32,
}

pub(crate) fn copy(image: u32) -> Option<EcCopy> {
    match image {
        1 => Some(EcCopy::Ro),
        2 => Some(EcCopy::Rw),
        _ => None,
    }
}

pub(crate) fn text(raw: &[u8]) -> Option<String> {
    let text = raw.split(|byte| *byte == 0).next()?;
    let text = std::str::from_utf8(text).ok()?;
    (!text.is_empty()).then(|| text.to_owned())
}

pub(crate) fn build(info: &str) -> Option<EcBuild> {
    let build = build_info::parse(info);
    (!build.built.is_empty()).then_some(EcBuild {
        built: build.built,
        builder: build.builder,
    })
}

pub(crate) fn chip(raw: &[u8]) -> Option<EcChip> {
    let mut fields = raw.chunks(STRING_LEN).map(text);
    Some(EcChip {
        maker: fields.next()??,
        model: fields.next()??,
    })
}

pub(crate) fn board_revision(raw: &[u8]) -> Option<u16> {
    raw.first_chunk().map(|bytes| u16::from_le_bytes(*bytes))
}

#[cfg(test)]
mod tests {
    use frameguin_contract::EcCopy;

    use super::{STRING_LEN, board_revision, build, chip, copy, text};

    #[test]
    fn only_the_two_copies_these_boards_have_are_named() {
        assert_eq!(copy(1), Some(EcCopy::Ro));
        assert_eq!(copy(2), Some(EcCopy::Rw));
        assert_eq!(copy(0), None);
        assert_eq!(copy(3), None);
    }

    #[test]
    fn a_version_ends_at_its_terminator() {
        assert_eq!(
            text(b"sakura-3.0.4-34ebc93\0stale"),
            Some("sakura-3.0.4-34ebc93".to_owned())
        );
        assert_eq!(text(&[b'a'; STRING_LEN]), Some("a".repeat(STRING_LEN)));
    }

    #[test]
    fn an_unread_or_erased_version_is_none() {
        assert_eq!(text(&[0; STRING_LEN]), None);
        assert_eq!(text(&[0xff; STRING_LEN]), None);
    }

    #[test]
    fn a_build_string_without_a_stamp_is_no_build() {
        assert_eq!(build("sakura-3.0.4-34ebc93"), None);
        assert_eq!(build(""), None);
    }

    #[test]
    fn a_chip_lacking_either_name_is_none() {
        let mut raw = [0; STRING_LEN * 3];
        raw[..7].copy_from_slice(b"Nuvoton");
        assert_eq!(chip(&raw), None);
        assert_eq!(chip(b"Nuvoton"), None);
    }

    #[test]
    fn a_board_revision_is_two_little_endian_bytes() {
        assert_eq!(board_revision(&[0x0c, 0x01]), Some(0x010c));
        assert_eq!(board_revision(&[12]), None);
    }
}
