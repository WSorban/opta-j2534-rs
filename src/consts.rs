//! SAE J2534-1 05.00 numeric constants.
//!
//! Every constant maps directly to a value in the spec resource section (§9).
//! Section references are included on each item so you can cross-check the
//! original document without searching.

use std::ffi::{c_long, c_ulong};

// ============================================================================
// Return Values  (§9.16)
// ============================================================================

/// Function call was successful.
pub const STATUS_NOERROR: c_long                      = 0x00000000;
/// Device does not support this API function.
pub const ERR_NOT_SUPPORTED: c_long                   = 0x00000001;
/// The supplied `ChannelID` is not valid.
pub const ERR_INVALID_CHANNEL_ID: c_long              = 0x00000002;
/// `ProtocolID` value is invalid or unknown.
pub const ERR_PROTOCOL_ID_NOT_SUPPORTED: c_long       = 0x00000003;
/// A NULL pointer was supplied where a valid pointer is required.
pub const ERR_NULL_PARAMETER: c_long                  = 0x00000004;
/// A value in the `SCONFIG_LIST` structure is invalid, out of range, or not
/// applicable for the current channel.
pub const ERR_IOCTL_VALUE_NOT_SUPPORTED: c_long       = 0x00000005;
/// `Flags` value(s) are invalid, unknown, or not applicable for the current
/// channel.
pub const ERR_FLAG_NOT_SUPPORTED: c_long              = 0x00000006;
/// Undefined error — use [`PassThruGetLastError`] for a text description.
/// A fully compliant interface must never return this value.
pub const ERR_FAILED: c_long                          = 0x00000007;
/// The DLL has at some point failed to communicate with the pass-thru device,
/// even if it is not currently disconnected.
pub const ERR_DEVICE_NOT_CONNECTED: c_long            = 0x00000008;
/// The requested action could not be completed within the designated time.
pub const ERR_TIMEOUT: c_long                         = 0x00000009;
/// Message structure is invalid for the given `ChannelID` (see §7.2.4).
pub const ERR_INVALID_MSG: c_long                     = 0x0000000A;
/// The `TimeInterval` value is invalid or out of range for the current channel.
pub const ERR_TIME_INTERVAL_NOT_SUPPORTED: c_long     = 0x0000000B;
/// An allowed limit (filter count, channel count, voltage range, etc.) has been
/// exceeded.
pub const ERR_EXCEEDED_LIMIT: c_long                  = 0x0000000C;
/// The supplied `MsgID` is not valid.
pub const ERR_INVALID_MSG_ID: c_long                  = 0x0000000D;
/// The device is currently open by another caller.
pub const ERR_DEVICE_IN_USE: c_long                   = 0x0000000E;
/// The `IoctlID` value is invalid, unknown, or not applicable for the current
/// channel.
pub const ERR_IOCTL_ID_NOT_SUPPORTED: c_long          = 0x0000000F;
/// The receive buffer is empty; no data is available.
pub const ERR_BUFFER_EMPTY: c_long                    = 0x00000010;
/// The transmit buffer is full.
pub const ERR_BUFFER_FULL: c_long                     = 0x00000011;
/// A buffer overflow occurred and messages were lost.
pub const ERR_BUFFER_OVERFLOW: c_long                 = 0x00000012;
/// The pin number and/or connector is invalid or unknown.
pub const ERR_PIN_NOT_SUPPORTED: c_long               = 0x00000013;
/// The request would cause a resource conflict (e.g., a pin already in use).
pub const ERR_RESOURCE_CONFLICT: c_long               = 0x00000014;
/// The `ProtocolID` in the `PASSTHRU_MSG` does not match the `ProtocolID` from
/// the original `PassThruConnect` / `PassThruLogicalConnect` call.
pub const ERR_MSG_PROTOCOL_ID: c_long                 = 0x00000015;
/// The supplied `FilterID` is not valid.
pub const ERR_INVALID_FILTER_ID: c_long               = 0x00000016;
/// Attempted to queue a segmented ISO 15765 message whose network address or
/// `TxFlags` do not match the channel descriptor.
pub const ERR_MSG_NOT_ALLOWED: c_long                 = 0x00000017;
/// An attempt was made to create a duplicate where one is not allowed (e.g.,
/// duplicate logical channel address).
pub const ERR_NOT_UNIQUE: c_long                      = 0x00000018;
/// Baud rate is invalid or unachievable for the current channel.
pub const ERR_BAUDRATE_NOT_SUPPORTED: c_long          = 0x00000019;
/// `PassThruOpen` succeeded but the supplied `DeviceID` is no longer valid.
pub const ERR_INVALID_DEVICE_ID: c_long               = 0x0000001A;
/// `PassThruOpen` has not been successfully called.
pub const ERR_DEVICE_NOT_OPEN: c_long                 = 0x0000001B;
/// A parameter that is required to be NULL was not NULL.
pub const ERR_NULL_REQUIRED: c_long                   = 0x0000001C;
/// `FilterType` is invalid or unknown for the current channel.
pub const ERR_FILTER_TYPE_NOT_SUPPORTED: c_long       = 0x0000001D;
/// A parameter in the `SCONFIG_LIST` is not supported (invalid, unknown, or not
/// applicable for the current channel).
pub const ERR_IOCTL_PARAM_ID_NOT_SUPPORTED: c_long    = 0x0000001E;
/// Programming voltage is currently being applied to another pin.
pub const ERR_VOLTAGE_IN_USE: c_long                  = 0x0000001F;
/// The specified pin is already in use (voltage, ground, or another channel).
pub const ERR_PIN_IN_USE: c_long                      = 0x00000020;
/// Physical vehicle bus initialization failed.
pub const ERR_INIT_FAILED: c_long                     = 0x00000021;
/// Invalid device name or configuration issue prevented the device from opening.
/// Run the vendor configuration application to diagnose.
pub const ERR_OPEN_FAILED: c_long                     = 0x00000022;
/// The `DataBuffer` allocated by the application is too small for the received
/// message.
pub const ERR_BUFFER_TOO_SMALL: c_long                = 0x00000023;
/// A logical channel is not allowed for the designated physical channel and
/// protocol combination.
pub const ERR_LOG_CHAN_NOT_ALLOWED: c_long             = 0x00000024;
/// `SelectType` is invalid or unknown.
pub const ERR_SELECT_TYPE_NOT_SUPPORTED: c_long       = 0x00000025;
/// An API function was called before the previous call completed.
pub const ERR_CONCURRENT_API_CALL: c_long             = 0x00000026;
/// One or more elements in the channel descriptor structure are invalid or
/// incompatible with the current channel configuration.
pub const ERR_INVALID_CHANNEL_DESCRIPTOR: c_long      = 0x00000027;

