//! While a game with anti-cheat runs, a tiny process waits for its end and starts the shell again. It has
//! no window and no hook, and it opens no other process: it only reads the list of programs.
use crate::guard;
use smooth_core::config::Config;
use smooth_core::games::{self, Pause};
use smooth_core::i18n::tr;
use smooth_platform::stats;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::Instant;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Between two looks at the list of programs.
const EVERY: u32 = 2000;

/// Whoever wants the waiting to end sets this. It is there as long as somebody waits.
fn name() -> HSTRING {
    guard::name("Wait")
}
/// The program because of which the shell should not be here now.
pub fn reason() -> Option<String> {
    let g = Config::load(&crate::app::file("config.toml")).games;
    if g.quit {
        games::playing(&stats::running(), &g.quit_for)
    } else {
        None
    }
}
/// Start this program on its own.
fn spawn(args: &[&str]) {
    if let Ok(exe) = std::env::current_exe() {
        let mut c = Command::new(exe);
        c.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let _ = c.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
/// Leave somebody behind who starts us again.
pub fn start(trial: bool) {
    spawn(if trial { &["--wait", "--try"] } else { &["--wait"] });
}
pub fn waiting() -> bool {
    unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, &name()).map(|e| CloseHandle(e)).is_ok() }
}
/// Nobody shall start us again.
pub fn stop() {
    unsafe {
        if let Ok(e) = OpenEventW(EVENT_MODIFY_STATE, false, &name()) {
            let _ = SetEvent(e);
            let _ = CloseHandle(e);
        }
    }
}
/// Somebody started the shell by hand during a game. Nothing would happen, so say why.
pub fn explain(program: &str) {
    let text = tr("Smooth is waiting until {} has ended. You can change that in the settings, under General.").replace("{}", program);
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return eprintln!("{text}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(smooth_core::APP), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND);
    }
}

/// The waiting itself.
pub fn wait(args: &[String]) {
    unsafe {
        let Ok(end) = CreateEventW(None, true, false, &name()) else { return };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let (since, mut pause) = (Instant::now(), Pause::default());
        loop {
            if WaitForSingleObject(end, EVERY) != WAIT_TIMEOUT {
                return;
            }
            if pause.over(reason().is_some(), since.elapsed().as_secs()) {
                break;
            }
        }
        // First, so that the new copy does not take us for somebody who still waits.
        let _ = CloseHandle(end);
    }
    if !guard::running() {
        spawn(&args.iter().map(String::as_str).collect::<Vec<_>>());
    }
}
