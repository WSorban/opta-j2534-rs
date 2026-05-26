//! Software ISO 15765-2 (ISO-TP) transport layer.
//!
//! Provides [`IsoTpLayer`] — a protocol state machine that runs on top of any
//! raw CAN send/receive implementation via the [`RawCan`] trait.
//!
//! # Usage
//!
//! 1. Implement [`RawCan`] for your hardware abstraction (send one raw CAN
//!    frame / receive one raw CAN frame).
//! 2. Create an [`IsoTpLayer`] and call [`IsoTpLayer::add_filter`] with the
//!    J2534 FLOW_CONTROL_FILTER parameters.
//! 3. Call [`IsoTpLayer::send_msg`] / [`IsoTpLayer::recv_msgs`], passing a
//!    `&mut dyn RawCan` each time.
//!
//! The `Msg` layout expected by this module:
//! - `data[0..4]` — 32-bit CAN arbitration ID, **big-endian**
//! - `data[4..]`  — UDS / application payload

use std::time::{Duration, Instant};

use crate::error::DeviceError;
use crate::types::Msg;

// ── Constants ─────────────────────────────────────────────────────────────────

const PROTOCOL_ISO15765: u32 = 0x06;
/// J2534 `TxFlags` / `RxStatus` bit: 29-bit extended CAN ID.
const CAN_29BIT_ID: u32 = 0x0100;

const ISOTP_SF: u8 = 0x00;
const ISOTP_FF: u8 = 0x10;
const ISOTP_CF: u8 = 0x20;
const ISOTP_FC: u8 = 0x30;

const FC_CTS: u8 = 0x00;
const FC_WAIT: u8 = 0x01;
const FC_OVFLW: u8 = 0x02;

// ── STmin helper ──────────────────────────────────────────────────────────────

fn stmin_to_duration(st_min: u8) -> Duration {
    match st_min {
        0x00..=0x7F => Duration::from_millis(st_min as u64),
        0xF1..=0xF9 => Duration::from_micros(100 * (st_min - 0xF0) as u64),
        _ => Duration::ZERO,
    }
}

// ── RawCan trait ──────────────────────────────────────────────────────────────

/// Raw CAN send/receive interface required by [`IsoTpLayer`].
///
/// Implementors wrap a hardware transport and translate between the J2534
/// `Msg` layout (`data[0..4]` = big-endian CAN ID, `data[4..]` = payload)
/// and whatever wire format the device uses.
pub trait RawCan {
    fn send(&mut self, msg: &Msg) -> Result<(), DeviceError>;
    fn recv(&mut self) -> Result<Option<Msg>, DeviceError>;
}

// ── Filter type ───────────────────────────────────────────────────────────────

/// A FLOW_CONTROL_FILTER entry: matches incoming ECU frames and records
/// the CAN ID to use when sending Flow Control replies.
pub struct IsoTpFilter {
    pub id: u32,
    pub mask: u32,
    pub pattern: u32,
    pub fc_can_id: u32,
}

// ── RxSession (private) ───────────────────────────────────────────────────────

struct RxSession {
    source_can_id: u32,
    fc_can_id: u32,
    total_len: usize,
    data: Vec<u8>,
    next_sn: u8,
}

// ── IsoTpLayer ────────────────────────────────────────────────────────────────

/// Software ISO 15765-2 state machine.
///
/// Holds filter table, in-progress receive session, and the flow-control
/// parameters (block size / STmin) that are advertised in FC frames sent
/// back to the ECU.
pub struct IsoTpLayer {
    pub filters: Vec<IsoTpFilter>,
    pub next_filter_id: u32,
    rx_session: Option<RxSession>,
    /// Block size sent in our FC CTS frames (0 = send all).
    pub bs: u8,
    /// Separation time minimum sent in our FC CTS frames.
    pub st_min: u8,
}

impl Default for IsoTpLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl IsoTpLayer {
    pub fn new() -> Self {
        Self {
            filters: Vec::new(),
            next_filter_id: 1,
            rx_session: None,
            bs: 0,
            st_min: 0,
        }
    }

    /// Register a FLOW_CONTROL_FILTER and return its handle.
    pub fn add_filter(&mut self, mask: u32, pattern: u32, fc_can_id: u32) -> u32 {
        let id = self.next_filter_id;
        self.next_filter_id += 1;
        self.filters.push(IsoTpFilter {
            id,
            mask,
            pattern,
            fc_can_id,
        });
        id
    }

    /// Remove the filter with the given handle.  Returns `false` if not found.
    pub fn remove_filter(&mut self, filter_id: u32) -> bool {
        let before = self.filters.len();
        self.filters.retain(|f| f.id != filter_id);
        self.filters.len() < before
    }

