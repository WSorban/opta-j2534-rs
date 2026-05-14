//! SAE J2534-1 04.04 (DEC2004) numeric constants.
//!
//! Every constant maps directly to a value in the specification.
//! Figure references correspond to the December 2004 revision of SAE J2534-1.

use std::ffi::{c_long, c_ulong};

// ============================================================================
// Return Values  (Figure 49)
// ============================================================================

/// Function call was successful.
pub const STATUS_NOERROR: c_long             = 0x00;
/// Device does not support requested functionality mandated in this document.
/// Device is not fully SAE J2534 compliant.
pub const ERR_NOT_SUPPORTED: c_long          = 0x01;
/// Invalid `ChannelID` value.
pub const ERR_INVALID_CHANNEL_ID: c_long     = 0x02;
/// Invalid `ProtocolID` value, unsupported `ProtocolID`, or resource conflict
/// (e.g., trying to connect mutually exclusive protocols).
pub const ERR_INVALID_PROTOCOL_ID: c_long    = 0x03;
/// NULL pointer supplied where a valid pointer is required.
pub const ERR_NULL_PARAMETER: c_long         = 0x04;
/// Invalid value for an IOCTL parameter.
pub const ERR_INVALID_IOCTL_VALUE: c_long    = 0x05;
/// Invalid flag values.
pub const ERR_INVALID_FLAGS: c_long          = 0x06;
/// Undefined error — use [`PassThruGetLastError`] for a text description.
pub const ERR_FAILED: c_long                 = 0x07;
/// Unable to communicate with the pass-thru device.
pub const ERR_DEVICE_NOT_CONNECTED: c_long   = 0x08;
/// Operation timed out.  The actual number of messages read/written is placed
/// in the `pNumMsgs` output parameter.
pub const ERR_TIMEOUT: c_long                = 0x09;
/// Invalid message structure.  See §8 (Message Structure).
pub const ERR_INVALID_MSG: c_long            = 0x0A;
/// Invalid `TimeInterval` value.
pub const ERR_INVALID_TIME_INTERVAL: c_long  = 0x0B;
/// Exceeded maximum number of message IDs or allocated space.
pub const ERR_EXCEEDED_LIMIT: c_long         = 0x0C;
/// Invalid `MsgID` value.
pub const ERR_INVALID_MSG_ID: c_long         = 0x0D;
/// Device is currently open.
pub const ERR_DEVICE_IN_USE: c_long          = 0x0E;
/// Invalid `IoctlID` value.
pub const ERR_INVALID_IOCTL_ID: c_long       = 0x0F;
/// Protocol message buffer empty; no messages available to read.
pub const ERR_BUFFER_EMPTY: c_long           = 0x10;
/// Protocol message buffer full.  All messages specified may not have been
/// transmitted.
pub const ERR_BUFFER_FULL: c_long            = 0x11;
/// Buffer overflow occurred and messages were lost.
pub const ERR_BUFFER_OVERFLOW: c_long        = 0x12;
/// Invalid pin number, pin already in use, or voltage already applied to a
/// different pin.
pub const ERR_PIN_INVALID: c_long            = 0x13;
/// Channel number is currently connected.
pub const ERR_CHANNEL_IN_USE: c_long         = 0x14;
/// Protocol type in the message does not match the protocol associated with
/// the `ChannelID`.
pub const ERR_MSG_PROTOCOL_ID: c_long        = 0x15;
/// Invalid `FilterID` value.
pub const ERR_INVALID_FILTER_ID: c_long      = 0x16;
/// No flow control filter set or matched (ISO 15765 only).
pub const ERR_NO_FLOW_CONTROL: c_long        = 0x17;
/// A CAN ID in `pPatternMsg` or `pFlowControlMsg` matches an ID in an
/// existing `FLOW_CONTROL_FILTER`.
pub const ERR_NOT_UNIQUE: c_long             = 0x18;
/// Desired baud rate cannot be achieved within the tolerance specified in §6.5.
pub const ERR_INVALID_BAUDRATE: c_long       = 0x19;
/// Device ID is not valid (PassThruOpen was not called, or the device ID
/// has been invalidated).
pub const ERR_INVALID_DEVICE_ID: c_long      = 0x1A;

// ============================================================================
// Protocol IDs  (Figure 8)
// ============================================================================

