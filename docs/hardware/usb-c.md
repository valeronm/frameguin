# USB-C ports

Every USB-C port is driven by a Cypress CCG controller that the EC reaches
over I²C. The host reaches the controller's own registers by
[I²C passthrough](ec.md#routes) and the EC's copy of each
port's state by host command. The controller, not the port, is the unit the
hardware is organized around, and everything the host reads about a port is
the EC's cache of it, apart from what is read from the controller's own
registers (see [Controller registers](#controller-registers)).

Each section holds what the EC tree, `framework_lib` or the kernel
establishes, then under **Observed** what was read on a machine. Every observation is
from a Laptop 13 Pro (Intel Core Ultra Series 3) with two CCG8 controllers,
silicon ID `0x3E81`, unless its row names another board. A board driving its
ports with a CCG5 or CCG6 may answer differently.

## Contents

Every heading in the file appears here.

- [Topology](#topology)
- [Port index](#port-index)
- [Port map, observed](#port-map-observed)
- [Host commands](#host-commands)
- [Port state fields](#port-state-fields)
- [Controller registers](#controller-registers)
- [Attached devices](#attached-devices)
  - [Slot halves](#slot-halves)
  - [Expansion cards](#expansion-cards)
  - [Network adapters](#network-adapters)
  - [Storage bridges](#storage-bridges)
  - [DisplayPort](#displayport)
- [Port enable](#port-enable)
- [Persistence](#persistence)
- [Open](#open)
- [Sources](#sources)

## Topology

| Board | Controllers | Ports | Source |
|---|---|---|---|
| Laptop 12, Laptop 13 | 2 | 2 + 2 | `CONFIG_PLATFORM_EC_PD_CHIP_MAX_COUNT` default |
| Laptop 16 | 3 | 2 + 2 + 1 | `lotus/project.conf` and `tulip/project.conf` on the `tulip` branch raise the count; the third controller is on the expansion bay module. The `lotus-azalea` and `lilac` branches keep 2 |
| Desktop | | 2 | `dogwood`, per the commit message of the [port index fix](#port-index); not in a `sakura` checkout |

- A controller answers at its own I²C address on its own EC bus, and both
  its ports come with it. Nothing addresses a port on its own.
- The Laptop 16's third controller is declared in `usbc_5port_config.c`
  with address `0xFF` and a `CCG_STATE_NO_POWER` initial state, on
  `I2C_PORT_PD_MCU2`, the same bus 5 as the module's EEPROM.
  `ccg8s_init` fills the address in from the PD block of the module's
  descriptor, and only for a block naming a CCG8S.
- What PD chip a bay module carries is the module's: the descriptors
  built into `lotus/src/gpu_configuration.c` give the AMD module
  (`FRAKMBCP81`) an Etron EJ889I at `0x60` and the NVIDIA module
  (`FRAKMQCP41`) a CCG8S at `0x42`. `ej889i.c` never writes
  `pd_port_states`, so behind an EJ889I port 4's entry stays at its zeroed
  initial state, which decodes as nothing attached.
- `cmd_get_pd_port_state` answers from `pd_port_states` for any index
  under `PD_PORT_COUNT`, whatever the state of the controller behind it.
- The EC reads the descriptor from the EEPROM at `0x50`, else `0x52`, and
  rejects a header with a `0xFF` magic byte or a CRC-32 that does not
  match; without one it assumes the AMD module where an EJ889I answers at
  `0x60`, and a dual SSD module where only a blank EEPROM does.
- Laptop 16 7040 interfaces schematic: TypeC-L1, L2, R1 and R2 are the
  5–48 V/5 A connectors, one CCG8D per side (UT25 left, UT26 right);
  TypeC-L3 and R3 are 5 V/1 A with no PD controller; L1 and R1 carry
  USB4. The PD controller pages are not in the published schematic, so it
  does not settle which EC port reaches which connector.
- Controller I²C addresses, from `framework_lib`'s `PdPort` table:
  controller 0 at `0x42` (CCG8 boards) or `0x08` (CCG5 and CCG6 boards),
  controller 1 at `0x40`.
- `dahlia` builds for the CCG8 and keeps controller 0 at `0x08`:
  `dahlia/src/usbc.c` overwrites the address at init.

How many controllers a machine has, two ways to ask:

| Method | Cost | Answers |
|---|---|---|
| `EC_CMD_READ_PD_VERSION` v1 | no I²C transfer | a count and that many version blobs; `read_pd_version` stops at the first all-zero cached version |
| Silicon ID read per controller | one I²C read each, needs an address table | which part each controller is |

### Observed

| Setup | Reading |
|---|---|
| Silicon ID, both controllers | `0x3E81` |

## Port index

`EC_CMD_GET_PD_PORT_STATE` takes a port number that indexes the EC's
`pd_port_states` array directly. The array is controller-major, as the
charge-port code in `cypd_ccg6.c` writes it:

```
index = controller × 2 + connector
```

| Index | Controller | Connector |
|---|---|---|
| 0 | 0 | 0 |
| 1 | 0 | 1 |
| 2 | 1 | 0 |
| 3 | 1 | 1 |

- The index encodes which controller and which of its connectors, and
  nothing about where the socket is on the chassis.
- Socket position is a per-board table, the UCSI connector maps.
  Consequence: no index-to-position table is right for a whole family.
- `cmd_get_pd_port_state` answers `EC_RES_INVALID_PARAM` for any port at
  or past `PD_PORT_COUNT`, and the Linux driver passes the refusal on. The
  guard was `>` until
  [EC commit `a999906`](https://github.com/FrameworkComputer/EmbeddedController/commit/a999906f300ada3e14ecded27ab44564a5e30624)
  made it `>=`, so firmware built before it accepts a port number equal to
  the count and reads past the array
  ([framework-system #253](https://github.com/FrameworkComputer/framework-system/issues/253)).
- The bound on the port count is controllers × 2, from
  `EC_CMD_READ_PD_VERSION`. It over-counts by one on a Laptop 16, whose
  third controller drives one port.

UCSI connector to controller.connector, per map file:

| Map | Boards | UCSI 1 | UCSI 2 | UCSI 3 | UCSI 4 | UCSI 5 |
|---|---|---|---|---|---|---|
| `ucsi_port_12.c` | `sunflower`, `dahlia` | 0.1 | 0.2 | 1.2 | 1.1 | |
| `ucsi_port_13.c` | `azalea`, `marigold` | 0.1 | 0.2 | 1.1 | 1.2 | |
| `sakura/src/ucsi_port.c` | `sakura` | 0.2 | 0.1 | 1.2 | 1.1 | |
| `ucsi_port_16.c` | `lotus`, `tulip` | 0.1 | 0.2 | 1.1 | 1.2 | GPU.1 |

- The shared Laptop 13 map is commented as covering most Laptop 13
  mainboards, with a board that differs carrying its own file. The Laptop
  13 Pro is that board, and its map swaps the two connectors on both
  controllers.

`framework_lib`'s position tables:

| Claim | Where |
|---|---|
| Index to side and front/rear, one Laptop 16 special case | hardcoded match in `get_and_print_pd_info`, printed only by `--pdports-chromebook` |
| Controller 0's pair is the right side, controller 1's the left, no front or rear | `PdPort::Right01`, `PdPort::Left23`, on every Laptop board it knows |

### Observed

| Setup | Reading |
|---|---|
| `EC_CMD_GET_PD_PORT_STATE` for port 4 on this 4-port board, EC `sakura-3.0.2-cf48815` | success, every field set, 65535 mV at 65535 mA: the off-by-one above |
| `framework_tool --pdports-chromebook` against the measured map below | sides right, front and rear reversed on both |
| `PdPort::Right01` and `Left23` against the measured map | right |

- Consequence of the first row: whether the EC objects to port 4 depends
  on the firmware version, so the port count cannot be found by walking
  until it does.

## Port map, observed

Positions are as seen from the keyboard with the lid open. The machine
turned over shows the mirror image of every one.

| EC port | Controller | Slot | USB 2.0 root port (`0000:00:14.0`) | SuperSpeed root port (`0000:00:0d.0`) |
|---|---|---|---|---|
| 0 | I²C `0x42` | right front | 3 | 4 |
| 1 | I²C `0x42` | right rear | 2 | 3 |
| 2 | I²C `0x40` | left rear | 5 | 2 |
| 3 | I²C `0x40` | left front | 4 | 1 |

- Method: a source attached to one slot at a time, reading which index
  reported the contract. Ports 1, 2 and 3 measured; port 0 is the remainder.
- EC port 0 is UCSI's second connector, `ucsi-source-psy-USBC000:002`,
  connectors numbered from 1. Only this pair was measured, and it matches
  the `sakura` map above.
- None of this table transfers to another board.

Laptop 16 (AMD Ryzen 7040), read from a source attached to one slot at a
time on a board not here, slots numbered as Framework's knowledge base
numbers them:

| EC port | Controller | Slot | Position |
|---|---|---|---|
| 0 | Right / Ports 01 | 4 | right rear |
| 1 | Right / Ports 01 | 5 | right middle |
| 2 | Left / Ports 23 | 2 | left middle |
| 3 | Left / Ports 23 | 1 | left rear |

- The front slots, 3 and 6, are on no PD controller.
- `framework_lib`'s Laptop 16 case in `get_and_print_pd_info` names the
  same four positions, for the AI 300 board as well; nobody has read that
  board's slots.
- Both side controllers report silicon ID `0x3580`, firmware base
  3.7.0.197, app 0.0.21. With a Radeon RX 7700S module fitted, the bay's
  failed `framework_tool --pd-info`'s silicon ID read, the module carrying
  an EJ889I rather than a CCG.

## Host commands

| Command | Id | Answers | Caveat |
|---|---|---|---|
| `EC_CMD_READ_PD_VERSION` | | a version per controller, cached while bringing them up; v1 adds the count | |
| `EC_CMD_GET_PD_PORT_STATE` | | the EC's `pd_port_states` entry for one index, plus `pd_alt_mode_status` read live from the controller | the cache, not the port; see [Port state fields](#port-state-fields) |
| `EC_CMD_USB_PD_POWER_INFO` | `0x0103` | `charge_manager_fill_power_info` for one port | restates what `cypress_pd_common.c` fed the charge manager, the same voltage and current it stores in `pd_port_states`; measures nothing |

- `EC_CMD_GET_PD_PORT_STATE` is absent from `fwk-lotus-azalea-19573`, so
  from `azalea` and `lotus`'s 3.x line, and from `hx20` and `hx30`; the
  `lilac` branch's `azalea` build has it.
- `EC_CMD_READ_PD_VERSION` is v0 alone on `marigold`, `azalea`, `lilac`,
  `sunflower` through 3.0.7 and `hx30`, and absent on `hx20`.
- The port index check is `>` rather than `>=` on `marigold`, `lilac`,
  `sunflower` through 3.0.7 and `dogwood`, so one index past the last
  answers with whatever follows `pd_port_states`.

`EC_CMD_USB_PD_POWER_INFO` fields on a build with
`CONFIG_PLATFORM_EC_USB_PD_VBUS_MEASURE_NOT_PRESENT` (`sakura`, `marigold`,
`azalea`, `sunflower`, `dahlia`, `lotus`):

| Field | From source | Why |
|---|---|---|
| `voltage_now` | 5000 on a port sourcing; 0 on a port sinking | `get_vbus_voltage` returns 5000 for a source and, with no VBUS ADC, 0 otherwise. `tulip` alone measures it, through its charger |
| `dualrole` | false on every port | `cypress_pd_common.c` registers each port `CAP_DEDICATED` |
| `current_max` | the current the machine offers a device | |
| voltage, current | the negotiated values and their product | |

### Observed

| Setup | Reading |
|---|---|
| `voltage_now`, port charging | 0 |
| `voltage_now`, port sourcing a peripheral | a constant 5 V |
| `dualrole`, every port | false |
| `current_max`, empty port | 1.5 A |
| `current_max`, port sourcing a Type-C peripheral | 1.5 A |

## Port state fields

Everything the EC serves about a port is the contract, the PDO offered and
the RDO requested, or Type-C's own advertisement where no contract was made.
None of it is a measurement.

| Field | From source |
|---|---|
| voltage, current | the contract; with no contract, `TYPE_C_VOLTAGE` and the Type-C current for a sink; 0 for nothing attached |
| `pd_state` | a flag, zero for no PD contract; `framework_lib` prints it Yes or No |
| `c_state`, `power_role`, `data_role` | Cypress enums, which `framework_lib` prints by name |
| `vconn` | whether the machine powers the cable's or accessory's chips |
| `pd_alt_mode_status` | the controller's `DP_ALT_MODE_CONFIG` register, read live and passed on untouched; bits below |
| `active_port` | whether this port is the active charge port |
| `epr_active`, `epr_support` | whether an extended-power-range contract is active, and whether the partner supports one; `lilac`'s CCG8 code leaves `epr_active` at `0xff` after a failed entry, so only 1 is read as active |
| `cc_polarity` | which CC line the connection is on |

`pd_alt_mode_status` bits, as `framework_lib` decodes them:

| Bit | Meaning | Note |
|---|---|---|
| 0 | DFP_D connected | the EC treats it as the DisplayPort bit shifted down on a port without Thunderbolt mode, so its check and this app's `video` mask bits 0 and 1 together |
| 1 | UFP_D connected | |
| 2 | power low | |
| 3 | enabled | |
| 4 | multi-function | |
| 5 | USB config | |
| 6 | exit request | |
| 7 | HPD high | |

Cache staleness, from `cypress_pd_common.c`: `pd_port_states` is filled from
the controllers' interrupts. A controller whose ports are disabled raises
none, and the EC neither clears nor marks the entry.

### Observed

- A port disabled with a 90 W display attached kept reporting the contract,
  its voltage and current, and alternate mode for as long as it stayed
  disabled, display dark; a source attached during that window appeared
  only on re-enable. Consequence: a port reading is meaningless without its
  controller's [port mask](#port-enable), and a disabled controller's ports
  are unreported, not stale.
- Voltage and current read alike under a contract and under a Type-C
  advertisement, and only `pd_state`, or the controller's own `PD_STATUS`
  contract bit, separates them.
- `data_role`, `vconn`, `cc_polarity` and `epr_active` read as the partner
  is: two chargers gave opposite `data_role` and `vconn`, the polarity is
  the cable's orientation, and EPR is the charger's contract. None is a
  fact about the port itself.
- Laptop 13 Pro, every port settled, a 28 V EPR charger on one and a
  phone drawing 5 V on another: partner, contract, power and data role,
  VCONN, CC polarity, EPR active, voltage and current decoded from the
  controller's `TYPE_C_STATUS`, `PD_STATUS`, current PDO and RDO the way
  `cypd_update_port_state` derives them matched the EC's entry on all four
  ports.
- The charger's port just re-enabled: the EC's entry still read the 28 V
  contract with `active_port` set, the controller's `TYPE_C_STATUS` read
  nothing attached. Consequence: after a re-enable the EC's entry, its
  answer for which port it charges from included, describes the port as it
  was before it was disabled until the controller's next event.
- Four `EC_CMD_GET_PD_PORT_STATE` calls took 5.6 to 9.2 ms; four reads of
  the controllers' `PD_STATUS` through `CABLE_VDO` span took 8.8 to 11.9 ms.

## Controller registers

HPI addresses, from Infineon's open-source host library; the EC's names for
the same offsets are in `cypress_pd_common.h`. A connector's register block
is `0x1000` for a controller's first connector and `0x2000` for its second.

| HPI name | EC name | Address | Units |
|---|---|---|---|
| `BUS_VOLTAGE` | `CCG_TYPE_C_VOLTAGE_REG` | block + `0x0D`, 16 bits | 100 mV |
| `DP_ALT_MODE_CONFIG` | `CCG_DP_ALT_MODE_CONFIG_REG` | block + `0x2B` | bits above |
| `BUS_CURRENT` | `CCG_PORT_CURRENT_REG`, printed `TYPE_C_CURRENT` | block + `0x58` | 50 mA |
| `PORT_HOST_CAP` | `CCG_PORT_HOST_CAP_REG` | block + `0x5C` | |
| sink PDO EPR mask | `SELECT_SINK_PDO_EPR_MASK` | block + `0x65` | |
| `PDPORT_ENABLE` | `CCG_PDPORT_ENABLE_REG` | `0x2C` | bitmask, one bit per port |
| `PD_STATUS` | `CCG_PD_STATUS_REG` | block + `0x08` | bits below |
| `TYPE_C_STATUS` | `CCG_TYPE_C_STATUS_REG` | block + `0x0C` | bit 1 CC2 polarity, bits 2 to 4 the partner as the EC's `c_state`, bits 6 and 7 the advertised Type-C current: 0.9, 1.5 or 3 A |
| `CURRENT_PDO` | `CCG_CURRENT_PDO_REG` | block + `0x10` | the source's PDO the contract stands on, 4 bytes |
| `CURRENT_RDO` | `CCG_CURRENT_RDO_REG` | block + `0x14` | the sink's RDO against it, 4 bytes |
| `CABLE_VDO` | — | block + `0x18` | the Cable VDO as the cable's e-marker sent it, 4 bytes |

`PD_STATUS` bits, as the EC's `cypress_pd_common.c` reads them; Infineon's
host library names the register and no bit of it, and nothing names byte 1
bits 1, 4, 6 and 7:

| Byte | Bit | Meaning |
|---|---|---|
| 0 | 6 | data role DFP, UFP when clear |
| 1 | 0 | power role source, sink when clear |
| 1 | 2 | a PD contract stands |
| 1 | 3 | e-marker present |
| 1 | 5 | VCONN enabled |
| 2 | 3 | partner un-chunked |
| 2 | 6 | active cable |
| 2 | 7 | EPR |

`CURRENT_PDO` and `CURRENT_RDO` hold the USB PD specification's source PDO
and request data object, the RDO's layout following the kind of PDO it
answers.

- The EC reads `BUS_VOLTAGE` and `BUS_CURRENT` only in its console dump; frameguin takes `BUS_VOLTAGE` from the same read as `PD_STATUS` through `CABLE_VDO`, for the port page's measured voltage.
- No port current reading exists anywhere: the four ports pass through load
  switches into one adapter node before the charger, so no charger-side
  reading can be attributed to a port, and
  [the charger](battery.md#the-charger) reports none anyway.
  Over-current protection is a comparator against a threshold and yields no
  number.

### Observed

| Register | Setup | Reading |
|---|---|---|
| `BUS_VOLTAGE` | port under a 20 V contract | 19.7 to 20.1 V, drifting per sample, beside a negotiated value of exactly 20000 mV |
| `BUS_VOLTAGE` | port sourcing a peripheral | 4.9 to 5.1 V |
| `BUS_VOLTAGE` | empty port | 0; a few hundred mV during an attach |
| `BUS_CURRENT` | both controllers, sinking 20 V, sourcing 5 V, attached, detached | `0xFF` every time |
| `PORT_HOST_CAP`, sink PDO EPR mask | same reads | data, so `0xFF` above is the register's own answer |
| block + `0x6C` onward | same reads | NAK |
| `PDPORT_ENABLE` | after each write | reads back what was written |
| `PD_STATUS`, `CABLE_VDO` | charging cable, laptop as sink | `76 9c 25 01` and `0x000a6640`: e-marker present, passive; USB 2.0, 5 A, 50 V, EPR-capable, latency 20–30 ns (about 3 m) |
| `PD_STATUS`, `CABLE_VDO` | empty port | no e-marker, VDO 0 |
| `PD_STATUS` to `CABLE_VDO` | 140 W charger, EPR at 28 V | PDO `0x0088c1f4`, fixed 28 V 5 A; RDO `0x82c7d1f4`, position 8 at 5 A, unchunked and EPR capable |
| `PD_STATUS` to `CABLE_VDO` | expansion card, laptop as source | PDO `0x27019096`, the laptop's 5 V 1.5 A with dual-role power, USB data, dual-role data and unchunked; RDO position 1 at 680 mA; no e-marker |
| `PD_STATUS` to `CABLE_VDO` | Type-C-only sink on a marked 40 Gbps cable | contract bit clear, PDO and RDO 0, VDO read |
| `PD_STATUS`, `CABLE_VDO` | one e-marked cable, two different sinks | the e-marker read with one sink and left unread with the other, VCONN on in both |
| block + `0x08` to `0x1B` in one read | all four ports, one with a charging cable | both registers byte for byte as their separate reads, with `BUS_VOLTAGE` and contract data between |

- Consequence: `BUS_VOLTAGE` is an ADC and not the contract restated, and
  `BUS_CURRENT` reports nothing on a CCG8.
- The cable's rating is read here rather than through UCSI's
  `GET_CABLE_PROPERTY`, which this board's controllers also answer: that
  route runs through debugfs and a connector-to-port map, its speed field
  reads `0x7820` for the cable above — 480 Mb/s encoded one nibble high —
  where the board's other controller encodes another cable's 10 Gb/s
  correctly, it carries neither the 50 V rating nor EPR, and asked about a
  connector with no cable it fails and the kernel logs `unknown error 256`.

## Attached devices

### Slot halves

From the kernel:

- A slot's two halves are on different controllers: USB 2.0 on the
  chipset, `0000:00:14.0`; SuperSpeed on the processor's Type-C controller,
  `0000:00:0d.0`.
- The kernel's port mapper links a root port to a Type-C connector by ACPI
  `physical_location`, so a `connector` or `peer` link appears only where
  the locations differ.
- A root port's `location` attribute reads the same on both halves of one
  slot.
- A USB bus number is enumeration order and names no controller.

#### Observed

| Setup | Reading |
|---|---|
| ACPI `physical_location`, all four Type-C connectors | identical, `unknown`/`upper`/`left`, so no root port carries a `connector` or `peer` link |
| `location`, `usb3-port5` and `usb2-port2` | both `0x80000004`; the pairing predicted three SuperSpeed ports after one was measured, all held |
| Kernel Type-C connector numbers against the EC's order and the USB order | follow neither |
| A hub behind a card | appears on both halves of one slot |
| HDMI expansion card as partner | sink, 5 V / 680 mA, VCONN on |
| USB 3 drive as partner | sink, 5 V / 1500 mA, no PD contract |

- Consequence: a slot is keyed by controller PCI address and root port.

### Expansion cards

- Framework's cards announce the names they are sold under: the `product`
  string, `Framework` as manufacturer, vendor id `32ac`.
- `framework_lib`'s version check sends `magic_unlock`, reads feature
  report `0xE0`, then calls `flashing_mode`, so the check as a whole leaves
  the card in flashing mode.
- `decode_fw_info` asserts the unlocked report's signature is `CY`.
- `framework_lib`'s update ends with a reset, after which the card
  reconnects under a new USB device number (`devnum`).

#### Observed

| Product id | `product` string |
|---|---|
| `0002` | `HDMI Expansion Card` |
| `0003` | `DisplayPort Expansion Card` |
| `0009` | `SD Expansion Card` |

| Setup | Reading |
|---|---|
| Feature report `0xE0` from an HDMI or DisplayPort card, no unlock sent | answered; signature `AA` instead of `CY`, otherwise the same layout: silicon id, a UID matching the USB serial, and a version matching `framework_tool --dp-hdmi-info` |
| Opening a DisplayPort card's hidraw node and reading report `0xE0`, three times in a row | 168 ms, then 75 ms and 71 ms; the rest of the bus walk took under 3 ms |

- Consequence: a card is named by what it announces. An id-to-name
  table buys nothing and risks a wrong name for a third-party device sharing
  a bridge chip's ids.
- Consequence: a card's firmware is asked once per connection, since a swap
  and an update both reconnect it.

### Network adapters

From the kernel:

- The interface sits in the net class under the USB interface,
  `2-2:1.0/net/<interface>`.
- `carrier` is refused on an interface set down with `ip link set … down`
  and reads `0` with the cable out; `operstate` reads `down` in both cases,
  so only `carrier` separates them.
- `speed` is refused on a driver that keeps no rate.
- `speed` and `duplex` are each the driver's own call. `r8152` and some
  other USB Ethernet drivers read PHY registers over USB control transfers
  on every call; the rest answer from the kernel's record.

#### Observed

| Setup | Reading |
|---|---|
| `speed` on `iwlwifi`, link up | refused |

### Storage bridges

From the kernel:

- Disks sit as SCSI devices under the USB interface,
  `2-3:1.0/host1/target1:0:0/1:0:0:N`.
- `size` is the block layer's count of 512-byte sectors, kept by the
  kernel, so reading it does not reach the drive.

#### Observed

| Setup | Reading |
|---|---|
| A bridge's devices beside the drive | a CD emulation, peripheral type `5`, with a size of its own; an image slot, type `0`, size `0` while empty, as a card reader's slot is |

- Consequence: a capacity is a device of type `0` whose `size` is not `0`.
  Type alone counts the empty slot, size alone the CD emulation.

### DisplayPort

- DRM connectors are the processor's Type-C outputs, each naming its own
  in its AUX channel: `card0-DP-1` is `AUX USBC1/DDI TC1/PHY TC1`, through
  TC4.
- Nothing in sysfs records the slot-to-connector pairing: the connectors'
  ACPI nodes carry no position, and the kernel's Type-C port has no
  DisplayPort device or connector link.
- The EC takes no part in it. `sakura`, `marigold`, `sunflower` and `dahlia`
  build with `CONFIG_USB_PD_ALTMODE_INTEL=n`, so the controllers enter the mode
  themselves and the TC output is settled past the EC.
- What the EC adds is a 30 s timeout: a partner whose VDM carries a
  Framework vendor and product id from `cypd_altmode_ids` (the HDMI and
  DisplayPort cards and five Framework power adapters) and has not entered
  DisplayPort mode by then has its port's mux set to safe and the
  controller's port deinitialized, printing `P<n>: Safe`. Both registers
  are vendor-specific to Framework's PD controller firmware, so the EC tree
  does not say what the deinit does. The timer is one deferred call for
  every port, re-armed by each matching VDM.
- Every board's branch carries the timeout: `cypress_pd_common.c` on the
  Zephyr boards, `board/hx20/cypress5525.c` and `board/hx30/cypress5525.c`
  on `hx20` and `hx30`.

#### Observed

| Setup | Reading |
|---|---|
| One USB-C DisplayPort monitor in the left rear, left front and right front slots | `DP-1` every time |
| HDMI card replugged with no display, well past `P1: Safe` | still on USB 2, runtime `active`; 4900 mV of VBUS measured on the port |

- Consequence: a connector does not name a slot; the board hands an output
  to whichever slot asks for one.
- Consequence: the timeout leaves an idle card powered and on the USB bus.

## Port enable

| | |
|---|---|
| Register | `PDPORT_ENABLE`, HPI address `0x2C`, one bit per port |
| Readback | the register itself |

Who writes it:

| Writer | Value | When |
|---|---|---|
| `framework_lib` `enable_ports` | `0b11` or `0b00` behind a boolean | on request |
| This app's daemon | one port's bit, the other as read | on request, never leaving a laptop with no port enabled, nor any machine with a port carrying video off while it may drive the only lit display, and not at all while the port's entry cannot be read, or a mask cannot be read and no other port is known to be on |
| The EC, `cypd_reset_pd_chip` | `0` only | the start of a controller reset: up to 650 ms for the ports to discharge, interrupts cleared, 1 s, then a chip reset that restarts the controller's firmware with its ports enabled |

- The EC never writes the mask back.
- The charge manager takes a port's supply from `cypd_update_port_state`,
  which runs on the controller's interrupts, and drops it otherwise only
  when `cypd_update_chips_state` marks the whole controller
  `CCG_STATE_NO_POWER`.
- The EC defines `CCG_PDPORT_DISABLE` (`0x00`) and `CCG_PDPORT_ENABLE`
  (`0x01`) and uses neither.

### Observed

| Setup | Reading |
|---|---|
| Write `0` | power, data and alternate mode stop; an attached display goes dark |
| Write `0b11` after that | the mask reads back, alternate mode returns, a source attached while off is negotiated without being unplugged |
| Write `0b01`, a charger on connector 0 and a USB drive on connector 1 | reads back `0b01`; the drive disconnects, the charger stays online |
| Write `0b10` after that | reads back `0b10`; the charger drops, the drive enumerates again without being unplugged |
| Write `0b11` after that | reads back `0b11`; the charger comes back online |
| UCSI through each of those writes | the partner, and its `ucsi-source-psy` supply's status and current, unchanged from before the first |
| Laptop 13 Pro, nothing attached, one port's bit cleared, the mask polled every 50 ms | still enabled 18 ms after the write returned, disabled by 85 ms |
| The same port's bit set again | enabled on the first read, 19 ms after |
| A USB dongle attached, its port turned off and back on through the daemon, with waits from 0 to 1.5 s between the two | the dongle enumerates again without being unplugged, in all 26 cycles logged |
| Laptop 13 Pro, a 100 W charger and a 90 W display supplying power on one controller's two ports, the machine charging from the charger, the charger's bit cleared | the machine stops charging and does not move to the display's supply |

- Consequence: each bit switches its own connector, so a single port of a
  controller can be turned off.
- Consequence: UCSI's view of a disabled port freezes with the
  controller's, so only the attached device itself shows the port is off.
- Consequence: a read straight after a write turning a port off can still
  find it enabled; the time an attached device takes to discharge is
  unmeasured.
- Consequence: turning off the port the machine charges from leaves the
  charge manager holding that port's supply, so the machine runs on battery
  with another supply attached until the port is turned back on.

## Persistence

| Event | Mask | Source |
|---|---|---|
| Suspend | stands | nothing in the EC writes the register outside a controller reset |
| Reboot | stands | the EC runs straight through a host reboot, so `board_reset_pd_mcu` is not reached |
| EC restart, Laptop 13 Pro | cleared, ports back | `sakura/project.conf` sets `CONFIG_PLATFORM_EC_PD_RESET_BEFORE_EC_REBOOT`, the one board in the tree that does; `board_reset_pd_mcu` then resets every controller on the EC's way into its own reboot |
| EC restart, other boards | stands while the controller keeps its supply | the `lotus`/`azalea`, `tulip`, `marigold`, `dogwood` and `lilac` branches have no `board_reset_pd_mcu` and write the register only from the `cypdctl reset` console command; on the `sunflower`/`dahlia` branch the hook compiles to a return |

### Observed

| Setup | Reading |
|---|---|
| Laptop 13 Pro, controller 1 disabled, through a suspend | its ports still off |
| The same, through a host reboot | its ports still off |
| The same, through `framework_tool --reboot-ec reboot` | its ports back |

- Consequence: on the Laptop 13 Pro a mask of zero on both controllers
  outlives a host reboot, and only an EC restart brings the ports back.

## Open

- Whether the ports come back after an EC restart because of the reset
  hook or because the controller lost its supply.
- Whether a controller keeps its supply through an EC restart on a board
  without the reset hook.
- Every observation above on a CCG5 or CCG6 controller.
- Two supplies on different controllers, the one charging turned off: the
  source predicts the same stall, untested.

## Sources

- [FrameworkComputer/EmbeddedController](https://github.com/FrameworkComputer/EmbeddedController)
  — the ChromiumOS EC fork these boards run. Under
  `zephyr/program/framework/`, `src/cypress_pd_common.c` and
  `include/cypress_pd_common.h` carry the controller registers, the
  port-enable write and the reset path; `src/board_host_command.c` the
  port-state and version host commands; `src/ucsi_port_*.c` and
  `sakura/src/ucsi_port.c` the per-board connector maps, selected in
  `CMakeLists.txt`; `src/usbc_5port_config.c` the Laptop 16's third
  controller; `lotus/src/gpu_configuration.c` the bay descriptor's parse
  and the built-in module descriptors, `include/lotus/gpu_configuration.h`
  its layout, and `lotus/src/ej889i.c` the AMD module's PD chip; and each
  board's `project.conf` its controller count and
  whether the controllers are reset before an EC reboot.
  `common/charge_manager.c` at the top level is `EC_CMD_USB_PD_POWER_INFO`.
- [FrameworkComputer/Framework-Laptop-16](https://github.com/FrameworkComputer/Framework-Laptop-16)
  — `Mainboard/Mainboard_Interfaces_Schematic_Framework_Laptop_16_7040_Series.pdf`
  for the connectors and their supplies.
- [FrameworkComputer/framework-system](https://github.com/FrameworkComputer/framework-system)
  — `framework_lib/src/ccgx/device.rs` for the controller addresses and the
  port-enable write, `framework_lib/src/power.rs` for the port-state
  printout and the alternate-mode bits, `framework_lib/src/ccgx/hid.rs` for
  the expansion card's firmware report.
- [Infineon/hpi](https://github.com/Infineon/hpi) — the vendor's own host-side
  HPI library, whose `cy_hpi_defines_default.h` publishes the register map in
  the clear: every port register's offset, name and units, including those the
  EC only prints. The specification the register map belongs to is under NDA.
