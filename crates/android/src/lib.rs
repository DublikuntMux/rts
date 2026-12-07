#[cfg(target_os = "android")]
#[bevy::prelude::bevy_main]
fn main() {
    // The event loop can start only once per process. When the game ends, by Quit or a panic,
    // android-activity only finishes the activity, and a relaunch before Android destroys it reuses
    // this process and fails. Ending the process makes every launch start fresh, and keeps the
    // crash report of the original panic instead of the failed restart.
    let outcome = std::panic::catch_unwind(rts_client::run);
    std::process::exit(i32::from(outcome.is_err()));
}