/// SAE J1850 10.4 kbps VPW — GM / DaimlerChrysler CLASS2.
pub const J1850VPW: c_ulong     = 0x01;
/// SAE J1850 41.6 kbps PWM — Ford SCP.
pub const J1850PWM: c_ulong     = 0x02;
/// ISO 9141 and ISO 9141-2.
pub const ISO9141: c_ulong      = 0x03;
/// ISO 14230-4 — Keyword Protocol 2000 (KWP2000).
pub const ISO14230: c_ulong     = 0x04;
/// Raw CAN frames (flow control not handled automatically by the interface).
pub const CAN: c_ulong          = 0x05;
/// ISO 15765-2 with automatic flow control (see Appendix A).
pub const ISO15765: c_ulong     = 0x06;
/// SAE J2610 (DaimlerChrysler SCI) — Configuration A for engine.
pub const SCI_A_ENGINE: c_ulong = 0x07;
/// SAE J2610 (DaimlerChrysler SCI) — Configuration A for transmission.
pub const SCI_A_TRANS: c_ulong  = 0x08;
/// SAE J2610 (DaimlerChrysler SCI) — Configuration B for engine.
pub const SCI_B_ENGINE: c_ulong = 0x09;
/// SAE J2610 (DaimlerChrysler SCI) — Configuration B for transmission.
pub const SCI_B_TRANS: c_ulong  = 0x0A;

// ============================================================================
// Connect <Flags> bits  (Figure 7)
// ============================================================================

/// Bit 8 — CAN ID type for CAN and ISO 15765.
/// 0 = 11-bit standard ID; 1 = 29-bit extended ID.
/// Also see [`CAN_ID_BOTH`].
pub const CAN_29BIT_ID: c_ulong         = 1 << 8;
/// Bit 9 — Checksum control for ISO 9141 and ISO 14230.
/// 0 = interface generates and verifies checksum.
/// 1 = interface treats entire message as data (no checksum).
pub const ISO9141_NO_CHECKSUM: c_ulong  = 1 << 9;
/// Bit 11 — CAN ID support: accept both standard (11-bit) and extended
/// (29-bit) IDs.  When set, bit 8 ([`CAN_29BIT_ID`]) determines which type
/// has higher priority if the hardware can prioritize.
pub const CAN_ID_BOTH: c_ulong          = 1 << 11;
/// Bit 12 — L-line usage for ISO 9141 / ISO 14230 initialization.
/// 0 = use both L-line and K-line; 1 = use K-line only.
pub const K_LINE_ONLY: c_ulong          = 1 << 12;

// ============================================================================
// <RxStatus> bits  (Figure 43)
// ============================================================================

/// Bit 0 — Message source: 0 = received from another node on the bus;
/// 1 = echo of a message transmitted by this pass-thru device (loopback).
pub const TX_MSG_TYPE: c_ulong            = 1 << 0;
/// Bit 1 — Start-of-message indication: first byte of an ISO 9141 /
/// ISO 14230 message, or the first frame of an ISO 15765 multi-frame message.
pub const START_OF_MESSAGE: c_ulong       = 1 << 1;
/// Bit 2 — Break indication received (SAE J2610 / SCI and SAE J1850 VPW only).
pub const RX_BREAK: c_ulong               = 1 << 2;
/// Bit 3 — ISO 15765 TxDone indication: the request was transmitted
/// successfully.  `DataSize` bytes contain the CAN ID (and extended address
/// if applicable).
pub const TX_INDICATION: c_ulong          = 1 << 3;
/// Bit 4 — ISO 15765 padding error: a CAN frame was received with fewer than
/// 8 data bytes.
pub const ISO15765_PADDING_ERROR: c_ulong = 1 << 4;
/// Bit 7 — ISO 15765-2 extended addressing in use: the first byte after the
/// CAN ID is the extended address.
pub const ISO15765_ADDR_TYPE: c_ulong     = 1 << 7;
/// Bit 8 — Message uses a 29-bit (extended) CAN ID.
pub const CAN_29BIT_ID_RX: c_ulong        = 1 << 8;

// ============================================================================
// <TxFlags> bits  (Figure 45)
// ============================================================================

