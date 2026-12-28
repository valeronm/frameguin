//! `io.github.valeronm.Frameguin1.EcFirmware`.

use frameguin_contract::{EcFirmware, EcFirmwareControl};
use frameguin_hardware::device::ec_firmware::EcFirmwareDevice;
use frameguin_wire::fdo_error;
use zbus::fdo;
use zbus::interface;

use crate::served::Served;

#[interface(name = "io.github.valeronm.Frameguin1.EcFirmware")]
impl Served<EcFirmwareDevice> {
    /// No polkit check: reading the firmware sets nothing.
    async fn get_firmware(&self) -> fdo::Result<EcFirmware> {
        self.device().firmware().await.map_err(fdo_error)
    }
}
