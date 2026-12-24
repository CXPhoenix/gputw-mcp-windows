//! Lines on standard error, which MCP clients keep in their log.

use super::Notice;
use std::io::{self, Write};
use std::time::Duration;

#[derive(Clone)]
pub struct Outlet;

impl Outlet {
    /// Always takes the notice.
    pub fn deliver(&self, notice: &Notice) -> bool {
        let _ = writeln!(io::stderr(), "{}", line(notice));
        true
    }

    pub fn show(&self, notice: &Notice, _limit: Duration) {
        self.deliver(notice);
    }
}

fn line(notice: &Notice) -> String {
    let body = notice.body.replace('\n', " ");
    format!("GPUtw MCP: {} – {body}", notice.title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notice::NoticeAction;

    #[test]
    fn a_notice_is_one_line() {
        let notice = Notice {
            title: "Key rejected".into(),
            body: "First\nSecond".into(),
            action: NoticeAction::Nothing,
            warning: true,
        };
        assert_eq!(line(&notice), "GPUtw MCP: Key rejected – First Second");
    }
}
