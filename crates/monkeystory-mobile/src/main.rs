//! The desktop test-runner for the mobile shell: the same winit event
//! loop the mobile front ends use, so the shell is exercised on the
//! desktop before the mobile targets.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    monkeystory_mobile::run()
}