// ============================================================================
// Protocol IDs  (§9.6)
// ============================================================================

/// SAE J1850 10.4 kbps VPW — GM / Chrysler CLASS2.
pub const J1850VPW: c_ulong         = 0x00000001;
/// SAE J1850 41.6 kbps PWM — Ford SCP.
pub const J1850PWM: c_ulong         = 0x00000002;
/// ISO 9141 and ISO 9141-2.
pub const ISO9141: c_ulong          = 0x00000003;
/// ISO 14230 — Keyword Protocol 2000 (KWP2000).
pub const ISO14230: c_ulong         = 0x00000004;
/// Raw CAN frames (no transport layer).
pub const CAN: c_ulong              = 0x00000005;
/// SAE J2610 — Chrysler SCI (engine/transmission, config A or B).
pub const J2610: c_ulong            = 0x00000007;
/// ISO 15765-2 flow-control transport layer overlaid on a CAN physical channel.
/// Used with [`PassThruLogicalConnect`].
pub const ISO15765_LOGICAL: c_ulong = 0x00000200;

// ============================================================================
// Connect <Flags> bits  (§9.7)
// ============================================================================

/// Bit 0 — ISO 15765 logical channel is full-duplex.
/// Only valid for `PassThruLogicalConnect`.
pub const FULL_DUPLEX: c_ulong       = 1 << 0;
/// Bit 8 — Transmit/receive 29-bit (extended) CAN IDs on CAN / ISO 15765
/// physical channels.  Ignored when [`CAN_ID_BOTH`] is set.
pub const CAN_29BIT_ID_FLAG: c_ulong = 1 << 8;
/// Bit 9 — Disable automatic checksum append/verify on ISO 9141 / ISO 14230
/// channels.  When set, the application manages the checksum itself.
pub const CHECKSUM_DISABLED: c_ulong = 1 << 9;
/// Bit 11 — Accept both 11-bit and 29-bit CAN IDs on the same physical channel.
/// When set, [`CAN_29BIT_ID_FLAG`] is ignored.
pub const CAN_ID_BOTH: c_ulong       = 1 << 11;
/// Bit 12 — Use K-line only for ISO 9141 / ISO 14230; do not drive the L-line.
pub const K_LINE_ONLY: c_ulong       = 1 << 12;

