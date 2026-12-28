//! The rows the EC's firmware is shown in, and the words for their values.

use frameguin_contract::{EcBuild, EcChip, EcCopy, EcFirmware};

use crate::date::spelled;
use crate::words::UNAVAILABLE;

pub struct Row {
    pub title: &'static str,
    pub value: String,
    pub note: Option<String>,
}

impl Row {
    fn new(title: &'static str, value: Option<String>) -> Self {
        Self {
            title,
            value: value.unwrap_or_else(|| UNAVAILABLE.to_owned()),
            note: None,
        }
    }
}

/// The copy that is not running has a row unless its version is known to be
/// the running one's.
#[must_use]
pub fn rows(firmware: &EcFirmware) -> Vec<Row> {
    let ro = Row::new("RO version", firmware.ro_version.clone());
    let rw = Row::new("RW version", firmware.rw_version.clone());
    let built = built(firmware.build.as_ref());
    let same = firmware.ro_version.is_some() && firmware.ro_version == firmware.rw_version;

    let mut rows = vec![Row::new(
        "Running copy",
        firmware.running.map(|copy| copy_name(copy).to_owned()),
    )];
    if let Some(copy) = firmware.running {
        let (own, other) = match copy {
            EcCopy::Ro => (ro, rw),
            EcCopy::Rw => (rw, ro),
        };
        let version = Row {
            title: "Version",
            ..own
        };
        rows.extend([version, built]);
        rows.extend((!same).then_some(other));
    } else {
        rows.extend([ro, rw, built]);
    }
    rows.extend([
        Row::new("Chip", firmware.chip.as_ref().map(chip_name)),
        Row::new(
            "Board revision",
            firmware.board_revision.map(|revision| revision.to_string()),
        ),
    ]);
    rows
}

fn copy_name(copy: EcCopy) -> &'static str {
    match copy {
        EcCopy::Ro => "RO",
        EcCopy::Rw => "RW",
    }
}

fn built(build: Option<&EcBuild>) -> Row {
    Row {
        note: build.map(|build| build.builder.clone()),
        ..Row::new("Built", build.map(|build| spelled(&build.built)))
    }
}

fn chip_name(chip: &EcChip) -> String {
    format!("{} {}", maker(&chip.maker), chip.model)
}

fn maker(announced: &str) -> &str {
    match announced {
        "mchp" => "Microchip",
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use frameguin_contract::{EcBuild, EcChip, EcCopy, EcFirmware};

    use super::rows;

    const OLD: &str = "sakura-3.0.2";
    const NEW: &str = "sakura-3.0.4";

    fn firmware(running: Option<EcCopy>, ro: Option<&str>, rw: Option<&str>) -> EcFirmware {
        EcFirmware {
            running,
            ro_version: ro.map(str::to_owned),
            rw_version: rw.map(str::to_owned),
            build: Some(EcBuild {
                built: "2026-12-28 16:19:39".to_owned(),
                builder: "user@host".to_owned(),
            }),
            chip: Some(EcChip {
                maker: "Nuvoton".to_owned(),
                model: "npcx9m3f".to_owned(),
            }),
            board_revision: Some(0),
        }
    }

    fn shown(firmware: &EcFirmware) -> Vec<(&'static str, String)> {
        rows(firmware)
            .into_iter()
            .map(|row| (row.title, row.value))
            .collect()
    }

    fn worded(rows: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
        rows.iter()
            .map(|&(title, value)| (title, value.to_owned()))
            .collect()
    }

    #[test]
    fn a_copy_of_the_running_version_has_no_row() {
        for (running, word) in [(EcCopy::Ro, "RO"), (EcCopy::Rw, "RW")] {
            assert_eq!(
                shown(&firmware(Some(running), Some(NEW), Some(NEW))),
                worded(&[
                    ("Running copy", word),
                    ("Version", NEW),
                    ("Built", "28 December 2026, 16:19"),
                    ("Chip", "Nuvoton npcx9m3f"),
                    ("Board revision", "0"),
                ])
            );
        }
    }

    #[test]
    fn a_copy_of_another_version_is_shown_under_its_own_name() {
        assert_eq!(
            shown(&firmware(Some(EcCopy::Rw), Some(OLD), Some(NEW))),
            worded(&[
                ("Running copy", "RW"),
                ("Version", NEW),
                ("Built", "28 December 2026, 16:19"),
                ("RO version", OLD),
                ("Chip", "Nuvoton npcx9m3f"),
                ("Board revision", "0"),
            ])
        );
        let ro = shown(&firmware(Some(EcCopy::Ro), Some(OLD), Some(NEW)));
        assert_eq!(ro[1], ("Version", OLD.to_owned()));
        assert_eq!(ro[3], ("RW version", NEW.to_owned()));
    }

    #[test]
    fn an_unread_version_is_never_taken_for_an_equal_one() {
        let unread = "Unavailable".to_owned();
        let other = shown(&firmware(Some(EcCopy::Ro), Some(NEW), None));
        assert_eq!(other[3], ("RW version", unread.clone()));
        let running = shown(&firmware(Some(EcCopy::Ro), None, Some(NEW)));
        assert_eq!(running[1], ("Version", unread.clone()));
        assert_eq!(running[3], ("RW version", NEW.to_owned()));
        let both = shown(&firmware(Some(EcCopy::Ro), None, None));
        assert_eq!(both[1], ("Version", unread.clone()));
        assert_eq!(both[3], ("RW version", unread));
    }

    #[test]
    fn both_versions_are_shown_where_the_running_copy_is_unknown() {
        assert_eq!(
            shown(&firmware(None, Some(NEW), Some(NEW))),
            worded(&[
                ("Running copy", "Unavailable"),
                ("RO version", NEW),
                ("RW version", NEW),
                ("Built", "28 December 2026, 16:19"),
                ("Chip", "Nuvoton npcx9m3f"),
                ("Board revision", "0"),
            ])
        );
    }

    #[test]
    fn firmware_that_was_not_read_is_unavailable_row_by_row() {
        assert_eq!(
            shown(&EcFirmware::default()),
            worded(&[
                ("Running copy", "Unavailable"),
                ("RO version", "Unavailable"),
                ("RW version", "Unavailable"),
                ("Built", "Unavailable"),
                ("Chip", "Unavailable"),
                ("Board revision", "Unavailable"),
            ])
        );
    }

    #[test]
    fn only_the_build_carries_a_note_and_it_is_the_builder() {
        let notes: Vec<_> = rows(&firmware(Some(EcCopy::Rw), Some(OLD), Some(NEW)))
            .into_iter()
            .filter_map(|row| Some((row.title, row.note?)))
            .collect();
        assert_eq!(notes, [("Built", "user@host".to_owned())]);
    }

    #[test]
    fn a_maker_the_ec_abbreviates_is_spelled_out() {
        let firmware = EcFirmware {
            chip: Some(EcChip {
                maker: "mchp".to_owned(),
                model: "mec1701".to_owned(),
            }),
            ..EcFirmware::default()
        };
        assert!(shown(&firmware).contains(&("Chip", "Microchip mec1701".to_owned())));
    }
}
