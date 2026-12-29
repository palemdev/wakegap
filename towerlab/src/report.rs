//! Prints a line for each check, and counts those that fail.

pub struct Report {
    checks: usize,
    failures: usize,
}

impl Report {
    pub fn new() -> Report {
        Report { checks: 0, failures: 0 }
    }

    /// NaN fails.
    pub fn within(&mut self, name: &str, value: f64, low: f64, high: f64, unit: &str) {
        self.line(name, value >= low && value <= high, &format!("{value:.3} {unit}"), &format!("{low:.3} to {high:.3}"));
    }

    pub fn at_most(&mut self, name: &str, value: f64, limit: f64, unit: &str) {
        self.line(name, value <= limit, &format!("{value:.3} {unit}"), &format!("at most {limit}"));
    }

    pub fn holds(&mut self, name: &str, is_so: bool, value: &str, limit: &str) {
        self.line(name, is_so, value, limit);
    }

    fn line(&mut self, name: &str, is_passed: bool, value: &str, limit: &str) {
        self.checks += 1;
        if !is_passed {
            self.failures += 1;
        }
        println!("{}  {name:<62} {value:>22}   {limit}", if is_passed { "ok  " } else { "FAIL" });
    }

    /// Whether all passed.
    pub fn finish(&self) -> bool {
        println!("{} checks, {} failed", self.checks, self.failures);
        self.failures == 0
    }
}
