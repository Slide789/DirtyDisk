//! The ATA commands DirtyDisk is allowed to send, and nothing else.
//!
//! Every transport (ATA pass-through, SMART IOCTLs, SAT over USB) builds its
//! request from an [`AtaCommand`] created here. [`AtaCommand::check_allowed`]
//! is the single place that decides whether a command may reach a device:
//! only reading commands plus the SMART self-test start/abort, which the user
//! has to request explicitly.

use serde::{Deserialize, Serialize};

pub const CMD_IDENTIFY: u8 = 0xec;
pub const CMD_SMART: u8 = 0xb0;
pub const CMD_READ_LOG_EXT: u8 = 0x2f;

pub const SMART_READ_DATA: u8 = 0xd0;
pub const SMART_READ_THRESHOLDS: u8 = 0xd1;
pub const SMART_EXECUTE_OFFLINE: u8 = 0xd4;
pub const SMART_READ_LOG: u8 = 0xd5;
pub const SMART_RETURN_STATUS: u8 = 0xda;

pub const SMART_LBA_MID: u8 = 0x4f;
pub const SMART_LBA_HIGH: u8 = 0xc2;

/// Off-line immediate sub-commands that may be used (background mode only).
pub const SELF_TEST_SHORT: u8 = 0x01;
pub const SELF_TEST_EXTENDED: u8 = 0x02;
pub const SELF_TEST_ABORT: u8 = 0x7f;

/// Data direction of a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    /// PIO data-in (device to host), `count` sectors of 512 bytes.
    PioIn,
    /// No data transfer.
    NonData,
}

/// A task-file level ATA command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtaCommand {
    pub command: u8,
    pub features: u8,
    pub count: u8,
    pub lba_low: u8,
    pub lba_mid: u8,
    pub lba_high: u8,
    pub device: u8,
    pub protocol: Protocol,
    /// 48-bit command (READ LOG EXT).
    pub ext: bool,
    /// The command needs the returned task file (SMART RETURN STATUS).
    pub wants_registers: bool,
}

/// Why a command was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("ATA command {command:#04x}/{features:#04x} is not on the allow list")]
pub struct NotAllowed {
    pub command: u8,
    pub features: u8,
}

impl AtaCommand {
    const fn base(command: u8, features: u8, protocol: Protocol) -> Self {
        AtaCommand {
            command,
            features,
            count: 0,
            lba_low: 0,
            lba_mid: 0,
            lba_high: 0,
            device: 0xa0,
            protocol,
            ext: false,
            wants_registers: false,
        }
    }

    const fn smart(features: u8, protocol: Protocol) -> Self {
        let mut c = Self::base(CMD_SMART, features, protocol);
        c.lba_mid = SMART_LBA_MID;
        c.lba_high = SMART_LBA_HIGH;
        c
    }

    pub const fn identify() -> Self {
        let mut c = Self::base(CMD_IDENTIFY, 0, Protocol::PioIn);
        c.count = 1;
        c
    }

    pub const fn smart_read_data() -> Self {
        let mut c = Self::smart(SMART_READ_DATA, Protocol::PioIn);
        c.count = 1;
        c
    }

    /// SMART READ DATA with LBA Low = 1, as Microsoft's SMART IOCTL samples
    /// send it. The standard leaves the field unused; DirtyDisk only tries
    /// this after the plain command was aborted.
    pub const fn smart_read_data_lba1() -> Self {
        let mut c = Self::smart_read_data();
        c.lba_low = 1;
        c
    }

    pub const fn smart_read_thresholds() -> Self {
        let mut c = Self::smart(SMART_READ_THRESHOLDS, Protocol::PioIn);
        c.count = 1;
        c
    }

    pub const fn smart_return_status() -> Self {
        let mut c = Self::smart(SMART_RETURN_STATUS, Protocol::NonData);
        c.wants_registers = true;
        c
    }

    /// SMART READ LOG: `pages` pages starting at page 0 of `log`.
    pub const fn smart_read_log(log: u8, pages: u8) -> Self {
        let mut c = Self::smart(SMART_READ_LOG, Protocol::PioIn);
        c.lba_low = log;
        c.count = pages;
        c
    }

    /// READ LOG EXT for one page of a general purpose log.
    pub const fn read_log_ext(log: u8, page: u8) -> Self {
        let mut c = Self::base(CMD_READ_LOG_EXT, 0, Protocol::PioIn);
        c.lba_low = log;
        c.lba_mid = page;
        c.count = 1;
        c.device = 0x40;
        c.ext = true;
        c
    }

