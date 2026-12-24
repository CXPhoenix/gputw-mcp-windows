//! Short messages for the user: balloons of this group's notification-area icon on Windows,
//! lines on standard error elsewhere.

use crate::connections::is_bidi_control;

#[cfg(windows)]
#[path = "notice/windows.rs"]
mod system;
#[cfg(unix)]
#[path = "notice/unix.rs"]
mod system;

pub use system::*;

/// `dwData` that marks a GPUtw notice in WM_COPYDATA.
pub const COPYDATA_ID: usize = 0x4750_5457;
pub const MAX_NOTICE_BYTES: usize = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeAction {
    Nothing,
    /// Opens the upstream GPUtw releases.
    Releases,
    Manager,
    /// Opens the GPUtw status page in the announcement language.
    Status,
    /// Opens the updater, or the download page where this copy cannot update itself.
    Download,
    /// Opens the manager with its page for web access.
    Web,
}

impl NoticeAction {
    fn code(self) -> u16 {
        match self {
            NoticeAction::Nothing => 0,
            NoticeAction::Releases => 1,
            NoticeAction::Manager => 2,
            NoticeAction::Status => 3,
            NoticeAction::Download => 4,
            NoticeAction::Web => 5,
        }
    }

    fn from_code(code: u16) -> Option<Self> {
        match code {
            0 => Some(NoticeAction::Nothing),
            1 => Some(NoticeAction::Releases),
            2 => Some(NoticeAction::Manager),
            3 => Some(NoticeAction::Status),
            4 => Some(NoticeAction::Download),
            5 => Some(NoticeAction::Web),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub body: String,
    pub action: NoticeAction,
    pub warning: bool,
}

impl Notice {
    /// `[action, warning, title…, 0, body…]`, capped at MAX_NOTICE_BYTES.
    pub fn encode(&self) -> Vec<u16> {
        let mut units = vec![self.action.code(), u16::from(self.warning)];
        units.extend(self.title.encode_utf16());
        units.push(0);
        units.extend(self.body.encode_utf16());
        units.truncate(MAX_NOTICE_BYTES / 2);
        units
    }

    pub fn decode(units: &[u16]) -> Option<Self> {
        let (&action, rest) = units.split_first()?;
        let (&warning, rest) = rest.split_first()?;
        let split = rest.iter().position(|&unit| unit == 0)?;
        Some(Self {
            title: clean(&String::from_utf16_lossy(&rest[..split])),
            body: clean(&String::from_utf16_lossy(&rest[split + 1..])),
            action: NoticeAction::from_code(action)?,
            warning: warning != 0,
        })
    }
}

fn clean(text: &str) -> String {
    text.chars()
        .filter(|&c| c == '\n' || !(c.is_control() || is_bidi_control(c)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notices_survive_encoding() {
        let notice = Notice {
            title: "金鑰「school」無效".into(),
            body: "第一行\n第二行".into(),
            action: NoticeAction::Manager,
            warning: true,
        };
        assert_eq!(Notice::decode(&notice.encode()), Some(notice));
    }

    #[test]
    fn decoding_rejects_malformed_data_and_strips_controls() {
        assert_eq!(Notice::decode(&[]), None);
        assert_eq!(Notice::decode(&[9, 0, 65, 0, 66]), None);
        assert_eq!(Notice::decode(&[1, 0, 65, 66]), None);
        let units: Vec<u16> = [2, 0]
            .into_iter()
            .chain("A\u{202E}B\u{7}".encode_utf16())
            .chain([0])
            .chain("C".encode_utf16())
            .collect();
        let notice = Notice::decode(&units).unwrap();
        assert_eq!((notice.title.as_str(), notice.body.as_str()), ("AB", "C"));
    }

    #[test]
    fn long_notices_are_capped() {
        let notice = Notice {
            title: "t".into(),
            body: "b".repeat(5_000),
            action: NoticeAction::Nothing,
            warning: false,
        };
        assert!(notice.encode().len() * 2 <= MAX_NOTICE_BYTES);
    }

    #[test]
    fn status_page_notices_survive_encoding() {
        let notice = Notice {
            title: "GPUtw 平台狀態：效能降低".into(),
            body: "受影響的服務：SSH".into(),
            action: NoticeAction::Status,
            warning: true,
        };
        assert_eq!(Notice::decode(&notice.encode()), Some(notice));
    }
}
