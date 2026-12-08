// SPDX-License-Identifier: GPL-3.0-or-later

//! macOS (Task P3e): no App Nap while driving. macOS slows down (timers coalesced, the process
//! throttled) an app it thinks is idle, which would stretch the physics thread's waits. An
//! activity with `NSActivityUserInitiated` and `NSActivityLatencyCritical` (`NSProcessInfo
//! beginActivityWithOptions:reason:`) tells it not to, for as long as the [`Activity`] lives.
//! The same thing as Windows' `SetThreadExecutionState` beside it in the game: it keeps the
//! display on too (user-initiated includes idle-sleep off).

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

/// An activity begun; ended when dropped.
pub struct Activity(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl Activity {
    /// Begins the activity, named `reason` (Activity Monitor and `pmset -g assertions` show it).
    pub fn begin(reason: &str) -> Activity {
        let options = NSActivityOptions::UserInitiated | NSActivityOptions::LatencyCritical;
        Activity(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &NSString::from_str(reason)))
    }
}

impl Drop for Activity {
    fn drop(&mut self) {
        // SAFETY: the activity was begun by `begin` and is ended once
        unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}

// SAFETY: NSProcessInfo's activities may be begun and ended on any thread (Foundation's
// documentation: NSProcessInfo is thread-safe)
unsafe impl Send for Activity {}
