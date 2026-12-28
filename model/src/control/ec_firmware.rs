//! The EC's two firmware copies, the chip and the board they run on: one
//! read.

use std::rc::Rc;

use frameguin_contract::{self as contract, DeviceResult as Result, EcFirmwareControl};

use super::present;

pub struct EcFirmware<C> {
    control: Rc<C>,
}

impl<C: EcFirmwareControl> EcFirmware<C> {
    pub async fn detect(control: &Rc<C>) -> Result<Option<Self>> {
        Ok(present(control.firmware().await)?.map(|_| Self {
            control: control.clone(),
        }))
    }

    pub async fn read(&self) -> Result<contract::EcFirmware> {
        self.control.firmware().await
    }
}
