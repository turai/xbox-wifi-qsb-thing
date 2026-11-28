use log::{LevelFilter, Log, Metadata, max_level, set_logger, set_max_level};
use tokio::{runtime::Builder, task::LocalSet};
use ubus::UbusConnection;

// mod dhcp_snoop;
mod state;
use state::State;
mod util;
mod xpp;

struct StderrLogger;
impl Log for StderrLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= max_level()
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            eprintln!("{} {}: {}", record.level(), record.target(), record.args());
        }
    }
    fn flush(&self) {}
}

static STDERR_LOGGER: StderrLogger = StderrLogger;

fn main() {
    set_logger(&STDERR_LOGGER).unwrap();
    set_max_level(LevelFilter::Trace);
    let rt = Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap();
    rt.block_on(async_main());
}

async fn async_main() {
    let local_set = LocalSet::new();
    local_set
        .run_until(async {
            let ubus = UbusConnection::new().expect("error connecting to ubus");
            let mut state = State::Init { ubus: &ubus };
            loop {
                state = state.update().await;
            }
        })
        .await;
}
