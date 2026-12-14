//! The NVMe admin commands DirtyDisk may send. Everything else is refused.

/// Admin opcodes.
pub const OPC_GET_LOG_PAGE: u8 = 0x02;
pub const OPC_IDENTIFY: u8 = 0x06;
pub const OPC_DEVICE_SELF_TEST: u8 = 0x14;

pub const CNS_CONTROLLER: u8 = 0x01;
pub const LOG_HEALTH: u8 = 0x02;
pub const LOG_SELF_TEST: u8 = 0x06;

pub const SELF_TEST_SHORT: u8 = 0x1;
pub const SELF_TEST_EXTENDED: u8 = 0x2;
pub const SELF_TEST_ABORT: u8 = 0xf;

/// A minimal admin command description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NvmeAdmin {
    pub opcode: u8,
    pub nsid: u32,
    pub cdw10: u32,
    /// Bytes expected from the device.
    pub data_len: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("NVMe admin command {opcode:#04x} (cdw10 {cdw10:#x}) is not on the allow list")]
pub struct NotAllowed {
    pub opcode: u8,
    pub cdw10: u32,
}

impl NvmeAdmin {
    pub fn identify_controller() -> Self {
        NvmeAdmin {
            opcode: OPC_IDENTIFY,
            nsid: 0,
            cdw10: u32::from(CNS_CONTROLLER),
            data_len: 4096,
        }
    }

    pub fn get_log_page(log: u8, len: u32) -> Self {
        let numd = (len / 4).saturating_sub(1);
        NvmeAdmin {
            opcode: OPC_GET_LOG_PAGE,
            nsid: 0xffff_ffff,
            cdw10: u32::from(log) | ((numd & 0xffff) << 16),
            data_len: len,
        }
    }

    pub fn device_self_test(code: u8) -> Result<Self, NotAllowed> {
        let c = NvmeAdmin {
            opcode: OPC_DEVICE_SELF_TEST,
            nsid: 0xffff_ffff,
            cdw10: u32::from(code),
            data_len: 0,
        };
        c.check_allowed().map(|_| c)
    }

    pub fn check_allowed(&self) -> Result<(), NotAllowed> {
        let ok = match self.opcode {
            OPC_IDENTIFY => self.cdw10 & 0xff == u32::from(CNS_CONTROLLER),
            OPC_GET_LOG_PAGE => matches!((self.cdw10 & 0xff) as u8, LOG_HEALTH | LOG_SELF_TEST),
            OPC_DEVICE_SELF_TEST => {
                matches!(
                    (self.cdw10 & 0xf) as u8,
                    SELF_TEST_SHORT | SELF_TEST_EXTENDED | SELF_TEST_ABORT
                ) && self.cdw10 >> 4 == 0
            }
            _ => false,
        };
        if ok {
            Ok(())
        } else {
            Err(NotAllowed {
                opcode: self.opcode,
                cdw10: self.cdw10,
            })
        }
    }

    /// The 64-byte submission queue entry (command id 0, PRPs left to the driver).
    pub fn to_sqe(&self) -> [u8; 64] {
        let mut s = [0u8; 64];
        s[0] = self.opcode;
        s[4..8].copy_from_slice(&self.nsid.to_le_bytes());
        s[40..44].copy_from_slice(&self.cdw10.to_le_bytes());
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowed_commands() {
        assert!(NvmeAdmin::identify_controller().check_allowed().is_ok());
        let log = NvmeAdmin::get_log_page(LOG_HEALTH, 512);
        assert!(log.check_allowed().is_ok());
        assert_eq!(log.cdw10, 0x007f_0002);
        assert!(NvmeAdmin::device_self_test(SELF_TEST_SHORT).is_ok());
        assert!(NvmeAdmin::device_self_test(SELF_TEST_ABORT).is_ok());
    }

    #[test]
    fn refused_commands() {
        assert!(NvmeAdmin::device_self_test(0x3).is_err());
        assert!(NvmeAdmin::device_self_test(0xe).is_err());
        for opcode in [
            0x00, 0x01, 0x04, 0x05, 0x09, 0x0c, 0x10, 0x11, 0x80, 0x84, 0xc0,
        ] {
            let c = NvmeAdmin {
                opcode,
                nsid: 0,
                cdw10: 0,
                data_len: 0,
            };
            assert!(c.check_allowed().is_err(), "{opcode:#x}");
        }
        assert!(NvmeAdmin::get_log_page(0x03, 512).check_allowed().is_err());
        let mut id = NvmeAdmin::identify_controller();
        id.cdw10 = 0;
        assert!(id.check_allowed().is_err());
    }

    #[test]
    fn sqe_layout() {
        let s = NvmeAdmin::get_log_page(LOG_HEALTH, 512).to_sqe();
        assert_eq!(s[0], 0x02);
        assert_eq!(&s[4..8], &[0xff; 4]);
        assert_eq!(&s[40..44], &[0x02, 0x00, 0x7f, 0x00]);
    }
}
