//! Games that do not like company. Anti-cheat software looks at every program that watches the keyboard
//! or lies above the game, so while such a game runs, the shell is not there at all.

/// What runs next to every game that uses Easy Anti-Cheat or BattlEye, and only then.
const SERVICES: [&str; 5] = ["EasyAntiCheat.exe", "EasyAntiCheat_EOS.exe", "start_protected_game.exe", "BEService.exe", "BEService_x64.exe"];
/// Always there. With one of these on the list the shell would never start again.
const ALWAYS: [&str; 14] =
    ["smooth.exe", "explorer.exe", "system", "registry", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "svchost.exe", "dwm.exe", "sihost.exe", "ctfmon.exe"];

/// Without the ones that are caught by their anti-cheat anyway, `EscapeFromTarkov.exe` for example: the
/// single-player mod runs under the same name and has none.
pub fn usual() -> Vec<String> {
    ["VRChat.exe", "EscapeFromTarkov_BE.exe"].map(String::from).into()
}

/// The name of a program, from whatever somebody typed or pasted. `None` for what can not be on the list.
pub fn program(typed: &str) -> Option<String> {
    let name = typed.trim().trim_matches('"').rsplit(['\\', '/']).next()?.trim();
    let end = name.len().checked_sub(4).filter(|n| name.is_char_boundary(*n) && name[*n..].eq_ignore_ascii_case(".exe"));
    let stem = &name[..end.unwrap_or(name.len())];
    let odd = |c: char| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*');
    let name = if end.is_some() { name.to_string() } else { format!("{name}.exe") };
    let bad = stem.is_empty() || stem.contains(odd) || always(&name);
    (!bad).then_some(name)
}
fn always(name: &str) -> bool {
    ALWAYS.iter().any(|a| same(a, name))
}
fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The first of the running programs that wants the shell to be gone.
pub fn playing(running: &[String], listed: &[String]) -> Option<String> {
    // The list can be edited by hand, so what must not be there is looked for here too.
    let wants = |r: &&String| SERVICES.iter().any(|s| same(s, r)) || listed.iter().any(|l| same(l, r)) && !always(r);
    running.iter().find(wants).cloned()
}

/// Decides when the shell may come back. A launcher ends before its game begins, and a game is started
/// again after a crash, so a short pause does not count.
#[derive(Debug, Default)]
pub struct Pause {
    quiet: Option<u64>,
}
impl Pause {
    pub const SECONDS: u64 = 10;
    /// Call now and then, with a clock in seconds.
    pub fn over(&mut self, playing: bool, now: u64) -> bool {
        if playing {
            self.quiet = None;
            return false;
        }
        now.saturating_sub(*self.quiet.get_or_insert(now)) >= Self::SECONDS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }
    #[test]
    fn names() {
        assert_eq!(program("VRChat").as_deref(), Some("VRChat.exe"));
        assert_eq!(program(" vrchat.EXE ").as_deref(), Some("vrchat.EXE"));
        assert_eq!(program("\"C:\\Games\\My Game\\My.Game.exe\"").as_deref(), Some("My.Game.exe"));
        assert_eq!(program("D:/x/y.exe").as_deref(), Some("y.exe"));
        assert_eq!(program("żółć").as_deref(), Some("żółć.exe"));
        for bad in ["", " ", ".exe", "\"\"", "C:\\Games\\", "a*b", "explorer", "Explorer.exe", "smooth.exe", "svchost"] {
            assert_eq!(program(bad), None, "{bad}");
        }
    }
    #[test]
    fn who_is_playing() {
        let is = |running: &[&str]| playing(&all(running), &usual());
        assert_eq!(is(&["explorer.exe", "vrchat.exe"]).as_deref(), Some("vrchat.exe"));
        assert_eq!(is(&["EscapeFromTarkov.exe", "BEService.exe"]).as_deref(), Some("BEService.exe"));
        assert!(is(&["easyanticheat_eos.exe"]).is_some());
        // The single-player mod, and programs that only sound like it.
        assert_eq!(is(&["EscapeFromTarkov.exe", "SPT.Server.exe", "VRChatHelper.exe"]), None);
        assert_eq!(is(&[]), None);
        // Whatever somebody writes into the file.
        assert_eq!(playing(&all(&["explorer.exe", "smooth.exe"]), &all(&["Explorer.exe", "smooth.exe", ""])), None);
    }
    #[test]
    fn a_short_pause_is_none() {
        let mut p = Pause::default();
        assert!(!p.over(true, 100));
        assert!(!p.over(false, 103) && !p.over(false, 112));
        // The game after its launcher.
        assert!(!p.over(true, 113));
        assert!(!p.over(false, 120) && !p.over(false, 129) && p.over(false, 130));
    }
}
