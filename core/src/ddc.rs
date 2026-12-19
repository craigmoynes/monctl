//! Raw DDC/CI transport for platforms without a native VCP API.
use super::{packet, Backend};
const NULL_REPLY: [u8; 3] = [0x6e, 0x80, 0xbe];

fn read_input(
    mut query: impl FnMut(u8) -> Result<[u8; 11], String>,
    wait: impl Fn(u64),
) -> Result<u8, String> {
    let mut reply = query(1)?;
    for delay in [200, 500] {
        if reply[..3] != NULL_REPLY {
            break;
        }
        wait(delay);
        // The U3421WE can return null for isolated requests yet answer
        // two consecutive Get VCP requests with no intervening read.
        reply = query(2)?;
    }
    decode(reply)
}

fn decode(reply: [u8; 11]) -> Result<u8, String> {
    // A DDC null message ends after its checksum. Ignore trailing buffer bytes.
    if reply[..3] == NULL_REPLY {
        return Err("Display returned a DDC null response. Current input is unknown.".into());
    }
    if reply[..5] != [0x6e, 0x88, 2, 0, 0x60] || reply.iter().fold(0x50, |s, b| s ^ b) != 0 {
        return Err(format!("Invalid DDC reply {reply:02x?}"));
    }
    Ok(reply[9])
}

pub(super) trait Transport {
    fn write(&self, data: &mut [u8]) -> Result<(), String>;
    fn read(&self) -> Result<[u8; 11], String>;
}

fn wait(ms: u64) {
    std::thread::sleep(std::time::Duration::from_millis(ms));
}

impl<T: Transport> Backend for T {
    fn current_input(&self) -> Result<u8, String> {
        wait(50);
        read_input(
            |requests| {
                for i in 0..requests {
                    if i > 0 {
                        wait(65);
                    }
                    self.write(&mut [0x82, 1, 0x60, 0xdc])?;
                }
                wait(50);
                self.read()
            },
            wait,
        )
    }

    fn send(&self, value: u8) -> Result<(), String> {
        wait(50);
        let mut data = packet(value);
        let first = self.write(&mut data);
        wait(65);
        // Always send both writes, even when the first succeeds.
        let second = self.write(&mut data);
        first.or(second)?;
        Ok(())
    }
}

#[cfg(test)]
mod replies {
    use super::*;
    #[test]
    fn dell_reply() {
        let mut r = [0x6e, 0x88, 2, 0, 0x60, 0, 0, 0, 27, 27, 0];
        r[10] = r.iter().fold(0x50, |s, b| s ^ b);
        assert_eq!(decode(r), Ok(27));
        r[9] ^= 1;
        assert!(decode(r).is_err());
    }

    #[test]
    fn null_reply_with_trailing_bytes() {
        let reply = [0x6e, 0x80, 0xbe, 0x1e, 0x59, 0x20, 1, 10, 32, 32, 32];
        assert!(decode(reply).unwrap_err().contains("null response"));
    }

    #[test]
    fn retries_only_null_replies() {
        let mut null = [0; 11];
        null[..3].copy_from_slice(&NULL_REPLY);
        let mut usb = [0x6e, 0x88, 2, 0, 0x60, 0, 0, 0, 27, 27, 0];
        usb[10] = usb.iter().fold(0x50, |s, b| s ^ b);
        let mut replies = [null, usb].into_iter();
        let mut attempts = Vec::new();
        let result = read_input(
            |requests| {
                attempts.push(requests);
                Ok(replies.next().unwrap())
            },
            |ms| assert_eq!(ms, 200),
        );
        assert_eq!(result, Ok(27));
        assert_eq!(attempts, [1, 2]);
        assert_eq!(
            read_input(
                |n| {
                    assert_eq!(n, 1);
                    Ok(usb)
                },
                |_| panic!()
            ),
            Ok(27)
        );
        let mut count = 0;
        assert!(read_input(
            |_| {
                count += 1;
                Ok(null)
            },
            |_| {}
        )
        .is_err());
        assert_eq!(count, 3);
        assert!(read_input(|_| Ok([0; 11]), |_| panic!("unexpected retry")).is_err());
    }
}

#[cfg(test)]
mod switching {
    use super::*;
    use crate::{Display, SwitchResult};
    use std::{cell::RefCell, rc::Rc};

    #[derive(Default)]
    struct Fake(Rc<RefCell<Vec<Vec<u8>>>>);

    impl Transport for Fake {
        fn write(&self, data: &mut [u8]) -> Result<(), String> {
            self.0.borrow_mut().push(data.to_vec());
            Ok(())
        }
        fn read(&self) -> Result<[u8; 11], String> {
            Ok([0x6e, 0x88, 2, 0, 0x60, 0, 0, 0x0e, 0x1b, 0x1b, 0xda])
        }
    }

    fn display(fake: &Fake) -> Display {
        Display {
            id: 1,
            name: "Test".into(),
            default: true,
            device: Box::new(Fake(fake.0.clone())),
        }
    }

    #[test]
    fn already_active_only_queries() {
        let fake = Fake::default();
        assert_eq!(
            display(&fake).switch_input(27, true),
            Ok(SwitchResult::AlreadyActive)
        );
        assert_eq!(*fake.0.borrow(), [[0x82, 1, 0x60, 0xdc]]);
    }

    #[test]
    fn success_still_sends_second_write() {
        let fake = Fake::default();
        assert_eq!(
            display(&fake).switch_input(17, false),
            Ok(SwitchResult::Sent)
        );
        assert_eq!(*fake.0.borrow(), [packet(17); 2]);
    }
}
