//! COM port selection utilities shared across device drivers.
//!
//! [`select_port`] dispatches to the right strategy based on how many candidate
//! ports are available.  On Windows, multiple ports trigger a
//! [`show_port_picker`] GUI built on `TaskDialogIndirect`; on other platforms
//! the first port is chosen automatically.

use crate::error::DeviceError;

/// Return the names of all available serial ports, optionally filtered by USB VID.
///
/// Pass `Some(vid)` to restrict results to a specific USB vendor (e.g. `0x1A86`
/// for CH340).  Pass `None` to return every detected serial port.
///
/// Ports whose type cannot be determined (e.g. native RS-232) are included only
/// when `vid` is `None`.
#[cfg(feature = "_transport-serial")]
pub fn find_serial_ports(vid: Option<u16>) -> Vec<String> {
    use serialport::SerialPortType;
    serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| match (&p.port_type, vid) {
            (SerialPortType::UsbPort(u), Some(v)) => u.vid == v,
            (_,                          None)    => true,
            _                                     => false,
        })
        .map(|p| p.port_name)
        .collect()
}

/// Return the FTDI USB serial number for a COM port, if the port is a USB
/// serial device and the OS reported its serial number.
///
/// The returned string is passed directly to `libftd2xx::Ftdi::with_serial_number`
/// so the D2XX library can open the exact device without ambiguity.
#[cfg(feature = "_transport-serial")]
pub fn port_to_ftdi_serial(port_name: &str) -> Option<String> {
    use serialport::SerialPortType;
    serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.port_name == port_name)
        .and_then(|p| match p.port_type {
            SerialPortType::UsbPort(info) => info.serial_number,
            _ => None,
        })
}

/// Choose one port from a list of candidates.
///
/// | Candidate count | Behaviour |
/// |-----------------|-----------|
/// | 0               | `Err` — no device found |
/// | 1               | auto-select, no UI |
/// | ≥ 2             | GUI picker on Windows; first port on other platforms |
pub fn select_port(ports: &[String]) -> Result<String, DeviceError> {
    match ports {
        [] => Err(DeviceError::Internal("No device found".to_owned())),
        [only] => Ok(only.clone()),
        _ => {
            #[cfg(windows)]
            {
                show_port_picker(ports)
                    .ok_or_else(|| DeviceError::Internal("No COM port selected".to_owned()))
            }
            #[cfg(not(windows))]
            {
                Ok(ports[0].clone())
            }
        }
    }
}

/// Show a TaskDialog command-link picker and return the chosen port name.
///
/// Returns `None` if the user cancels the dialog.
#[cfg(windows)]
pub fn show_port_picker(ports: &[String]) -> Option<String> {
    use windows_sys::Win32::UI::Controls::{
        TaskDialogIndirect, TASKDIALOG_BUTTON, TASKDIALOGCONFIG,
        TDF_ALLOW_DIALOG_CANCELLATION, TDF_USE_COMMAND_LINKS,
    };

    const FIRST_ID: i32 = 100;

    let title   = encode_wide("Select COM Port");
    let heading = encode_wide("Select a device");
    let content = encode_wide(
        "Multiple devices were detected. Select the COM port to use.",
    );

    let labels: Vec<Vec<u16>> = ports.iter().map(|p| encode_wide(p)).collect();
    let buttons: Vec<TASKDIALOG_BUTTON> = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| TASKDIALOG_BUTTON {
            nButtonID:     FIRST_ID + i as i32,
            pszButtonText: lbl.as_ptr(),
        })
        .collect();

    let mut chosen: i32 = 0;

    let hr = unsafe {
        let config = TASKDIALOGCONFIG {
            cbSize:                  std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
            hwndParent:              0,
            hInstance:               0,
            dwFlags:                 TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_COMMAND_LINKS,
            dwCommonButtons:         0,
            pszWindowTitle:          title.as_ptr(),
            Anonymous1:              std::mem::zeroed(), // no main icon
            pszMainInstruction:      heading.as_ptr(),
            pszContent:              content.as_ptr(),
            cButtons:                buttons.len() as u32,
            pButtons:                buttons.as_ptr(),
            nDefaultButton:          FIRST_ID,
            cRadioButtons:           0,
            pRadioButtons:           std::ptr::null(),
            nDefaultRadioButton:     0,
            pszVerificationText:     std::ptr::null(),
            pszExpandedInformation:  std::ptr::null(),
            pszExpandedControlText:  std::ptr::null(),
            pszCollapsedControlText: std::ptr::null(),
            Anonymous2:              std::mem::zeroed(), // no footer icon
            pszFooter:               std::ptr::null(),
            pfCallback:              None,
            lpCallbackData:          0,
            cxWidth:                 0,
        };
        TaskDialogIndirect(
            &config,
            &mut chosen,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };

    if hr != 0 {
        return None; // not S_OK — treat as cancelled
    }
    let idx = (chosen - FIRST_ID) as usize;
    ports.get(idx).cloned()
}

/// Null-terminate and encode a UTF-8 string as UTF-16 for Windows APIs.
#[cfg(windows)]
fn encode_wide(s: &str) -> Vec<u16> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}