// ============================================================================
// <RxStatus> bits  (§9.1)
// ============================================================================

/// Bit 0 — Message was transmitted by this channel (loopback / echo).
pub const TX_MSG_TYPE: c_ulong         = 1 << 0;
/// Bit 1 — First byte / frame of an incoming message has been received
/// (Start indication).  See §7.2.6.
pub const START_OF_MESSAGE: c_ulong    = 1 << 1;
/// Bit 2 — A break signal was detected on the physical vehicle bus (Break
/// indication).  See §7.2.6.
pub const RX_BREAK: c_ulong            = 1 << 2;
/// Bit 3 — The corresponding message was successfully transmitted (TxDone
/// indication).  See §7.2.6.
pub const TX_SUCCESS: c_ulong          = 1 << 3;
/// Bit 4 — An ISO 15765 CAN frame was received with fewer than 8 data bytes
/// (padding violation).
pub const ISO15765_PADDING: c_ulong    = 1 << 4;
/// Bit 5 — Channel detected an error condition (ErrInd indication).
/// The first four bytes of `DataBuffer` contain the description code.  See §7.2.6.
pub const ERROR_INDICATION: c_ulong    = 1 << 5;
/// Bit 6 — A buffer overflow occurred prior to this message; data was lost.
pub const BUFFER_OVERFLOW_BIT: c_ulong = 1 << 6;
/// Bit 7 — ISO 15765-2 extended addressing is in use; the byte immediately
/// after the CAN ID is the extended address.
pub const ISO15765_ADDR_TYPE: c_ulong  = 1 << 7;
/// Bit 8 — Message uses a 29-bit (extended) CAN ID.
/// Shared with the `TxFlags` and connect `Flags` fields.
pub const CAN_29BIT_ID: c_ulong        = 1 << 8;
/// Bit 9 — A transmission that requested a TxDone indication has failed
/// (TxFailed indication).  See §7.2.6.
pub const TX_FAILED: c_ulong           = 1 << 9;

// ============================================================================
// <TxFlags> bits  (§9.2)
// ============================================================================

/// Bit 6 — Pad the outgoing ISO 15765 frame(s) to a full CAN frame using the
/// value set by [`ISO15765_PAD_VALUE`].
pub const ISO15765_FRAME_PAD: c_ulong  = 1 << 6;
// Bit 7: ISO15765_ADDR_TYPE — shared with RxStatus; see that constant.
// Bit 8: CAN_29BIT_ID       — shared with RxStatus / connect Flags; see above.
/// Bit 9 — ISO 9141 / ISO 14230 only: after an ECU response, wait only
/// `P3_MIN` before the next request instead of `max(P2_MAX, P3_MIN)`.
/// Reduces programming time when exactly one response is expected.
pub const WAIT_P3_MIN_ONLY: c_ulong    = 1 << 9;
/// Bit 22 — SAE J2610 half-duplex mode: the ECU echoes each transmitted byte;
/// wait for and verify the echo before sending the next byte.
pub const SCI_MODE: c_ulong            = 1 << 22;
/// Bit 23 — SAE J2610 only: apply 20 V programming voltage after the message
/// is transmitted, as specified in SAE J2610.
pub const SCI_TX_VOLTAGE: c_ulong      = 1 << 23;

// ============================================================================
// Connector  (§9.8)
// ============================================================================

/// The standard SAE J1962 OBD-II diagnostic connector.
pub const J1962_CONNECTOR: c_ulong = 0x00000001;

// ============================================================================
// Filter types  (§9.11)
// ============================================================================

/// Allow matching messages to pass on to the receive queue (subject to any
/// block filters).
pub const PASS_FILTER: c_ulong  = 0x00000001;
/// Discard matching messages so they never reach the receive queue.
pub const BLOCK_FILTER: c_ulong = 0x00000002;