    /// Poll `raw` for a Flow Control frame, returning `(block_size, st_min)`.
    ///
    /// WAIT frames extend the deadline; OVERFLOW aborts with `BufferFull`.
    fn wait_for_fc(&self, timeout_ms: u32, raw: &mut dyn RawCan) -> Result<(u8, u8), DeviceError> {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
        loop {
            if Instant::now() >= deadline {
                return Err(DeviceError::Internal("ISO-TP FC timeout".to_owned()));
            }
            let frame = match raw.recv()? {
                None => continue,
                Some(f) => f,
            };
            if frame.data.len() < 7 {
                continue;
            }
            let pci = frame.data[4];
            if pci & 0xF0 != ISOTP_FC {
                continue;
            }
            match pci & 0x0F {
                FC_CTS => return Ok((frame.data[5], frame.data[6])),
                FC_WAIT => continue,
                FC_OVFLW => return Err(DeviceError::BufferFull),
                _ => continue,
            }
        }
    }

    /// Segment and transmit one ISO 15765-2 message via `raw`.
    ///
    /// `msg.data[0..4]` = target CAN ID (big-endian).
    /// `msg.data[4..]`  = UDS payload to segment.
    pub fn send_msg(
        &mut self,
        msg: &Msg,
        timeout_ms: u32,
        raw: &mut dyn RawCan,
    ) -> Result<(), DeviceError> {
        if msg.data.len() < 4 {
            return Err(DeviceError::InvalidParam {
                param: 0,
                value: msg.data.len() as u32,
            });
        }
        let tx_can_id = u32::from_be_bytes([msg.data[0], msg.data[1], msg.data[2], msg.data[3]]);
        let payload = msg.data[4..].to_vec();
        let n = payload.len();

        if n == 0 {
            return Err(DeviceError::InvalidParam { param: 0, value: 0 });
        }

        if n <= 7 {
            // ── Single Frame ──────────────────────────────────────────────────
            let mut data = Vec::with_capacity(4 + 1 + n);
            data.extend_from_slice(&tx_can_id.to_be_bytes());
            data.push(n as u8); // PCI: 0x0N
            data.extend_from_slice(&payload);
            raw.send(&Msg {
                tx_flags: msg.tx_flags,
                data,
                ..Default::default()
            })?;
        } else {
            // ── First Frame ───────────────────────────────────────────────────
            let mut ff_data = Vec::with_capacity(4 + 8);
            ff_data.extend_from_slice(&tx_can_id.to_be_bytes());
            ff_data.push(ISOTP_FF | ((n >> 8) as u8 & 0x0F));
            ff_data.push((n & 0xFF) as u8);
            ff_data.extend_from_slice(&payload[..6]);
            raw.send(&Msg {
                tx_flags: msg.tx_flags,
                data: ff_data,
                ..Default::default()
            })?;

            // ── Wait for Flow Control ─────────────────────────────────────────
            let (mut fc_bs, fc_stmin) = self.wait_for_fc(timeout_ms.max(1000), raw)?;
            let st_dur = stmin_to_duration(fc_stmin);

            // ── Consecutive Frames ────────────────────────────────────────────
            let mut sn: u8 = 1;
            let mut offset: usize = 6;
            let mut frames_this_block: u8 = 0;

            while offset < n {
                if fc_bs > 0 && frames_this_block >= fc_bs {
                    let (new_bs, _) = self.wait_for_fc(timeout_ms.max(1000), raw)?;
                    fc_bs = new_bs;
                    frames_this_block = 0;
                }

                if st_dur > Duration::ZERO {
                    std::thread::sleep(st_dur);
                }

                let end = (offset + 7).min(n);
                let chunk = &payload[offset..end];
                let mut cf_data = Vec::with_capacity(4 + 1 + chunk.len());
                cf_data.extend_from_slice(&tx_can_id.to_be_bytes());
                cf_data.push(ISOTP_CF | sn);
                cf_data.extend_from_slice(chunk);
                raw.send(&Msg {
                    tx_flags: msg.tx_flags,
                    data: cf_data,
                    ..Default::default()
                })?;

                sn = (sn + 1) & 0x0F;
                offset = end;
                if fc_bs > 0 {
                    frames_this_block += 1;
                }
            }
        }
        Ok(())
    }

