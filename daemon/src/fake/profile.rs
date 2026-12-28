//! The machines the fake daemon can answer as: `frameguin_hardware`'s own
//! devices over its stub roles, a board's stubs set from that crate's tables
//! where those settle it and from `docs/hardware/boards.md` for the rest.

use std::sync::{Arc, Mutex};

use frameguin_contract::{
    BatteryControl, Board, Cable, CableKind, CableLatency, CableRating, CableSpeed, ChargeLimiter,
    ClickForce, CurvePoint, DataRole, DeckState, DeviceError, FanCurve, PartKind, PassiveLatency,
    PdContract, Platform, PortPartner, PortReading, PortRegisters, PowerLedControl, PowerLedLevel,
    PowerRole, SupplyKind, ThermalControl, TouchpadControl, VENDOR,
};
use frameguin_hardware::device::battery::Battery;
use frameguin_hardware::device::charging_led::ChargingLed;
use frameguin_hardware::device::chassis::Chassis;
use frameguin_hardware::device::ec_firmware::EcFirmwareDevice;
use frameguin_hardware::device::ec_log::EcLogDevice;
use frameguin_hardware::device::ports::Ports;
use frameguin_hardware::device::power_led::PowerLed;
use frameguin_hardware::device::privacy_switches::PrivacySwitches;
use frameguin_hardware::device::thermal::Thermal;
use frameguin_hardware::device::touchpad::Touchpad;
use frameguin_hardware::device::touchscreen::Touchscreen;
use frameguin_hardware::device::usb::Usb;
use frameguin_hardware::device::{Detected, Devices};
use frameguin_hardware::mirror::Mirrors;
use frameguin_hardware::part;
use frameguin_hardware::testing::{
    Connectors, Copies, Cover, EC_BOOT, EcCharger, Gauge, HOST_BOOT, Haptic, Hub, LedEc, Leds,
    Memory, Route, Screens, Sides, Sliders, Uptime, Vents, battery_identity, cap, ccg8s_module,
    display_identity, fans, mirrors, port, product, reader, ready, touchpad_identity, webcam,
};

/// Which of a touch panel's two routes a board has: the pad's level reads
/// back, the panel's own command does not.
#[derive(Clone, Copy)]
enum Touch {
    Pad,
    Panel,
}

#[allow(
    clippy::struct_excessive_bools,
    reason = "each flag is one thing a board has or lacks"
)]
struct Shape {
    platform: Platform,
    power_led_custom: bool,
    /// A fingerprint reader in the power button.
    fingerprint: bool,
    charging_led: bool,
    touch: Option<Touch>,
    haptic_touchpad: bool,
    pd_controllers: u8,
    pd_ports: u8,
    /// A port its controller has turned off.
    port_off: Option<u8>,
    /// The address of the bay module's CCG8S.
    bay_ccg8s: Option<u8>,
    input_deck: bool,
    fan_duty: bool,
    throttle: bool,
    second_fan: bool,
    firmware: fn() -> Copies,
}

const LAPTOP_13_PRO: Shape = Shape {
    platform: Platform::Laptop13ProUltra3,
    power_led_custom: true,
    fingerprint: true,
    charging_led: true,
    touch: Some(Touch::Pad),
    haptic_touchpad: true,
    pd_controllers: 2,
    pd_ports: 4,
    port_off: Some(3),
    bay_ccg8s: None,
    input_deck: true,
    fan_duty: true,
    throttle: true,
    second_fan: false,
    firmware: Copies::default,
};

