//! Shell commands on the phone through Shizuku. How much a command can do
//! decides whether the user is asked first. The sorting follows Aether's
//! `PhoneCommandRisk` (MIT, see third_party/aether).

use serde_json::Value;

/// Whoever can run a command with the shell's rights.
pub trait Phone: Send + Sync {
    /// Exit code, output and errors.
    fn shell(&self, command: &str, seconds: u64) -> Result<Value, String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// Only looks at the device's state.
    Read,
    /// Acts on the phone, or isn't known.
    Control,
    /// Hard or impossible to undo.
    Destructive,
}

pub fn risk(command: &str) -> Risk {
    let text = quiet(command);
    if text.trim().is_empty() {
        return Risk::Control;
    }
    let parts: Vec<Vec<String>> = text.split(['|', ';', '\n', '&']).map(words).filter(|w| !w.is_empty()).collect();
    if parts.iter().any(|w| destructive(w)) || inside(&text).iter().any(|c| risk(c) == Risk::Destructive) {
        Risk::Destructive
    } else if text.contains("$(") || text.contains('`') || text.contains('>') || text.contains('<') || parts.is_empty() {
        // Substitutions and files can hide anything.
        Risk::Control
    } else if parts.iter().all(|w| read(w)) {
        Risk::Read
    } else {
        Risk::Control
    }
}

/// Without `2>&1` and `>/dev/null`, which only redirect output.
fn quiet(command: &str) -> String {
    let mut s = command.trim().to_string();
    for r in ["2>&1", "1>&2", ">&2", ">&1", "2>/dev/null", "2> /dev/null", "1>/dev/null", ">/dev/null", "> /dev/null"] {
        s = s.replace(r, " ");
    }
    s
}

/// Commands within `$(...)` and backquotes.
fn inside(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text.split('`').skip(1).step_by(2).map(String::from).collect();
    out.extend(text.split("$(").skip(1).map(|r| r.split(')').next().unwrap_or(r).to_string()));
    out
}

/// Words with quotes stripped and leading assignments dropped; the program
/// is reduced to its file name.
fn words(part: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let (mut now, mut quote, mut any) = (String::new(), None::<char>, false);
    for c in part.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => now.push(c),
            None if c == '\'' || c == '"' => (quote, any) = (Some(c), true),
            None if c == '\\' => {}
            None if c.is_whitespace() => {
                if any || !now.is_empty() {
                    out.push(std::mem::take(&mut now));
                }
                any = false;
            }
            None => now.push(c),
        }
    }
    if any || !now.is_empty() {
        out.push(now);
    }
    let assigns = |w: &String| w.split_once('=').is_some_and(|(k, _)| !k.is_empty() && !k.starts_with(|c: char| c.is_ascii_digit()) && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
    let mut out: Vec<String> = out.into_iter().skip_while(assigns).collect();
    if let Some(w) = out.first_mut() {
        *w = w.trim_start_matches(['(', '{']).trim_end_matches([')', '}']).rsplit('/').next().unwrap_or("").to_string();
    }
    if out.first().is_some_and(|w| w.is_empty()) {
        out.remove(0);
    }
    out
}

fn at(w: &[String], i: usize) -> &str {
    w.get(i).map_or("", |s| s)
}
fn packages(w: &[String]) -> bool {
    at(w, 0) == "pm" || at(w, 0) == "cmd" && at(w, 1) == "package"
}
/// `pm list` and `cmd package list` both give "list".
fn sub(w: &[String]) -> &str {
    if at(w, 0) == "cmd" { at(w, 2) } else { at(w, 1) }
}