/// Bit 6 — ISO 15765-2 frame padding: pad all flow-controlled messages to a
/// full 8-byte CAN frame using zeroes.
pub const ISO15765_FRAME_PAD: c_ulong   = 1 << 6;
// Bit 7: ISO15765_ADDR_TYPE — shared with RxStatus (see above).
// Bit 8: CAN_29BIT_ID       — shared with RxStatus and connect Flags.
/// Bit 9 — Modified ISO 14230 message timing: after a response is received
/// for a physical request, reduce the wait time to P3_MIN only (ignoring
/// P2_MAX).  Decreases programming time when only one response is expected.
pub const WAIT_P3_MIN_ONLY: c_ulong     = 1 << 9;
/// Bit 22 — SAE J2610 transmit mode: 0 = full-duplex (ECU does not echo);
/// 1 = half-duplex (ECU echoes each byte before the next is sent).
pub const SCI_MODE: c_ulong             = 1 << 22;
/// Bit 23 — SAE J2610 programming voltage: apply 20 V after message transmit,
/// as specified in SAE J2610.
pub const SCI_TX_VOLTAGE: c_ulong       = 1 << 23;

// ============================================================================
// Filter types  (Figure 18)
// ============================================================================

/// Allow matching messages into the receive queue.
/// Only valid on non-ISO 15765 channels.
pub const PASS_FILTER: c_ulong         = 0x00000001;
/// Keep matching messages out of the receive queue.
/// Only valid on non-ISO 15765 channels.
pub const BLOCK_FILTER: c_ulong        = 0x00000002;
/// Allow matching messages into the receive queue and define an outgoing flow
/// control message for the ISO 15765-2 flow control mechanism.
/// Only valid on ISO 15765 channels.
pub const FLOW_CONTROL_FILTER: c_ulong = 0x00000003;

// ============================================================================
// Voltage values  (Figure 21)
// ============================================================================

/// Short pin 15 to ground (limited to 300 mA).
pub const SHORT_TO_GROUND: c_ulong = 0xFFFFFFFE;
/// Disconnect the programmable voltage generator from the pin (high impedance
/// ≥ 500 kΩ).
pub const VOLTAGE_OFF: c_ulong     = 0xFFFFFFFF;

// ============================================================================
// IOCTL IDs  (Figure 25)
// ============================================================================

/// Read one or more channel configuration parameters.  `InputPtr` →
/// `SCONFIG_LIST`.
pub const GET_CONFIG: c_ulong                         = 0x01;
/// Write one or more channel configuration parameters.  `InputPtr` →
/// `SCONFIG_LIST`.
pub const SET_CONFIG: c_ulong                         = 0x02;
/// Read the voltage on pin 16 of the SAE J1962 connector.  `OutputPtr` →
/// `unsigned long` (millivolts, rounded to nearest 0.1 V).
pub const READ_VBATT: c_ulong                         = 0x03;
/// Initiate a 5-baud slow-init sequence.  `InputPtr` → `SBYTE_ARRAY`
/// (address byte); `OutputPtr` → `SBYTE_ARRAY` (keyword bytes).
pub const FIVE_BAUD_INIT: c_ulong                     = 0x04;
/// Initiate a fast-init sequence.  `InputPtr` → optional `PASSTHRU_MSG`
/// (wake-up frame); `OutputPtr` → optional `PASSTHRU_MSG` (first response).
pub const FAST_INIT: c_ulong                          = 0x05;
/// Discard all messages in the channel transmit queue.
pub const CLEAR_TX_BUFFER: c_ulong                    = 0x07;
/// Discard all messages in the channel receive queue.
pub const CLEAR_RX_BUFFER: c_ulong                    = 0x08;
/// Stop and remove all periodic messages on the channel.
pub const CLEAR_PERIODIC_MSGS: c_ulong                = 0x09;
/// Remove all message filters on the channel.
pub const CLEAR_MSG_FILTERS: c_ulong                  = 0x0A;
/// Clear the SAE J1850 PWM functional message lookup table.
pub const CLEAR_FUNCT_MSG_LOOKUP_TABLE: c_ulong       = 0x0B;
/// Add a functional address to the SAE J1850 PWM lookup table.
/// `InputPtr` → `SBYTE_ARRAY`.
pub const ADD_TO_FUNCT_MSG_LOOKUP_TABLE: c_ulong      = 0x0C;
/// Delete a functional address from the SAE J1850 PWM lookup table.
/// `InputPtr` → `SBYTE_ARRAY`.
pub const DELETE_FROM_FUNCT_MSG_LOOKUP_TABLE: c_ulong = 0x0D;
/// Read the feedback of the voltage set by `PassThruSetProgrammingVoltage`.
/// `OutputPtr` → `unsigned long` (millivolts).
pub const READ_PROG_VOLTAGE: c_ulong                  = 0x0E;

// ============================================================================
// GET_CONFIG / SET_CONFIG parameter IDs  (Figure 30)
// ============================================================================

