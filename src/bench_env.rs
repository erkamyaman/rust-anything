//! What `bench` names about the machine it ran on, so a number taken under load or on the wrong
//! Node is not read as the port's.

/// The one-minute load average, or `None` where the platform gives none (Windows).
pub fn load_average() -> Option<f64> {
    if let Some(text) = std::fs::read_to_string("/proc/loadavg")
        .ok()
        .filter(|t| !t.trim().is_empty())
    {
        return parse_load(&text);
    }
    let mut cmd = std::process::Command::new("sysctl");
    cmd.args(["-n", "vm.loadavg"]);
    let out = crate::process::output(&mut cmd, crate::process::QUICK).ok()?;
    out.success().then(|| parse_load(&out.stdout_text()))?
}

/// The first number of `0.52 0.58 0.59 1/467 12345` (Linux) or `{ 1.35 1.40 1.52 }` (macOS).
fn parse_load(text: &str) -> Option<f64> {
    text.split(|c: char| c.is_whitespace() || c == '{')
        .find(|t| !t.is_empty())?
        .parse()
        .ok()
}

/// A warning when the machine is as busy as it has cores: the timings then include other work.
pub fn load_warning(load: f64, cores: usize) -> Option<String> {
    (cores > 0 && load >= cores as f64).then(|| {
        format!(
            "Load average {load:.2} on {cores} cores: other work was running, so these timings are noisy. Run again when the machine is idle before trusting them."
        )
    })
}

/// The lines `bench` prints about where it ran: the load average named always (when the platform
/// has one), and a warning when it is high.
pub fn lines(load: Option<f64>, cores: usize) -> Vec<String> {
    let Some(load) = load else {
        return Vec::new();
    };
    let mut lines = vec![format!("Load average {load:.2} on {cores} cores.")];
    lines.extend(load_warning(load, cores));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_load_from_linux_and_macos_text() {
        assert_eq!(parse_load("0.52 0.58 0.59 1/467 12345\n"), Some(0.52));
        assert_eq!(parse_load("{ 1.35 1.40 1.52 }\n"), Some(1.35));
        assert_eq!(parse_load(""), None);
    }

    #[test]
    fn warns_when_the_load_reaches_the_core_count() {
        assert!(load_warning(4.77, 4).is_some_and(|w| w.contains("4.77 on 4 cores")));
        assert!(load_warning(4.0, 4).is_some());
        assert_eq!(load_warning(3.99, 4), None);
        assert_eq!(load_warning(5.0, 0), None);
    }

    #[test]
    fn names_the_load_even_when_it_is_fine() {
        assert_eq!(lines(Some(0.5), 8), ["Load average 0.50 on 8 cores."]);
        assert_eq!(lines(Some(9.0), 8).len(), 2);
        assert!(lines(None, 8).is_empty());
    }
}