// ============================================================================
// Select type  (§9.10)
// ============================================================================

/// Monitor channels for readable messages or indications.
/// The only valid value for the `SelectType` parameter of
/// [`PassThruSelect`].
pub const READABLE_TYPE: c_ulong = 0x00000001;

// ============================================================================
// Voltage values  (§9.12)
// ============================================================================

/// Short the pin to ground (pin 15 of the J1962 connector only).
pub const SHORT_TO_GROUND: c_ulong = 0xFFFFFFFE;
/// Disconnect the programmable voltage generator or ground from the pin,
/// returning it to high-impedance state.
pub const PIN_OFF: c_ulong         = 0xFFFFFFFF;

// ============================================================================
// IOCTL IDs  (§9.13)
// ============================================================================

/// Read one or more channel configuration parameters.  `InputPtr` →
/// `SCONFIG_LIST`.
pub const GET_CONFIG: c_ulong                         = 0x00000001;
/// Write one or more channel configuration parameters.  `InputPtr` →
/// `SCONFIG_LIST`.
pub const SET_CONFIG: c_ulong                         = 0x00000002;
/// Read the voltage on pin 16 (unswitched battery) of the J1962 connector.
/// `InputPtr` → `RESOURCE_STRUCT`; `OutputPtr` → `u32` millivolts.
pub const READ_PIN_VOLTAGE: c_ulong                   = 0x00000003;
/// Initiate a 5-baud slow-init sequence on ISO 9141 / ISO 14230 channels.
/// `InputPtr` → `SBYTE_ARRAY` (address byte); `OutputPtr` → `SBYTE_ARRAY`
/// (keyword bytes).
pub const FIVE_BAUD_INIT: c_ulong                     = 0x00000004;
/// Initiate a fast-init (25 ms low / 25 ms high) sequence on ISO 9141 /
/// ISO 14230 channels.  `InputPtr` → optional `PASSTHRU_MSG` (wake-up
/// frame); `OutputPtr` → optional `PASSTHRU_MSG` (first response).
pub const FAST_INIT: c_ulong                          = 0x00000005;
/// Discard all messages currently queued in the channel transmit queue.
pub const CLEAR_TX_QUEUE: c_ulong                     = 0x00000007;
/// Discard all messages currently queued in the channel receive queue.
pub const CLEAR_RX_QUEUE: c_ulong                     = 0x00000008;
/// Stop and remove all periodic messages on the channel.
pub const CLEAR_PERIODIC_MSGS: c_ulong                = 0x00000009;
/// Remove all message filters on the channel, reverting to the default
/// block-all state.
pub const CLEAR_MSG_FILTERS: c_ulong                  = 0x0000000A;
/// Clear the SAE J1850 PWM functional message lookup table.
pub const CLEAR_FUNCT_MSG_LOOKUP_TABLE: c_ulong       = 0x0000000B;
/// Add one or more functional addresses to the SAE J1850 PWM functional
/// message lookup table.  `InputPtr` → `SBYTE_ARRAY`.
pub const ADD_TO_FUNCT_MSG_LOOKUP_TABLE: c_ulong      = 0x0000000C;
/// Delete one or more functional addresses from the SAE J1850 PWM functional
/// message lookup table.  `InputPtr` → `SBYTE_ARRAY`.
pub const DELETE_FROM_FUNCT_MSG_LOOKUP_TABLE: c_ulong = 0x0000000D;
/// Read back the voltage currently set by [`PassThruSetProgrammingVoltage`].
/// `OutputPtr` → `u32` millivolts.
pub const READ_PROG_VOLTAGE: c_ulong                  = 0x0000000E;
/// Restore a CAN controller from BUS-OFF to BUS-ON without restarting the
/// channel.
pub const BUS_ON: c_ulong                             = 0x0000000F;

// ============================================================================
// GET_CONFIG / SET_CONFIG parameter IDs  (§9.14)
// ============================================================================