/// Channel baud rate in bits per second.  Valid range: 5–500 000.
/// Returns `ERR_INVALID_IOCTL_VALUE` if the requested rate cannot be achieved
/// within the tolerance specified in §6.5.
pub const DATA_RATE: c_ulong          = 0x01;
/// Enable / disable transmit loopback into the receive queue.
/// 0 = off (default); 1 = on.  When on, transmitted messages (including
/// periodic) are echoed into the receive queue after successful transmission.
pub const LOOPBACK: c_ulong           = 0x03;
/// SAE J1850 PWM node address in the physical layer (0x00–0xFF).
pub const NODE_ADDRESS: c_ulong       = 0x04;
/// SAE J1850 PWM bus line selection.  Values: [`BUS_NORMAL`], [`BUS_PLUS`],
/// [`BUS_MINUS`].
pub const NETWORK_LINE: c_ulong       = 0x05;
/// ISO 9141 / ISO 14230 minimum inter-byte time for ECU responses.
/// Not used by the interface; application shall not get or set this value.
pub const P1_MIN: c_ulong             = 0x06;
/// ISO 9141 / ISO 14230 maximum inter-byte time for ECU responses
/// (0.5 ms/bit; default 40 → 20 ms).
pub const P1_MAX: c_ulong             = 0x07;
/// ISO 9141 / ISO 14230 minimum time between tester request and ECU response.
/// Not used by the interface; application shall not get or set this value.
pub const P2_MIN: c_ulong             = 0x08;
/// ISO 9141 / ISO 14230 maximum time between tester request and ECU response.
/// Not used by the interface; application shall not get or set this value.
pub const P2_MAX: c_ulong             = 0x09;
/// ISO 9141 / ISO 14230 minimum time between end of last ECU response and
/// start of next tester request (0.5 ms/bit; default 110 → 55 ms).
pub const P3_MIN: c_ulong             = 0x0A;
/// ISO 9141 / ISO 14230 maximum time between end of ECU response and next
/// tester request.  Not used by the interface.
pub const P3_MAX: c_ulong             = 0x0B;
/// ISO 9141 / ISO 14230 minimum inter-byte time for tester requests
/// (0.5 ms/bit; default 10 → 5 ms).
pub const P4_MIN: c_ulong             = 0x0C;
/// ISO 9141 / ISO 14230 maximum inter-byte time for tester requests.
/// Not used by the interface.
pub const P4_MAX: c_ulong             = 0x0D;
/// ISO 9141 / ISO 14230 maximum time from end of address byte to start of
/// synchronization pattern (1 ms/bit; default 300 ms).
pub const W1: c_ulong                 = 0x0E;
/// ISO 9141 / ISO 14230 maximum time from end of sync pattern to start of
/// key byte 1 (1 ms/bit; default 20 ms).
pub const W2: c_ulong                 = 0x0F;
/// ISO 9141 / ISO 14230 maximum time between key byte 1 and key byte 2
/// (1 ms/bit; default 20 ms).
pub const W3: c_ulong                 = 0x10;
/// ISO 9141 / ISO 14230 minimum time between key byte 2 and its inversion
/// from the tester (1 ms/bit; default 50 ms).
pub const W4: c_ulong                 = 0x11;
/// ISO 14230 minimum bus idle time before the address byte is transmitted
/// (1 ms/bit; default 300 ms).
pub const W5: c_ulong                 = 0x12;
/// ISO 9141 / ISO 14230 minimum bus idle time before a fast-init sequence
/// (1 ms/bit; default 300 ms).
pub const TIDLE: c_ulong              = 0x13;
/// ISO 9141 / ISO 14230 duration of the low pulse in fast initialization
/// (1 ms/bit; default 25 ms).
pub const TINIL: c_ulong              = 0x14;
/// ISO 9141 / ISO 14230 duration of the wake-up high pulse in fast
/// initialization (1 ms/bit; default 50 ms).
pub const TWUP: c_ulong               = 0x15;
/// UART parity for ISO 9141 / ISO 14230.  Values: [`NO_PARITY`],
/// [`ODD_PARITY`], [`EVEN_PARITY`].
pub const PARITY: c_ulong             = 0x16;
/// CAN desired bit sample point as a percentage of bit time (1 %/bit;
/// default 80 %).
pub const BIT_SAMPLE_POINT: c_ulong   = 0x17;
/// CAN desired synchronization jump width as a percentage of bit time
/// (1 %/bit; default 15 %).
pub const SYNC_JUMP_WIDTH: c_ulong    = 0x18;
/// ISO 9141 minimum bus idle time before the 5-baud address byte is
/// transmitted (1 ms/bit; default 300 ms).
pub const W0: c_ulong                 = 0x19;
/// SAE J2610 maximum inter-frame response delay (1 ms/bit; default 20 ms).
pub const T1_MAX: c_ulong             = 0x1A;
/// SAE J2610 maximum inter-frame request delay (1 ms/bit; default 100 ms).
pub const T2_MAX: c_ulong             = 0x1B;
/// SAE J2610 maximum inter-message response delay (1 ms/bit; default 20 ms).
pub const T4_MAX: c_ulong             = 0x1C;
/// SAE J2610 maximum inter-message request delay (1 ms/bit; default 100 ms).
pub const T5_MAX: c_ulong             = 0x1D;
/// ISO 15765-2 block size the pass-thru reports to the vehicle in flow control
/// frames (default 0 = no block size restriction).
pub const ISO15765_BS: c_ulong        = 0x1E;
/// ISO 15765-2 separation time (STmin) the pass-thru reports to the vehicle
/// in flow control frames (default 0 ms).
pub const ISO15765_STMIN: c_ulong     = 0x1F;
/// UART data bits for ISO 9141 / ISO 14230.  Values: [`DATA_BITS_8`],
/// [`DATA_BITS_7`].
pub const DATA_BITS: c_ulong          = 0x20;
/// ISO 9141 / ISO 14230 5-baud initialization mode.  Values: [`ISO_STD_INIT`],
/// [`ISO_INV_KB2`], [`ISO_INV_ADD`], [`ISO_HYBRID`].
pub const FIVE_BAUD_MOD: c_ulong      = 0x21;
/// ISO 15765-2 block size the pass-thru uses when transmitting segmented
/// messages (ignores the vehicle's flow control value when set to a finite
/// value; use 0xFFFF to follow the vehicle's value).
pub const BS_TX: c_ulong              = 0x22;
/// ISO 15765-2 STmin the pass-thru uses when transmitting segmented messages
/// (ignores the vehicle's flow control value when set to a finite value;
/// use 0xFFFF to follow the vehicle's value).
pub const STMIN_TX: c_ulong           = 0x23;
/// SAE J2610 maximum response delay from the ECU after a valid request
/// (1 ms/bit; default 50 ms).
pub const T3_MAX: c_ulong             = 0x24;
/// ISO 15765-2 maximum number of consecutive WAIT flow control frames allowed
/// during a multi-segment transfer (N_WFTmax; default 0).
pub const ISO15765_WFT_MAX: c_ulong   = 0x25;