    /// SMART EXECUTE OFF-LINE IMMEDIATE in background (off-line) mode.
    /// Only short, extended and abort are accepted.
    pub fn smart_self_test(sub: u8) -> Result<Self, NotAllowed> {
        let mut c = Self::smart(SMART_EXECUTE_OFFLINE, Protocol::NonData);
        c.lba_low = sub;
        c.check_allowed().map(|_| c)
    }

    /// Bytes of data this command returns.
    pub fn data_len(&self) -> usize {
        match self.protocol {
            Protocol::PioIn => usize::from(self.count.max(1)) * 512,
            Protocol::NonData => 0,
        }
    }

    /// The allow list. Anything not matched here is refused.
    pub fn check_allowed(&self) -> Result<(), NotAllowed> {
        let deny = Err(NotAllowed {
            command: self.command,
            features: self.features,
        });
        let smart_sig = self.lba_mid == SMART_LBA_MID && self.lba_high == SMART_LBA_HIGH;
        let ok = match (self.command, self.protocol) {
            (CMD_IDENTIFY, Protocol::PioIn) => true,
            // Directory, device statistics, extended self-test log.
            (CMD_READ_LOG_EXT, Protocol::PioIn) => matches!(self.lba_low, 0x00 | 0x04 | 0x07),
            (CMD_SMART, Protocol::PioIn) if smart_sig => match self.features {
                SMART_READ_DATA | SMART_READ_THRESHOLDS => true,
                // Directory, device statistics, self-test log.
                SMART_READ_LOG => matches!(self.lba_low, 0x00 | 0x04 | 0x06),
                _ => false,
            },
            (CMD_SMART, Protocol::NonData) if smart_sig => match self.features {
                SMART_RETURN_STATUS => true,
                SMART_EXECUTE_OFFLINE => matches!(
                    self.lba_low,
                    SELF_TEST_SHORT | SELF_TEST_EXTENDED | SELF_TEST_ABORT
                ),
                _ => false,
            },
            _ => false,
        };
        if ok {
            Ok(())
        } else {
            deny
        }
    }

    /// True for the self-test start/abort command (the only non-reading one).
    pub fn is_self_test(&self) -> bool {
        self.command == CMD_SMART && self.features == SMART_EXECUTE_OFFLINE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_commands_are_allowed() {
        for c in [
            AtaCommand::identify(),
            AtaCommand::smart_read_data(),
            AtaCommand::smart_read_data_lba1(),
            AtaCommand::smart_read_thresholds(),
            AtaCommand::smart_return_status(),
            AtaCommand::smart_read_log(0x06, 1),
            AtaCommand::smart_read_log(0x04, 8),
            AtaCommand::read_log_ext(0x04, 7),
            AtaCommand::read_log_ext(0x07, 0),
        ] {
            assert!(c.check_allowed().is_ok(), "{c:?}");
            assert!(!c.is_self_test());
        }
    }

    #[test]
    fn self_test_only_background_short_extended_abort() {
        assert!(AtaCommand::smart_self_test(SELF_TEST_SHORT).is_ok());
        assert!(AtaCommand::smart_self_test(SELF_TEST_EXTENDED).is_ok());
        assert!(AtaCommand::smart_self_test(SELF_TEST_ABORT).is_ok());
        // Captive mode, conveyance, selective and off-line collection are refused.
        for sub in [0x00, 0x03, 0x04, 0x81, 0x82, 0x84] {
            assert!(AtaCommand::smart_self_test(sub).is_err(), "{sub:#x}");
        }
    }

    #[test]
    fn writing_and_unknown_commands_are_refused() {
        let mut c = AtaCommand::identify();
        for cmd in [0x30, 0x35, 0xca, 0x92, 0xf4, 0xe0, 0x06, 0xef, 0xb4] {
            c.command = cmd;
            assert!(c.check_allowed().is_err(), "{cmd:#x}");
        }
        // SMART WRITE LOG, ENABLE/DISABLE OPERATIONS, AUTOSAVE: refused.
        for f in [0xd6, 0xd8, 0xd9, 0xd2, 0xd3] {
            let mut c = AtaCommand::smart_read_data();
            c.features = f;
            assert!(c.check_allowed().is_err(), "{f:#x}");
        }
        // SMART without the 4F/C2 signature is refused.
        let mut c = AtaCommand::smart_read_data();
        c.lba_mid = 0;
        assert!(c.check_allowed().is_err());
        // Reading arbitrary logs is refused.
        assert!(AtaCommand::smart_read_log(0x80, 1).check_allowed().is_err());
    }

    #[test]
    fn data_lengths() {
        assert_eq!(AtaCommand::identify().data_len(), 512);
        assert_eq!(AtaCommand::smart_read_log(4, 8).data_len(), 4096);
        assert_eq!(AtaCommand::smart_return_status().data_len(), 0);
    }
}
