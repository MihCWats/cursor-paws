// Safety net for the hidden Windows cursor, and for crashes.
// Replaced system cursors outlive the process that replaced them, so if the pet is force-closed
// (Task Manager, a crash, a closed terminal) nobody would be left to bring the real cursor back.
// A second copy of this program therefore sleeps until the pet is gone, restores the cursor and exits.
// After a crash it also starts the app again, which then changes to Compatibility Mode (see modes.rs).

use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::Once;
use windows_sys::Win32::Foundation::{
    CloseHandle, STATUS_ACCESS_VIOLATION, STATUS_BREAKPOINT, STATUS_HEAP_CORRUPTION, STATUS_ILLEGAL_INSTRUCTION,
    STATUS_INTEGER_DIVIDE_BY_ZERO, STATUS_STACK_BUFFER_OVERRUN, STATUS_STACK_OVERFLOW,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, WaitForSingleObject, CREATE_BREAKAWAY_FROM_JOB, INFINITE,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
};

const LAUNCH: &str = "--launch-cursor-guard";
const GUARD: &str = "--cursor-guard";
const AFTER_CRASH: &str = "--after-crash";

/// How a process ends when it crashes. A panic ends in a "stack buffer overrun". Being closed by Windows, an installer or
/// the Task Manager is none of these.
const CRASHES: [i32; 7] = [
    STATUS_STACK_BUFFER_OVERRUN,
    STATUS_ACCESS_VIOLATION,
    STATUS_HEAP_CORRUPTION,
    STATUS_STACK_OVERFLOW,
    STATUS_ILLEGAL_INSTRUCTION,
    STATUS_INTEGER_DIVIDE_BY_ZERO,
    STATUS_BREAKPOINT,
];

/// Runs the guard instead of the pet when this copy was started as one. Returns whether it did.
pub fn run_if_requested() -> bool {
    let mut args = std::env::args().skip(1);
    let (Some(mode), Some(Ok(pet))) = (args.next(), args.next().map(|pid| pid.parse::<u32>())) else {
        return false;
    };
    match mode.as_str() {
        // The guard is started by a copy that exits right away, so that ending the pet together with
        // its child processes doesn't take the guard down as well
        LAUNCH => {
            let _ = spawn(GUARD, pet);
        }
        GUARD => {
            let mut code = 0;
            unsafe {
                let process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pet);
                if !process.is_null() {
                    WaitForSingleObject(process, INFINITE);
                    GetExitCodeProcess(process, &mut code);
                    CloseHandle(process);
                }
            }
            crate::os_cursor::restore_platform_cursor();
            if CRASHES.contains(&(code as i32)) {
                let _ = spawn(AFTER_CRASH, pet);
            }
        }
        _ => return false,
    }
    true
}

/// Whether the guard started this copy because the last one crashed.
pub fn is_after_crash() -> bool {
    std::env::args().nth(1).is_some_and(|mode| mode == AFTER_CRASH)
}

/// Starts the guard for this process, once.
pub fn start() {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        if let Ok(mut launcher) = spawn(LAUNCH, std::process::id()) {
            let _ = launcher.wait();
        }
    });
}

fn spawn(mode: &str, pet: u32) -> std::io::Result<Child> {
    let exe = std::env::current_exe()?;
    let run = |flags: u32| {
        Command::new(&exe)
            .args([mode, &pet.to_string()])
            .current_dir(std::env::temp_dir()) // don't keep the folder we were started from in use
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(flags)
            .spawn()
    };
    // Leave the job of whatever started us, where that is allowed: closing the job ends everything in it
    run(CREATE_BREAKAWAY_FROM_JOB).or_else(|_| run(0))
}
