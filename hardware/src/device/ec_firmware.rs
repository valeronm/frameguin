//! The EC's two firmware copies and the hardware they run on, read and never
//! set. A device apart from the EC's log, since firmware can answer for one and
//! not the other.

use std::sync::Arc;

use frameguin_contract::{DeviceResult, EcFirmware, EcFirmwareControl};

use crate::ec::{Ec, EcFirmwareEc};
use crate::ec_firmware::{board_revision, build, chip, copy, text};

pub struct EcFirmwareDevice {
    ec: Arc<dyn EcFirmwareEc>,
}

impl EcFirmwareDevice {
    pub(crate) fn detect(ec: &Arc<Ec>) -> Option<Self> {
        Self::new(ec.clone())
    }

    /// None where the EC refuses the version command.
    pub fn new(ec: Arc<dyn EcFirmwareEc>) -> Option<Self> {
        ec.versions().ok().map(|_| Self { ec })
    }
}

impl EcFirmwareControl for EcFirmwareDevice {
    async fn firmware(&self) -> DeviceResult<EcFirmware> {
        let versions = self.ec.versions()?;
        Ok(EcFirmware {
            running: copy(versions.running),
            ro_version: text(&versions.ro),
            rw_version: text(&versions.rw),
            build: self.ec.build_info().ok().as_deref().and_then(build),
            chip: self.ec.chip_info().ok().as_deref().and_then(chip),
            board_revision: self
                .ec
                .board_version()
                .ok()
                .as_deref()
                .and_then(board_revision),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use frameguin_contract::{EcBuild, EcChip, EcCopy, EcFirmware, EcFirmwareControl};

    use super::EcFirmwareDevice;
    use crate::testing::{Copies, ready};

    fn read(ec: Copies) -> EcFirmware {
        ready(EcFirmwareDevice::new(Arc::new(ec)).unwrap().firmware()).unwrap()
    }

    #[test]
    fn an_ec_refusing_the_version_command_has_no_firmware_to_show() {
        let ec = Copies {
            refusing: true,
            ..Copies::default()
        };
        assert!(EcFirmwareDevice::new(Arc::new(ec)).is_none());
    }

    #[test]
    fn everything_the_ec_answers_is_read() {
        assert_eq!(
            read(Copies::default()),
            EcFirmware {
                running: Some(EcCopy::Rw),
                ro_version: Some("sakura-3.0.2-cf48815".into()),
                rw_version: Some("sakura-3.0.4-34ebc93".into()),
                build: Some(EcBuild {
                    built: "2026-07-14 09:12:40".into(),
                    builder: "lotus@ip-172-26-3-226".into(),
                }),
                chip: Some(EcChip {
                    maker: "Nuvoton".into(),
                    model: "npcx9m3f".into(),
                }),
                board_revision: Some(12),
            }
        );
    }

    #[test]
    fn a_copy_the_ec_could_not_read_costs_its_version_alone() {
        let whole = read(Copies::default());
        assert_eq!(
            read(Copies {
                rw: "",
                ..Copies::default()
            }),
            EcFirmware {
                rw_version: None,
                ..whole
            }
        );
    }

    #[test]
    fn each_refused_read_costs_its_own_value_alone() {
        let whole = read(Copies::default());
        assert_eq!(
            read(Copies {
                build_info: None,
                ..Copies::default()
            }),
            EcFirmware {
                build: None,
                ..whole.clone()
            }
        );
        assert_eq!(
            read(Copies {
                chip: None,
                ..Copies::default()
            }),
            EcFirmware {
                chip: None,
                ..whole.clone()
            }
        );
        assert_eq!(
            read(Copies {
                board_version: None,
                ..Copies::default()
            }),
            EcFirmware {
                board_revision: None,
                ..whole
            }
        );
    }
}
