use std::{
    ffi::{c_char, c_void},
    ptr::null,
};
type Handle = *const c_void;
#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> Handle;
    fn IOServiceGetMatchingServices(port: u32, dict: Handle, iter: *mut u32) -> i32;
    fn IOIteratorNext(iter: u32) -> u32;
    fn IOObjectRelease(object: u32) -> i32;
    fn IORegistryEntryCreateCFProperty(s: u32, key: Handle, alloc: Handle, opts: u32) -> Handle;
    fn IOAVServiceCreateWithService(alloc: Handle, s: u32) -> Handle;
    fn IOAVServiceReadI2C(a: Handle, addr: u32, off: u32, buf: *mut u8, n: u32) -> i32;
    fn IOAVServiceWriteI2C(a: Handle, addr: u32, off: u32, buf: *mut u8, n: u32) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringCreateWithCString(a: Handle, value: *const c_char, enc: u32) -> Handle;
    fn CFEqual(a: Handle, b: Handle) -> u8;
    fn CFRelease(a: Handle);
}
pub(crate) struct Owned(Handle);
impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) }
        }
    }
}
fn check(rc: i32) -> Result<(), String> {
    if rc == 0 {
        Ok(())
    } else {
        Err(format!("IOKit error {rc:#x}"))
    }
}
pub(crate) fn discover() -> Result<Vec<(Owned, bool)>, String> {
    let mut devices = Vec::new();
    // Matching consumes the dictionary. Release each registry object after opening it.
    unsafe {
        let key = Owned(CFStringCreateWithCString(
            null(),
            c"Location".as_ptr(),
            0x08000100,
        ));
        let external = Owned(CFStringCreateWithCString(
            null(),
            c"External".as_ptr(),
            0x08000100,
        ));
        let dict = IOServiceMatching(c"DCPAVServiceProxy".as_ptr());
        if dict.is_null() || key.0.is_null() || external.0.is_null() {
            return Err("IOKit setup failed".into());
        }
        let mut iter = 0;
        check(IOServiceGetMatchingServices(0, dict, &mut iter))?;
        loop {
            let s = IOIteratorNext(iter);
            if s == 0 {
                break;
            }
            let loc = Owned(IORegistryEntryCreateCFProperty(s, key.0, null(), 0));
            if !loc.0.is_null() && CFEqual(loc.0, external.0) != 0 {
                let a = Owned(IOAVServiceCreateWithService(null(), s));
                let mut edid = [0u8; 128];
                if !a.0.is_null() && IOAVServiceReadI2C(a.0, 0x50, 0, edid.as_mut_ptr(), 128) == 0 {
                    devices.push((a, edid[8..12] == [0x10, 0xac, 0x85, 0xa1]));
                }
            }
            IOObjectRelease(s);
        }
        IOObjectRelease(iter);
    }
    Ok(devices)
}

impl crate::ddc::Transport for Owned {
    fn write(&self, buf: &mut [u8]) -> Result<(), String> {
        unsafe {
            check(IOAVServiceWriteI2C(
                self.0,
                0x37,
                0x51,
                buf.as_mut_ptr(),
                buf.len() as u32,
            ))
        }
    }
    fn read(&self) -> Result<[u8; 11], String> {
        let mut reply = [0; 11];
        unsafe {
            check(IOAVServiceReadI2C(
                self.0,
                0x37,
                0x51,
                reply.as_mut_ptr(),
                11,
            ))?;
        }
        Ok(reply)
    }
}
