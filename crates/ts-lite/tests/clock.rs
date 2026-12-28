//! A host's clock in place of the system's (`Vm::set_clock`).

use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use ts_lite::{Clock, Vm};

/// A clock that moves by hand.
struct Manual {
    start: Instant,
    ms: Rc<Cell<u64>>,
}

impl Clock for Manual {
    fn now(&self) -> Instant {
        self.start + Duration::from_millis(self.ms.get())
    }

    fn unix_ms(&self) -> f64 {
        1_000_000.5 + self.ms.get() as f64
    }
}

#[test]
fn code_and_timers_read_the_hosts_clock() {
    let ms = Rc::new(Cell::new(0));
    let start = Instant::now();
    let mut vm = Vm::new();
    vm.set_clock(Manual {
        start,
        ms: ms.clone(),
    });
    vm.load(
        "main.ts",
        r#"
        let fired = 0;
        setTimeout(() => { fired += 1; }, 5000);
        export function times(): string {
          return `${Date.now()} ${new Date().getTime()} ${performance.now()} ${fired}`;
        }
        "#,
    )
    .unwrap();
    let times = vm.get_func::<(), String>("times").unwrap();
    assert_eq!(times.call(&mut vm, ()).unwrap(), "1000000 1000000 0 0");
    assert_eq!(vm.next_timer(), Some(start + Duration::from_secs(5)));

    ms.set(4999);
    vm.run_timers(start + Duration::from_millis(4999)).unwrap();
    assert_eq!(times.call(&mut vm, ()).unwrap(), "1004999 1004999 4999 0");
    ms.set(5000);
    vm.run_timers(start + Duration::from_millis(5000)).unwrap();
    assert_eq!(times.call(&mut vm, ()).unwrap(), "1005000 1005000 5000 1");
    assert_eq!(vm.next_timer(), None);
}