    /// Receive and reassemble ISO 15765-2 messages from `raw`.
    ///
    /// Single frames are returned immediately; multi-frame sessions auto-send
    /// FC CTS and accumulate consecutive frames until complete.
    pub fn recv_msgs(
        &mut self,
        count: u32,
        timeout_ms: u32,
        raw: &mut dyn RawCan,
    ) -> Result<Vec<Msg>, DeviceError> {
        let deadline = if timeout_ms > 0 {
            Some(Instant::now() + Duration::from_millis(timeout_ms as u64))
        } else {
            None
        };

        let mut msgs: Vec<Msg> = Vec::new();

        loop {
            if msgs.len() >= count as usize {
                break;
            }
            if let Some(d) = deadline
                && Instant::now() >= d
            {
                break;
            }

            let frame = match raw.recv()? {
                None => {
                    if deadline.is_none() {
                        break;
                    }
                    continue;
                }
                Some(f) => f,
            };

            if frame.data.len() < 5 {
                continue;
            }

            let raw_can_id =
                u32::from_be_bytes([frame.data[0], frame.data[1], frame.data[2], frame.data[3]]);

            // Find a matching FLOW_CONTROL_FILTER.
            let matched_fc = self
                .filters
                .iter()
                .find(|f| (raw_can_id & f.mask) == (f.pattern & f.mask))
                .map(|f| f.fc_can_id);

            let fc_can_id = match matched_fc {
                None => continue,
                Some(id) => id,
            };

            let pci = frame.data[4];
            let pci_type = pci & 0xF0;

            match pci_type {
                // ── Single Frame ──────────────────────────────────────────────
                x if x == ISOTP_SF => {
                    let sf_len = (pci & 0x0F) as usize;
                    if sf_len == 0 || frame.data.len() < 5 + sf_len {
                        continue;
                    }
                    let mut data = Vec::with_capacity(4 + sf_len);
                    data.extend_from_slice(&raw_can_id.to_be_bytes());
                    data.extend_from_slice(&frame.data[5..5 + sf_len]);
                    msgs.push(Msg {
                        protocol_id: PROTOCOL_ISO15765,
                        extra_data_index: (4 + sf_len) as u32,
                        data,
                        ..Default::default()
                    });
                }

                // ── First Frame ───────────────────────────────────────────────
                x if x == ISOTP_FF => {
                    if frame.data.len() < 10 {
                        continue;
                    }
                    let total_len = ((pci & 0x0F) as usize) << 8 | frame.data[5] as usize;
                    if total_len < 8 {
                        continue;
                    }

                    let initial_data = frame.data[6..].to_vec();
                    let ext = (frame.rx_status & CAN_29BIT_ID) != 0;

                    // Send FC CTS using fc_can_id (our tester TX address).
                    let mut fc_data = Vec::with_capacity(4 + 3);
                    fc_data.extend_from_slice(&fc_can_id.to_be_bytes());
                    fc_data.push(ISOTP_FC | FC_CTS);
                    fc_data.push(self.bs);
                    fc_data.push(self.st_min);
                    raw.send(&Msg {
                        tx_flags: if ext { CAN_29BIT_ID } else { 0 },
                        data: fc_data,
                        ..Default::default()
                    })?;

                    self.rx_session = Some(RxSession {
                        source_can_id: raw_can_id,
                        fc_can_id,
                        total_len,
                        data: initial_data,
                        next_sn: 1,
                    });
                }

                // ── Consecutive Frame ─────────────────────────────────────────
                x if x == ISOTP_CF => {
                    let sn = pci & 0x0F;

                    // Validate sequence number without keeping self.rx_session borrowed.
                    let sn_ok = self.rx_session.as_ref().is_some_and(|s| sn == s.next_sn);
                    if self.rx_session.is_none() {
                        continue;
                    }
                    if !sn_ok {
                        self.rx_session = None;
                        continue;
                    }

                    {
                        let session = self.rx_session.as_mut().unwrap();
                        if frame.data.len() > 5 {
                            session.data.extend_from_slice(&frame.data[5..]);
                        }
                        session.next_sn = (session.next_sn + 1) & 0x0F;
                    }

                    let complete = self
                        .rx_session
                        .as_ref()
                        .is_some_and(|s| s.data.len() >= s.total_len);

                    if complete {
                        let session = self.rx_session.take().unwrap();
                        let src_id = session.source_can_id;
                        let mut payload = session.data;
                        payload.truncate(session.total_len);
                        let mut data = Vec::with_capacity(4 + payload.len());
                        data.extend_from_slice(&src_id.to_be_bytes());
                        data.extend_from_slice(&payload);
                        msgs.push(Msg {
                            protocol_id: PROTOCOL_ISO15765,
                            extra_data_index: (4 + payload.len()) as u32,
                            data,
                            ..Default::default()
                        });
                    }
                }

                // ── Flow Control (unexpected in RX path) ──────────────────────
                _ => {}
            }
        }

        Ok(msgs)
    }
}
