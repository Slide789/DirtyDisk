//! Autostart through the Windows Task Scheduler.
//!
//! A scheduled task with "run with highest privileges" starts DirtyDisk at
//! logon without a UAC prompt, which a Run registry key cannot do for an app
//! that requires administrator rights. The task starts the app with
//! `--minimized`, so it goes straight to the tray.

pub const TASK_NAME: &str = "DirtyDisk Autostart";

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// The task definition: logon trigger for one user, highest privileges, no
/// time limit, runs on battery.
pub fn task_xml(user: &str, exe: &str) -> String {
    let user = xml_escape(user);
    let exe = xml_escape(exe);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Starts DirtyDisk in the tray when you log on.</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{exe}</Command>
      <Arguments>--minimized</Arguments>
    </Exec>
  </Actions>
</Task>
"#
    )
}

/// UTF-16LE with byte order mark, as schtasks expects for /XML.
pub fn utf16_bom(s: &str) -> Vec<u8> {
    let mut out = vec![0xFF, 0xFE];
    for u in s.encode_utf16() {
        out.extend_from_slice(&u.to_le_bytes());
    }
    out
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn schtasks(args: &[&str]) -> Result<std::process::Output, String> {
        Command::new("schtasks.exe")
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())
    }

    pub fn is_enabled() -> bool {
        schtasks(&["/Query", "/TN", TASK_NAME])
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn set(enabled: bool) -> Result<(), String> {
        if !enabled {
            if !is_enabled() {
                return Ok(());
            }
            let o = schtasks(&["/Delete", "/TN", TASK_NAME, "/F"])?;
            return check(o);
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let user = match (std::env::var("USERDOMAIN"), std::env::var("USERNAME")) {
            (Ok(d), Ok(u)) => format!("{d}\\{u}"),
            (_, Ok(u)) => u,
            _ => return Err("unknown user".into()),
        };
        let xml = task_xml(&user, &exe.display().to_string());
        let path = std::env::temp_dir().join(format!("dirtydisk-task-{}.xml", std::process::id()));
        std::fs::write(&path, utf16_bom(&xml)).map_err(|e| e.to_string())?;
        let p = path.display().to_string();
        let o = schtasks(&["/Create", "/TN", TASK_NAME, "/XML", &p, "/F"]);
        let _ = std::fs::remove_file(&path);
        check(o?)
    }

    fn check(o: std::process::Output) -> Result<(), String> {
        if o.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_enabled() -> bool {
        false
    }
    pub fn set(_enabled: bool) -> Result<(), String> {
        Err("autostart is only available on Windows".into())
    }
}

pub use imp::{is_enabled, set};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_and_sets_privileges() {
        let x = task_xml("PC\\A&B", "C:\\Program Files\\DirtyDisk\\dirtydisk.exe");
        assert!(x.contains("<UserId>PC\\A&amp;B</UserId>"));
        assert!(x.contains("<RunLevel>HighestAvailable</RunLevel>"));
        assert!(x.contains("<Arguments>--minimized</Arguments>"));
        assert!(x.contains("<Command>C:\\Program Files\\DirtyDisk\\dirtydisk.exe</Command>"));
    }

    #[test]
    fn utf16_has_bom() {
        let b = utf16_bom("<a/>");
        assert_eq!(&b[..4], &[0xFF, 0xFE, b'<', 0]);
        assert_eq!(b.len(), 2 + 8);
    }
}
