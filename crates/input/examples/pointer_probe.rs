//! For local troubleshooting: create the injector and move the pointer right three times, to see
//! whether anything moves on the X side.
fn main() {
    let mut inj = halokey_input::open_default().expect("open injector");
    std::thread::sleep(std::time::Duration::from_millis(1500));
    for _ in 0..3 {
        inj.pointer_move(200, 0).expect("pointer_move");
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
}