const BOARDS: &[(&str, Shape)] = &[
    ("laptop13-pro", LAPTOP_13_PRO),
    (
        "laptop13-gen11",
        Shape {
            platform: Platform::Laptop13Gen11,
            power_led_custom: false,
            fingerprint: true,
            charging_led: false,
            touch: None,
            haptic_touchpad: false,
            pd_controllers: 0,
            pd_ports: 0,
            port_off: None,
            bay_ccg8s: None,
            input_deck: false,
            fan_duty: false,
            throttle: false,
            second_fan: false,
            firmware: || Copies {
                rw: "",
                chip: Some(("mchp", "mec1701")),
                ..running_ro("hx20_v0.0.1-7a61a89 2022-08-05 10:21:33 lotus@ip-172-26-3-226")
            },
        },
    ),
    (
        "laptop13-amd-ai300",
        Shape {
            platform: Platform::Laptop13AmdAi300,
            power_led_custom: true,
            fingerprint: true,
            charging_led: true,
            touch: None,
            haptic_touchpad: false,
            pd_controllers: 2,
            pd_ports: 4,
            port_off: None,
            bay_ccg8s: None,
            input_deck: false,
            fan_duty: false,
            throttle: true,
            second_fan: false,
            firmware: || {
                running_ro("lilac-3.0.4-9fd2b5e 2025-09-11 06:48:02 lotus@ip-172-26-3-226")
            },
        },
    ),
    (
        "laptop12",
        Shape {
            platform: Platform::Laptop12Gen13,
            power_led_custom: true,
            fingerprint: false,
            charging_led: true,
            touch: Some(Touch::Panel),
            haptic_touchpad: false,
            pd_controllers: 2,
            pd_ports: 4,
            port_off: None,
            bay_ccg8s: None,
            input_deck: false,
            fan_duty: true,
            throttle: true,
            second_fan: false,
            firmware: || {
                running_ro("sunflower-3.0.7-4c1e0aa 2025-10-20 08:15:27 lotus@ip-172-26-3-226")
            },
        },
    ),
    (
        "laptop16",
        Shape {
            platform: Platform::Laptop16Amd7040,
            power_led_custom: true,
            fingerprint: true,
            charging_led: true,
            touch: None,
            haptic_touchpad: false,
            pd_controllers: 3,
            pd_ports: 5,
            port_off: None,
            bay_ccg8s: Some(0x42),
            input_deck: true,
            fan_duty: false,
            throttle: false,
            second_fan: true,
            firmware: || {
                running_ro("lotus-3.0.6-b18f3d2 2025-03-18 03:57:44 lotus@ip-172-26-3-226")
            },
        },
    ),
];

fn running_ro(build_info: &'static str) -> Copies {
    let version = build_info.split_whitespace().next().unwrap_or_default();
    Copies {
        ro: version,
        rw: version,
        running: 1,
        build_info: Some(build_info),
        ..Copies::default()
    }
}

const OTHER_VENDOR: &str = "other-vendor";

const SCREENSHOTS: &str = "screenshots";

pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    BOARDS
        .iter()
        .map(|(name, _)| *name)
        .chain([OTHER_VENDOR, SCREENSHOTS])
}

/// None for a name that is no machine's.
pub(crate) fn detected(name: &str, refusing_writes: bool) -> Option<Result<Detected, String>> {
    if name == OTHER_VENDOR {
        return Some(Ok(other_vendor()));
    }
    if name == SCREENSHOTS {
        return Some(screenshots(refusing_writes));
    }
    BOARDS
        .iter()
        .find(|(board, _)| *board == name)
        .map(|(_, shape)| Ok(Stubs::on(shape, refusing_writes).machine(shape)))
}

/// Both holders answer, so a mirror keeps what it is given for the run.
fn holding() -> Mirrors {
    mirrors(&Arc::new(Memory::default()), Some(EC_BOOT), Some(HOST_BOOT))
}

/// A device owns its stub, so a setting beyond a [`Shape`]'s is made before the
/// device is built.
struct Stubs {
    gauge: Gauge,
    charger: EcCharger,
    haptic: Option<Haptic>,
    route: Option<Route>,
    led: LedEc,
    connectors: Connectors,
    sliders: Sliders,
    vents: Vents,
    hub: Hub,
}