fn destructive(w: &[String]) -> bool {
    let program = at(w, 0);
    let has = |s: &str| w.iter().any(|x| x == s);
    if ["sh", "bash", "ash", "mksh", "zsh", "dash", "eval"].contains(&program) {
        let script = if program == "eval" { w[1..].join(" ") } else { w.iter().skip_while(|x| *x != "-c").nth(1).cloned().unwrap_or_default() };
        return risk(&script) == Risk::Destructive;
    }
    if ["xargs", "busybox", "toybox", "nohup", "timeout", "env", "nice", "ionice", "su", "sudo", "time", "exec", "command"].contains(&program) {
        // What it runs is what counts, after its own options and numbers.
        let inner: Vec<String> = w[1..].iter().skip_while(|x| x.starts_with('-') || x.trim_end_matches(['s', 'm', 'h', 'd']).parse::<f64>().is_ok() || x.contains('=')).cloned().collect();
        return !inner.is_empty() && destructive(&words(&inner.join(" ")));
    }
    if packages(w) {
        return ["uninstall", "clear", "disable", "disable-user", "disable-until-used", "hide", "suspend", "uninstall-system-updates", "remove-user", "trim-caches", "reset-permissions"].contains(&sub(w));
    }
    match program {
        "rm" | "rmdir" | "unlink" | "reboot" | "wipe" | "mkfs" | "dd" | "shred" | "truncate" | "format" | "recovery" | "fastboot" => true,
        "svc" => at(w, 1) == "power" && ["shutdown", "reboot"].contains(&at(w, 2)),
        "settings" => ["delete", "reset"].contains(&at(w, 1)),
        "am" => w.iter().any(|x| x.contains("FACTORY_RESET") || x.contains("MASTER_CLEAR")) || at(w, 1) == "kill-all",
        "locksettings" => ["clear", "set-pin", "set-password", "set-pattern"].contains(&at(w, 1)),
        "dpm" => at(w, 1).starts_with("remove"),
        "find" => has("-delete") || w.windows(2).any(|p| p[0].starts_with("-exec") && p[1].rsplit('/').next() == Some("rm")),
        "content" => at(w, 1) == "delete",
        _ => program.starts_with("mkfs"),
    }
}

/// Files are free to read only where the system keeps its state.
fn system_paths(w: &[String]) -> bool {
    const OPEN: &[&str] = &["/proc/", "/sys/", "/system/", "/vendor/", "/product/", "/odm/", "/apex/", "/dev/null"];
    w[1..].iter().filter(|p| p.starts_with(['/', '~', '.']) || p.contains("/")).all(|p| !p.contains("..") && OPEN.iter().any(|o| p.starts_with(o) || format!("{p}/") == *o))
}

fn read(w: &[String]) -> bool {
    let has = |s: &str| w.iter().any(|x| x == s);
    if packages(w) {
        return ["list", "path", "dump", "has-feature", "resolve-activity", "query-activities", "query-services", "query-receivers", "get-app-links", "get-install-location", "get-max-users", "get-max-running-users"].contains(&sub(w));
    }
    match at(w, 0) {
        "df" => true,
        "dumpsys" => !w[1..].iter().any(|x| ["set", "reset", "unplug", "force-idle", "unforce", "enable", "disable", "whitelist", "tempwhitelist", "kill", "clear", "put", "delete", "add", "remove", "step", "--reset"].contains(&x.as_str())),
        "settings" => ["get", "list"].contains(&at(w, 1)),
        "service" => ["list", "check"].contains(&at(w, 1)),
        "wm" => ["size", "density"].contains(&at(w, 1)) && w.len() == 2,
        "logcat" => has("-d") && !has("-c") && !has("--clear") && !has("-f"),
        "top" => has("-n") || w.iter().any(|x| x.starts_with("-bn")),
        "find" => !w.iter().any(|x| ["-exec", "-execdir", "-ok", "-delete", "-fprint", "-fprintf", "-fls"].contains(&x.as_str())) && system_paths(w),
        "getprop" | "id" | "whoami" | "uname" | "uptime" | "date" | "echo" | "printf" | "pwd" | "which" | "true" | "free" | "nproc" | "ps" | "pidof" | "sort" | "uniq" | "cut" | "tr" | "wc" | "head" | "tail" | "cat" | "grep" | "egrep" | "fgrep" | "ls" | "stat" | "file" | "du" | "basename" | "dirname" => system_paths(w),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_sorted() {
        for c in ["getprop ro.build.version.release", "pm list packages | grep roblox", "cmd package path com.roblox.client", "dumpsys battery 2>&1", "settings get system screen_brightness", "cat /proc/meminfo", "ls /system", "df -h"] {
            assert_eq!(risk(c), Risk::Read, "{c}");
        }
        for c in ["am start -n com.roblox.client/.ActivitySplash", "input tap 5 5", "ls /sdcard/DCIM", "cat ../secret", "settings put system x 1", "echo hi > /sdcard/a", "echo $(cat /sdcard/x)", "sh -c 'input tap 1 2'", "", "made-up"] {
            assert_eq!(risk(c), Risk::Control, "{c}");
        }
        for c in ["pm uninstall com.x", "cmd package clear com.x", "ls; rm -rf /sdcard/x", "/system/bin/rm a", "sh -c \"rm a\"", "echo $(rm a)", "timeout 10 reboot", "find /sdcard -delete", "A=1 rm x", "ls /sdcard | xargs rm", "svc power reboot", "true && dd if=/dev/zero of=x", "(rm x)", "r\\m x", "su 0 rm x"] {
            assert_eq!(risk(c), Risk::Destructive, "{c}");
        }
    }
}
