//! The power button LED: a level picked from the ones the board has, behind
//! the custom one a percentage, and where the button carries a reader, a
//! blink while it waits for a finger.

use std::rc::Rc;

use frameguin_contract::{
    DeviceResult as Result, FingerprintServiceControl, PowerLedControl, PowerLedFeature,
    PowerLedLevel,
};

use super::present;

pub use frameguin_contract::MIN_POWER_LED_BRIGHTNESS;

/// What the LED is set to: the level in force, and the percentage the EC
/// holds for it — the one a preset resolved to, the one dialed in, or 0
/// where no level was ever written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub percent: u8,
    pub level: PowerLedLevel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FingerprintBlink {
    pub enabled: bool,
    /// False also where the service could not be asked about.
    pub service_missing: bool,
}

impl FingerprintBlink {
    /// A switch already on can still be turned off without the service.
    #[must_use]
    pub fn switchable(self) -> bool {
        self.enabled || !self.service_missing
    }
}

pub struct PowerLed<C> {
    control: Rc<C>,
    levels: Vec<PowerLedLevel>,
    features: Vec<PowerLedFeature>,
}

impl<C: PowerLedControl + FingerprintServiceControl> PowerLed<C> {
    /// `levels` is every level the device has, in the order it answered.
    pub fn new(control: Rc<C>, levels: Vec<PowerLedLevel>, features: Vec<PowerLedFeature>) -> Self {
        Self {
            control,
            levels,
            features,
        }
    }

    /// The levels and the features are asked for once here, being fixed
    /// for the device's run.
    pub async fn detect(control: &Rc<C>) -> Result<Option<Self>> {
        let Some(levels) = present(control.levels().await)? else {
            return Ok(None);
        };
        let features = control.features().await?;
        Ok(Some(Self::new(control.clone(), levels, features)))
    }

    #[must_use]
    pub fn has(&self, feature: PowerLedFeature) -> bool {
        self.features.contains(&feature)
    }

    pub async fn fingerprint_blink(&self) -> Result<FingerprintBlink> {
        let enabled = self.control.fingerprint_blink().await?;
        Ok(self.fingerprint_blink_at(enabled).await)
    }

    /// Takes `enabled` as where the switch stands, without reading it.
    pub async fn fingerprint_blink_at(&self, enabled: bool) -> FingerprintBlink {
        FingerprintBlink {
            enabled,
            service_missing: matches!(
                self.control.fingerprint_service_installed().await,
                Ok(false)
            ),
        }
    }

    pub async fn set_fingerprint_blink(&self, enabled: bool) -> Result<()> {
        self.control.set_fingerprint_blink(enabled).await
    }

    pub async fn read(&self) -> Result<Snapshot> {
        let (percent, level) = self.control.brightness().await?;
        Ok(Snapshot { percent, level })
    }

    pub async fn set_level(&self, level: PowerLedLevel) -> Result<()> {
        self.control.set_level(level).await
    }

    pub async fn set_brightness(&self, percent: u8) -> Result<()> {
        self.control.set_brightness(percent).await
    }

    /// The levels this board offers.
    #[must_use]
    pub fn levels(&self) -> &[PowerLedLevel] {
        &self.levels
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use frameguin_contract::{DeviceError, PowerLedFeature, PowerLedLevel};

    use super::{FingerprintBlink, PowerLed, Snapshot};
    use crate::testing::{Machine, absent, ready};

    #[test]
    fn an_led_the_hardware_answers_for_is_detected_with_its_levels() {
        let led = ready(PowerLed::detect(&Machine::new())).unwrap().unwrap();
        assert_eq!(led.levels().len(), PowerLedLevel::ALL.len());
        assert!(led.has(PowerLedFeature::FingerprintBlink));
    }

    #[test]
    fn the_blink_switch_reaches_the_hardware_and_a_refusal_leaves_it() {
        let machine = Machine::new();
        let led = ready(PowerLed::detect(&machine)).unwrap().unwrap();
        assert!(!ready(led.fingerprint_blink()).unwrap().enabled);
        ready(led.set_fingerprint_blink(true)).unwrap();
        assert!(ready(led.fingerprint_blink()).unwrap().enabled);
        machine.power_led.refuse();
        assert_eq!(
            ready(led.set_fingerprint_blink(false)),
            Err(DeviceError::AccessDenied("not authorized".into()))
        );
        assert!(machine.blink.get());
    }

    fn blink(machine: &Rc<Machine>) -> FingerprintBlink {
        let led = ready(PowerLed::detect(machine)).unwrap().unwrap();
        ready(led.fingerprint_blink()).unwrap()
    }

    #[test]
    fn a_blink_with_its_service_installed_can_be_switched_either_way() {
        let machine = Machine::new();
        for enabled in [false, true] {
            machine.blink.set(enabled);
            let blink = blink(&machine);
            assert!(!blink.service_missing);
            assert!(blink.switchable());
        }
    }

    #[test]
    fn a_blink_without_its_service_can_only_be_switched_off() {
        let machine = Machine::new();
        machine.fingerprint_service_installed.set(false);
        machine.blink.set(true);
        assert!(blink(&machine).service_missing);
        assert!(blink(&machine).switchable());
        machine.blink.set(false);
        assert!(blink(&machine).service_missing);
        assert!(!blink(&machine).switchable());
    }

    #[test]
    fn a_service_installed_later_makes_the_blink_switchable_again() {
        let machine = Machine::new();
        machine.fingerprint_service_installed.set(false);
        let led = ready(PowerLed::detect(&machine)).unwrap().unwrap();
        assert!(!ready(led.fingerprint_blink()).unwrap().switchable());
        machine.fingerprint_service_installed.set(true);
        assert!(ready(led.fingerprint_blink()).unwrap().switchable());
    }

    #[test]
    fn a_service_that_cannot_be_asked_about_is_not_missing() {
        let machine = Machine::new();
        machine.fingerprint_service_installed.set(false);
        machine
            .fingerprint_service
            .fail(DeviceError::Failed("no reply".into()));
        assert!(!blink(&machine).service_missing);
        assert!(blink(&machine).switchable());
    }

    #[test]
    fn an_led_the_hardware_does_not_serve_is_absent() {
        let machine = Machine::failing(absent());
        assert!(ready(PowerLed::detect(&machine)).unwrap().is_none());
    }

    #[test]
    fn hardware_that_cannot_be_asked_is_not_an_absent_led() {
        let error = DeviceError::Failed("no reply".into());
        let machine = Machine::failing(error.clone());
        assert_eq!(ready(PowerLed::detect(&machine)).err(), Some(error));
    }

    #[test]
    fn a_read_takes_both_halves_from_the_hardware() {
        let led = PowerLed::new(Machine::new(), PowerLedLevel::ALL.to_vec(), vec![]);
        assert_eq!(
            ready(led.read()),
            Ok(Snapshot {
                percent: 55,
                level: PowerLedLevel::High
            })
        );
    }

    #[test]
    fn a_refused_write_carries_the_refusal() {
        let machine = Machine::new();
        let led = PowerLed::new(machine.clone(), PowerLedLevel::ALL.to_vec(), vec![]);
        machine.power_led.refuse();
        assert_eq!(
            ready(led.set_level(PowerLedLevel::Low)),
            Err(DeviceError::AccessDenied("not authorized".into()))
        );
        assert_eq!(machine.level.get(), PowerLedLevel::High);
    }
}