impl Stubs {
    fn on(shape: &Shape, refusing: bool) -> Self {
        let mut connectors = Connectors {
            controllers: shape.pd_controllers,
            count: shape.pd_ports,
            bay: shape.bay_ccg8s.map(|address| (0x50, ccg8s_module(address))),
            ..Connectors::default()
        };
        if let Some(port) = shape.port_off {
            connectors = connectors.with_port_off(shape.platform, port);
        }
        Self {
            gauge: Gauge::default(),
            charger: EcCharger {
                refusing,
                ..EcCharger::on(shape.platform)
            },
            haptic: shape.haptic_touchpad.then(|| Haptic {
                refusing,
                ..Haptic::default()
            }),
            route: shape.touch.map(|touch| {
                let level = match touch {
                    Touch::Pad => Some(true),
                    Touch::Panel => None,
                };
                Route {
                    level: Mutex::new(level),
                    refusing,
                    ..Route::default()
                }
            }),
            led: LedEc {
                refusing,
                ..LedEc::on(shape.platform, shape.power_led_custom)
            },
            connectors,
            sliders: Sliders::default(),
            vents: Vents {
                fans: fans(if shape.second_fan {
                    &[2400, 2600]
                } else {
                    &[2400]
                }),
                fan_duty: shape.fan_duty.then_some(45),
                throttle: shape.throttle.then_some((0, 0)),
                refusing_writes: Mutex::new(if refusing {
                    (0..=u8::MAX).collect()
                } else {
                    Vec::new()
                }),
                refuses: Mutex::new(if refusing { |_| true } else { |_| false }),
                ..Vents::default()
            },
            hub: Hub::default(),
        }
    }

    fn machine(self, shape: &Shape) -> Detected {
        let mirrors = holding();
        let devices = Devices {
            battery: Some(Battery::new(
                Arc::new(self.gauge),
                Arc::new(self.charger),
                &mirrors,
                battery_identity(),
            )),
            touchpad: self
                .haptic
                .map(|haptic| Touchpad::new(Arc::new(haptic), &mirrors, touchpad_identity())),
            touchscreen: self
                .route
                .map(|route| Touchscreen::new(Box::new(route), &mirrors)),
            power_led: Some(PowerLed::new(
                Arc::new(self.led),
                Box::new(Leds::default()),
                shape.fingerprint,
                &mirrors,
            )),
            charging_led: shape
                .charging_led
                .then(|| ChargingLed::new(Box::new(Leds::default()), Arc::new(Sides::default())))
                .flatten(),
            ports: Ports::new(
                Arc::new(self.connectors),
                Arc::new(Screens::default()),
                shape.platform,
            ),
            chassis: Chassis::new(Arc::new(Cover {
                deck: Mutex::new(shape.input_deck.then_some(DeckState::On)),
                ..Cover::default()
            })),
            privacy_switches: PrivacySwitches::new(Arc::new(self.sliders)),
            thermal: Thermal::new(Arc::new(self.vents), &mirrors, shape.platform),
            usb: Usb::new(Arc::new(self.hub)),
            ec_log: EcLogDevice::new(Arc::new(Uptime::default())),
            ec_firmware: EcFirmwareDevice::new(Arc::new((shape.firmware)())),
        };
        Detected {
            board: Board::new(
                VENDOR.to_owned(),
                product(shape.platform).to_owned(),
                shape.platform,
            ),
            devices,
            parts: parts(shape),
            restore: mirrors.restore(),
        }
    }
}

/// The readings have to agree with one another: the charger on port 2, the
/// left rear, holds the pack at its limit, and the fan turns at what its curve
/// asks at the stub's 67 °C.
fn screenshots(refusing: bool) -> Result<Detected, String> {
    const LIMIT: u8 = 70;
    let shape = Shape {
        port_off: None,
        ..LAPTOP_13_PRO
    };
    let mut stubs = Stubs::on(&shape, refusing);

    let info = &mut stubs.gauge.info;
    info.state.percent = LIMIT;
    info.state.millivolts = 15_900;
    info.remaining_capacity = 3_248;
    info.last_full_capacity = 4_640;
    info.design_capacity = 4_640;
    info.design_millivolts = 15_640;

    stubs.charger.limit = Mutex::new(LIMIT);
    stubs.charger.limiter = Some(ChargeLimiter::Unclear);
    if let Some(route) = &mut stubs.route {
        route.level = Mutex::new(Some(false));
    }
    stubs.led.level = Mutex::new((8, PowerLedLevel::UltraLow));
    stubs.connectors.entries = [(0, drawing(400)), (1, drawing(1_500)), (2, charger())].into();
    stubs.sliders.switches.camera = false;
    stubs.vents.names = [(0, "peci-temp".to_owned())].into();
    stubs.vents.fans = fans(&[3_580]);
    stubs.vents.fan_duty = Some(42);
    stubs.hub.devices.clear();

    let detected = stubs.machine(&shape);
    set(&detected.devices)?;
    Ok(detected)
}