// ============================================================================
// Pre-defined config values
// ============================================================================

/// [`NETWORK_LINE`]: communicate on both BUS+ and BUS− (default).
pub const BUS_NORMAL: c_ulong   = 0x00;
/// [`NETWORK_LINE`]: communicate on BUS+ only.
pub const BUS_PLUS: c_ulong     = 0x01;
/// [`NETWORK_LINE`]: communicate on BUS− only.
pub const BUS_MINUS: c_ulong    = 0x02;
/// [`PARITY`]: no parity bit (default).
pub const NO_PARITY: c_ulong    = 0x00;
/// [`PARITY`]: odd parity.
pub const ODD_PARITY: c_ulong   = 0x01;
/// [`PARITY`]: even parity.
pub const EVEN_PARITY: c_ulong  = 0x02;
/// [`DATA_BITS`]: 8 data bits (default).
pub const DATA_BITS_8: c_ulong  = 0x00;
/// [`DATA_BITS`]: 7 data bits.
pub const DATA_BITS_7: c_ulong  = 0x01;
/// [`FIVE_BAUD_MOD`]: standard ISO 9141-2 / ISO 14230 initialization.
pub const ISO_STD_INIT: c_ulong = 0x00;
/// [`FIVE_BAUD_MOD`]: ISO 9141-2 initialization with inverted key byte 2 echo.
pub const ISO_INV_KB2: c_ulong  = 0x01;
/// [`FIVE_BAUD_MOD`]: ISO 9141 initialization followed by ECU sending inverted
/// address.
pub const ISO_INV_ADD: c_ulong  = 0x02;
/// [`FIVE_BAUD_MOD`]: hybrid initialization (only one of the extra ISO 9141-2
/// bytes).
pub const ISO_HYBRID: c_ulong   = 0x03;
