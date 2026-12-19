use super::{Backend, Display};
use std::{
    io,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Devices::Display::{
        DestroyPhysicalMonitor, GetNumberOfPhysicalMonitorsFromHMONITOR,
        GetPhysicalMonitorsFromHMONITOR, GetVCPFeatureAndVCPFeatureReply, SetVCPFeature,
        PHYSICAL_MONITOR,
    },
    Foundation::{HANDLE, LPARAM, RECT},
    Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
};

struct Physical(HANDLE);
impl Drop for Physical {
    fn drop(&mut self) {
        // Each successful enumeration transfers one handle per physical panel.
        unsafe {
            DestroyPhysicalMonitor(self.0);
        }
    }
}

fn error(action: &str) -> String {
    format!("{action}: {}", io::Error::last_os_error())
}

const INPUT_SOURCE: u8 = 0x60;
impl Backend for Physical {
    fn current_input(&self) -> Result<u8, String> {
        let mut value = 0;
        // Windows handles DDC framing, checksums and timing.
        if unsafe {
            GetVCPFeatureAndVCPFeatureReply(
                self.0,
                INPUT_SOURCE,
                null_mut(),
                &mut value,
                null_mut(),
            )
        } == 0
        {
            return Err(error("Read input"));
        }
        Ok(value as u8)
    }
    fn send(&self, value: u8) -> Result<(), String> {
        if unsafe { SetVCPFeature(self.0, INPUT_SOURCE, value.into()) } == 0 {
            return Err(error("Switch input"));
        }
        Ok(())
    }
}

unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
    // EnumDisplayMonitors calls synchronously with our local vector.
    unsafe {
        (*(data as *mut Vec<HMONITOR>)).push(monitor);
    }
    1
}

pub(super) fn discover() -> Result<Vec<Display>, String> {
    let mut monitors: Vec<HMONITOR> = Vec::new();
    if unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect),
            &mut monitors as *mut _ as LPARAM,
        )
    } == 0
    {
        return Err(error("Enumerate monitors"));
    }
    let mut displays = Vec::new();
    // A partial list could renumber a selection or trigger the sole-panel fallback.
    for monitor in monitors {
        let mut count = 0;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count) } == 0 {
            return Err(error("Count physical monitors"));
        }
        if count == 0 {
            continue;
        }
        let mut panels = vec![PHYSICAL_MONITOR::default(); count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, count, panels.as_mut_ptr()) } == 0 {
            return Err(error("Open physical monitors"));
        }
        for panel in panels {
            let device = Physical(panel.hPhysicalMonitor);
            let description = panel.szPhysicalMonitorDescription;
            let end = description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(description.len());
            let name = String::from_utf16_lossy(&description[..end]);
            displays.push(Display {
                id: displays.len() + 1,
                default: name.to_ascii_uppercase().contains("U3421WE"),
                name,
                device: Box::new(device),
            });
        }
    }
    if displays.is_empty() {
        Err("No physical monitors detected".into())
    } else {
        Ok(displays)
    }
}