/// Channel baud rate.  See Table 25 for valid values per protocol.
pub const DATA_RATE: c_ulong                = 0x00000001;
/// SAE J1850 PWM node address in the physical layer (0x00–0xFF; default 0xF0).
pub const NODE_ADDRESS: c_ulong             = 0x00000004;
/// SAE J1850 PWM bus line selection.  Values: [`BUS_NORMAL`], [`BUS_PLUS`],
/// [`BUS_MINUS`].
pub const NETWORK_LINE: c_ulong             = 0x00000005;
/// Reserved — do not use (§9.14).
pub const P1_MIN: c_ulong                   = 0x00000006;
/// Maximum inter-byte time for ECU responses on ISO 9141 / ISO 14230
/// (0.5 ms/bit; default 40 → 20 ms).
pub const P1_MAX: c_ulong                   = 0x00000007;
/// Reserved — do not use (§9.14).
pub const P2_MIN: c_ulong                   = 0x00000008;
/// Maximum wait for an ECU response before transmitting the next request on
/// ISO 9141 / ISO 14230 (0.5 ms/bit; default 100 → 50 ms).
/// Not checked for violations by the pass-thru interface.
pub const P2_MAX: c_ulong                   = 0x00000009;
/// Minimum time between end of last ECU response and the next request on
/// ISO 9141 / ISO 14230 (0.5 ms/bit; default 110 → 55 ms, ±0.5 ms accuracy).
pub const P3_MIN: c_ulong                   = 0x0000000A;
/// Reserved — do not use (§9.14).
pub const P3_MAX: c_ulong                   = 0x0000000B;
/// Inter-byte time for pass-thru interface requests on ISO 9141 / ISO 14230
/// (0.5 ms/bit; default 10 → 5 ms, ±0.5 ms accuracy).
pub const P4_MIN: c_ulong                   = 0x0000000C;
/// Reserved — do not use (§9.14).
pub const P4_MAX: c_ulong                   = 0x0000000D;
/// Maximum time from end of the address byte to start of synchronization
/// pattern on ISO 9141 / ISO 14230 (1 ms/bit; default 300 ms).
pub const W1_MAX: c_ulong                   = 0x0000000E;
/// Maximum time from end of synchronization pattern to start of key byte 1
/// on ISO 9141 / ISO 14230 (1 ms/bit; default 20 ms).
pub const W2_MAX: c_ulong                   = 0x0000000F;
/// Maximum time between key byte 1 and key byte 2 on ISO 9141 / ISO 14230
/// (1 ms/bit; default 20 ms).
pub const W3_MAX: c_ulong                   = 0x00000010;
/// Minimum time between key byte 2 and its inversion from the pass-thru
/// interface on ISO 9141 / ISO 14230 (1 ms/bit; default 25 ms).
pub const W4_MIN: c_ulong                   = 0x00000011;
/// Minimum bus idle time before the ISO 14230 address byte is transmitted
/// (1 ms/bit; default 300 ms).
pub const W5_MIN: c_ulong                   = 0x00000012;
/// Minimum bus idle time before a fast-init sequence on ISO 9141 / ISO 14230
/// (1 ms/bit; default 300 ms).
pub const TIDLE: c_ulong                    = 0x00000013;
/// Duration of the low pulse in fast initialization on ISO 9141 / ISO 14230
/// (1 ms/bit; default 25 ms).
pub const TINIL: c_ulong                    = 0x00000014;
/// Duration of the wake-up high pulse in fast initialization on ISO 9141 /
/// ISO 14230 (1 ms/bit; default 50 ms).
pub const TWUP: c_ulong                     = 0x00000015;
/// UART parity on ISO 9141 / ISO 14230.  Values: [`NO_PARITY`],
/// [`ODD_PARITY`], [`EVEN_PARITY`].
pub const PARITY: c_ulong                   = 0x00000016;
/// Minimum bus idle time before the ISO 9141 5-baud address byte is
/// transmitted (1 ms/bit; default 300 ms).
pub const W0_MIN: c_ulong                   = 0x00000019;
/// Maximum inter-byte echo timeout on SAE J2610 (1 ms/bit; default 20 ms).
pub const T1_MAX: c_ulong                   = 0x0000001A;
/// Minimum delay between the echoed byte and the next transmit byte in
/// J2610 half-duplex mode (1 ms/bit; default 0 ms).
pub const T2_MIN: c_ulong                   = 0x0000001B;
/// Maximum inter-byte time for ECU responses on SAE J2610 (1 ms/bit;
/// default 20 ms).
pub const T4_MAX: c_ulong                   = 0x0000001C;
/// Minimum delay between transmitted bytes in J2610 full-duplex mode
/// (1 ms/bit; default 0 ms).
pub const T5_MIN: c_ulong                   = 0x0000001D;
/// ISO 15765-2 block size the pass-thru reports to the vehicle in flow control
/// frames (0 = send all frames without waiting; default 0).
pub const ISO15765_BS: c_ulong              = 0x0000001E;
/// ISO 15765-2 STmin the pass-thru reports to the vehicle in flow control
/// frames (default 0 ms).
pub const ISO15765_STMIN: c_ulong           = 0x0000001F;
/// UART data bits.  Values: [`DATA_BITS_8`], [`DATA_BITS_7`].
pub const DATA_BITS: c_ulong                = 0x00000020;
/// ISO 9141 5-baud initialization mode.  Values: [`ISO_STD_INIT`],
/// [`ISO_INV_KB2`], [`ISO_INV_ADD`], [`ISO_9141_STD`].
pub const FIVE_BAUD_MOD: c_ulong            = 0x00000021;
/// ISO 15765-2 block size transmitted by the pass-thru interface in its own
/// flow control frames (separate from [`ISO15765_BS`] which controls what is
/// reported to the vehicle).
pub const BS_TX: c_ulong                    = 0x00000022;
/// ISO 15765-2 STmin transmitted by the pass-thru interface in its own flow
/// control frames.
pub const STMIN_TX: c_ulong                 = 0x00000023;
/// Maximum response delay from the ECU after a valid J2610 request
/// (1 ms/bit; default 50 ms).
pub const T3_MAX: c_ulong                   = 0x00000024;
/// Maximum number of consecutive ISO 15765-2 WAIT flow control frames the
/// pass-thru will accept during a segmented transmit (0x00–0xFF; default 0xFF).
pub const ISO15765_WAIT_LIMIT: c_ulong      = 0x00000025;
/// Reserved — do not use (§9.14).
pub const W1_MIN: c_ulong                   = 0x00000026;
/// Reserved — do not use (§9.14).
pub const W2_MIN: c_ulong                   = 0x00000027;
/// Reserved — do not use (§9.14).
pub const W3_MIN: c_ulong                   = 0x00000028;
/// Maximum time between inverse of key byte 2 from the pass-thru and the
/// inverse of the address byte from the ECU on ISO 9141 / ISO 14230
/// (1 ms/bit; default 50 ms).
pub const W4_MAX: c_ulong                   = 0x00000029;
/// Minimum time the pass-thru waits before sending the next ISO 15765-2 flow
/// control frame (1 ms/bit; default 0 ms).
pub const N_BR_MIN: c_ulong                 = 0x0000002A;
/// Pad byte value used when [`ISO15765_FRAME_PAD`] is set in `TxFlags`
/// (0x00–0xFF; default 0x00).
pub const ISO15765_PAD_VALUE: c_ulong       = 0x0000002B;
/// Maximum time the pass-thru will attempt to transmit any ISO 15765-2 N_PDU
/// on the sender side (SF, FF, CF) (1 ms/bit; default 1000 ms).
pub const N_AS_MAX: c_ulong                 = 0x0000002C;
/// Maximum time the pass-thru will attempt to transmit any ISO 15765-2 N_PDU
/// on the receiver side (FC) (1 ms/bit; default 1000 ms).
pub const N_AR_MAX: c_ulong                 = 0x0000002D;
/// Maximum time the pass-thru will wait to receive the next ISO 15765-2 flow
/// control frame (1 ms/bit; default 1000 ms).
pub const N_BS_MAX: c_ulong                 = 0x0000002E;
/// Maximum time the pass-thru will wait for the next ISO 15765-2 consecutive
/// frame (1 ms/bit; default 1000 ms).
pub const N_CR_MAX: c_ulong                 = 0x0000002F;
/// Minimum time the pass-thru waits between receiving a flow control N_PDU
/// and sending the first consecutive frame N_PDU (1 ms/bit; default 0 ms).
pub const N_CS_MIN: c_ulong                 = 0x00000030;
/// When set to [`ENABLE_ECHO`], transmitted CAN frames on an ISO 15765
/// logical channel are also echoed into the receive queue of the associated
/// CAN physical channel.
pub const ECHO_PHYSICAL_CHANNEL_TX: c_ulong = 0x00000031;

