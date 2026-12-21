//! A test's helper in a process of its own (this test binary again, running one ignored test), with none of this
//! process's proxy variables: urllib took every <name>_PROXY in any case, and REQUEST_METHOD, so a variable of the PC
//! running the tests could change where a request goes. The test gives the helper its own.

use std::os::windows::process::CommandExt;
use std::process::Command;

/// Windows' CREATE_NO_WINDOW: the helper opens no console window.
const NO_WINDOW: u32 = 0x0800_0000;

pub fn helper(name: &str) -> Command {
    let mut child = Command::new(std::env::current_exe().unwrap());
    child.args([name, "--exact", "--ignored", "--nocapture", "--test-threads=1"]);
    for (variable, _) in std::env::vars_os() {
        let upper = base::words::upper(&variable.to_string_lossy());
        if upper.ends_with("_PROXY") || upper == "REQUEST_METHOD" {
            child.env_remove(&variable);
        }
    }
    child.env_remove("AUTOEQSTUDIO_CHECK_LOG").env_remove("AUTOEQSTUDIO_KEEP_TEST_FOLDER").creation_flags(NO_WINDOW);
    child
}
