// SPDX-License-Identifier: GPL-3.0-or-later
//! A private controller, its own windows and an independent geometry reader.
use std::{
    process::{Child, Command},
    thread::sleep,
    time::{Duration, Instant},
};
struct Controller(Child);
impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn until(mut check: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(25);
    while !check() {
        assert!(Instant::now() < deadline, "desktop did not settle");
        sleep(Duration::from_millis(100));
    }
}

pub fn exercise<T: Eq>(
    mut command: impl FnMut() -> Command,
    read: impl Fn() -> T,
    prepare: impl Fn(),
) {
    sleep(Duration::from_secs(1));
    let before = read();
    let action =
        |cmd: &mut Command, name: &str| assert!(cmd.args(["do", name]).status().unwrap().success());
    for crash in [false, true] {
        prepare();
        let controller = Controller(
            command()
                .args(["--autostart", "--tiling-enabled"])
                .spawn()
                .unwrap(),
        );
        // The windows of a killed controller are still tiled, so their place does not tell that
        // this one runs. It does when it answers a command.
        until(|| {
            let mut asked = command();
            asked.args(["do", "enable-tiling"]);
            asked.status().unwrap().success()
        });
        until(|| read() != before);
        sleep(Duration::from_secs(2));
        if !crash {
            action(&mut command(), "restore-window-positions");
            until(|| read() == before);
            action(&mut command(), "enable-tiling");
            until(|| read() != before);
            sleep(Duration::from_secs(2));
        } else {
            action(&mut command(), "restore-window-positions");
            until(|| read() == before);
        }
        drop(controller);
    }
}