// ============================================================================
// Pre-defined config values  (§9.15)
// ============================================================================

/// [`NETWORK_LINE`]: communicate on both BUS+ and BUS− (default).
pub const BUS_NORMAL: c_ulong   = 0x00000000;
/// [`NETWORK_LINE`]: communicate on BUS+ only.
pub const BUS_PLUS: c_ulong     = 0x00000001;
/// [`NETWORK_LINE`]: communicate on BUS− only.
pub const BUS_MINUS: c_ulong    = 0x00000002;
/// [`PARITY`]: no parity bit (default).
pub const NO_PARITY: c_ulong    = 0x00000000;
/// [`PARITY`]: odd parity.
pub const ODD_PARITY: c_ulong   = 0x00000001;
/// [`PARITY`]: even parity.
pub const EVEN_PARITY: c_ulong  = 0x00000002;
/// [`DATA_BITS`]: 8 data bits (default).
pub const DATA_BITS_8: c_ulong  = 0x00000000;
/// [`DATA_BITS`]: 7 data bits.
pub const DATA_BITS_7: c_ulong  = 0x00000001;
/// [`FIVE_BAUD_MOD`]: standard ISO 9141-2 / ISO 14230 initialization.
pub const ISO_STD_INIT: c_ulong = 0x00000000;
/// [`FIVE_BAUD_MOD`]: invert key byte 2 echo.
pub const ISO_INV_KB2: c_ulong  = 0x00000001;
/// [`FIVE_BAUD_MOD`]: invert address byte echo.
pub const ISO_INV_ADD: c_ulong  = 0x00000002;
/// [`FIVE_BAUD_MOD`]: ISO 9141 standard (no key byte inversion).
pub const ISO_9141_STD: c_ulong = 0x00000003;
/// [`ECHO_PHYSICAL_CHANNEL_TX`]: disable physical channel TX echo (default).
pub const DISABLE_ECHO: c_ulong = 0x00000000;
/// [`ECHO_PHYSICAL_CHANNEL_TX`]: enable physical channel TX echo.
pub const ENABLE_ECHO: c_ulong  = 0x00000001;