/// What the hardware does not read back is set through the devices' own
/// setters. The pictures would show the machine without a refused setting.
fn set(devices: &Devices) -> Result<(), String> {
    if let Some(battery) = &devices.battery {
        ready(battery.set_charge_current_limit(cap(2_320)))
            .map_err(refused("charge current limit"))?;
    }
    if let Some(touchpad) = &devices.touchpad {
        ready(touchpad.set_haptic_intensity(75)).map_err(refused("haptic intensity"))?;
        ready(touchpad.set_click_force(ClickForce::Medium)).map_err(refused("click force"))?;
    }
    if let Some(power_led) = &devices.power_led {
        ready(power_led.set_fingerprint_blink(true)).map_err(refused("fingerprint blink"))?;
    }
    if let Some(thermal) = &devices.thermal {
        ready(thermal.set_fan_curve(Some(performance()))).map_err(refused("fan curve"))?;
    }
    Ok(())
}

fn refused(setting: &str) -> impl FnOnce(DeviceError) -> String {
    move |e| format!("the {SCREENSHOTS} machine's {setting} was refused: {e}")
}

/// The app names a curve Performance only where every point matches
/// `frameguin_modelview`'s shape.
fn performance() -> FanCurve {
    FanCurve {
        points: [(40, 10), (60, 30), (75, 55), (85, 80), (92, 100)]
            .map(|(celsius, percent)| CurvePoint { celsius, percent })
            .into(),
    }
}

fn charger() -> PortReading {
    PortReading {
        vconn: false,
        registers: Some(PortRegisters {
            cable: Some(Cable {
                speed: Some(CableSpeed::Usb2),
                kind: CableKind::Passive {
                    latency: Some(PassiveLatency::Within(CableLatency::Under30Ns)),
                    rating: CableRating::FiveAmpsEpr,
                },
            }),
            pd: Some(PdContract {
                kind: SupplyKind::Fixed,
                peak: None,
                power_limited: None,
                capability_mismatch: false,
            }),
            measured_millivolts: 19_900,
        }),
        ..port(0)
    }
}

fn drawing(milliamps: u16) -> PortReading {
    PortReading {
        partner: PortPartner::Sink,
        power_role: PowerRole::Source,
        data_role: DataRole::DownstreamFacing,
        millivolts: 5_000,
        milliamps,
        registers: Some(PortRegisters {
            cable: None,
            pd: None,
            measured_millivolts: 5_000,
        }),
        ..port(1)
    }
}

/// The stubs' panel and camera are the Laptop 13 Pro's; their reader is the
/// one id the Laptop 13 and the Laptop 16 share.
fn parts(shape: &Shape) -> Vec<part::Identity> {
    let mut parts = vec![battery_identity()];
    if shape.haptic_touchpad {
        parts.push(touchpad_identity());
    }
    if shape.platform == Platform::Laptop13ProUltra3 {
        parts.push(display_identity());
        parts.push(part::of_usb(PartKind::Camera, &webcam()));
    }
    if shape.fingerprint {
        parts.push(part::of_usb(PartKind::Fingerprint, &reader()));
    }
    parts
}

fn other_vendor() -> Detected {
    Detected {
        board: Board::new(
            "LENOVO".to_owned(),
            "ThinkPad X1 Carbon Gen 9".to_owned(),
            Platform::Unknown,
        ),
        devices: Devices {
            battery: None,
            touchpad: None,
            touchscreen: None,
            power_led: None,
            charging_led: None,
            ports: None,
            chassis: None,
            privacy_switches: None,
            thermal: None,
            usb: None,
            ec_log: None,
            ec_firmware: None,
        },
        parts: Vec::new(),
        restore: holding().restore(),
    }
}
