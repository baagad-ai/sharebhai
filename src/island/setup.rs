use serde::Deserialize;

use super::input::Device;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupFacts {
    pub setup_done: bool,
    pub devices: Vec<Device>,
}

pub fn should_run_setup(pc: Option<&SetupFacts>, dismissed: bool) -> bool {
    pc.is_some_and(|p| !p.setup_done && p.devices.is_empty() && !dismissed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/setup.json"),
            |f, a| match f {
                "shouldRunSetup" => {
                    let pc: Option<SetupFacts> = arg(a, 0);
                    out(should_run_setup(pc.as_ref(), arg(a, 1)))
                }
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 6);
    }
}