// ============================================================================
// DeviceAvailable  (§9.3)
// ============================================================================

/// Device availability could not be determined.
pub const DEVICE_STATE_UNKNOWN: c_ulong = 0x00000000;
/// Device exists and is not currently open.
pub const DEVICE_AVAILABLE: c_ulong     = 0x00000001;
/// Device is currently open by an application.
pub const DEVICE_IN_USE_VAL: c_ulong    = 0x00000002;

// ============================================================================
// DeviceDLLFWStatus  (§9.4)
// ============================================================================

/// DLL / firmware compatibility could not be determined.
pub const DEVICE_DLL_FW_COMPATIBILTY_UNKNOWN: c_ulong = 0x00000000;
/// DLL and firmware are compatible.
pub const DEVICE_DLL_FW_COMPATIBLE: c_ulong            = 0x00000001;
/// Either the DLL or the firmware is out of date or incompatible.
pub const DEVICE_DLL_OR_FW_NOT_COMPATIBLE: c_ulong     = 0x00000002;
/// The DLL is out of date or incompatible with the current firmware.
pub const DEVICE_DLL_NOT_COMPATIBLE: c_ulong           = 0x00000003;
/// The firmware is out of date or incompatible with the current DLL.
pub const DEVICE_FW_NOT_COMPATIBLE: c_ulong            = 0x00000004;

// ============================================================================
// DeviceConnectedMedia  (§9.5)
// ============================================================================

/// Connection type could not be determined.
pub const DEVICE_CONN_UNKNOWN: c_ulong  = 0x00000000;
/// Device is connected wirelessly (Bluetooth, 802.11, etc.).
pub const DEVICE_CONN_WIRELESS: c_ulong = 0x00000001;
/// Device is connected via a wired interface (USB, Ethernet, RS-232, etc.).
pub const DEVICE_CONN_WIRED: c_ulong    = 0x00000002;

// ============================================================================
// ErrInd description codes  (§9.9)
// ============================================================================

/// The channel is unable to participate in bus communication (e.g., CAN
/// BUS-OFF).  Delivered via an ErrInd indication on both the physical channel
/// and all of its associated logical channels.
pub const LINK_DOWN: c_ulong = 0x00000001;
