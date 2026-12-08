use crate::clocks::WasiClocksCtxView;
use crate::p2::DynPollable;
use crate::p2::bindings::{
    clocks::monotonic_clock::{self, Duration as WasiDuration, Instant},
    clocks::wall_clock::{self, Datetime},
};
use crate::runtime::with_ambient_tokio_runtime;
use std::time::Duration;
use std::time::SystemTime;
use wasmtime::component::Resource;
use wasmtime_wasi_io::poll::{Pollable, subscribe};

impl TryFrom<crate::clocks::Datetime> for Datetime {
    type Error = crate::clocks::DatetimeError;

    fn try_from(
        crate::clocks::Datetime {
            seconds,
            nanoseconds,
        }: crate::clocks::Datetime,
    ) -> Result<Self, Self::Error> {
        Ok(Self {
            seconds: seconds.try_into()?,
            nanoseconds,
        })
    }
}

impl TryFrom<Datetime> for crate::clocks::Datetime {
    type Error = crate::clocks::DatetimeError;

    fn try_from(
        Datetime {
            seconds,
            nanoseconds,
        }: Datetime,
    ) -> Result<Self, Self::Error> {
        Ok(Self {
            seconds: seconds.try_into()?,
            nanoseconds,
        })
    }
}

impl TryFrom<SystemTime> for Datetime {
    type Error = crate::clocks::DatetimeError;

    fn try_from(time: SystemTime) -> Result<Self, Self::Error> {
        let time = crate::clocks::Datetime::try_from(time)?;
        time.try_into()
    }
}

impl wall_clock::Host for WasiClocksCtxView<'_> {
    fn now(&mut self) -> wasmtime::Result<Datetime> {
        let now = self.ctx.wall_clock.now();
        Ok(Datetime {
            seconds: now.as_secs(),
            nanoseconds: now.subsec_nanos(),
        })
    }

    fn resolution(&mut self) -> wasmtime::Result<Datetime> {
        let res = self.ctx.wall_clock.resolution();
        Ok(Datetime {
            seconds: res.as_secs(),
            nanoseconds: res.subsec_nanos(),
        })
    }
}

fn subscribe_to_duration(
    table: &mut wasmtime::component::ResourceTable,
    duration: tokio::time::Duration,
) -> wasmtime::Result<Resource<DynPollable>> {
    let sleep = if duration.is_zero() {
        table.push(Deadline::Past { yielded: false })?
    } else if let Some(deadline) = tokio::time::Instant::now().checked_add(duration) {
        // NB: this resource created here is not actually exposed to wasm, it's
        // only an internal implementation detail used to match the signature
        // expected by `subscribe`.
        table.push(Deadline::Instant(deadline))?
    } else {
        // If the user specifies a time so far in the future we can't
        // represent it, wait forever rather than trap.
        table.push(Deadline::Never)?
    };
    subscribe(table, sleep)
}

impl monotonic_clock::Host for WasiClocksCtxView<'_> {
    fn now(&mut self) -> wasmtime::Result<Instant> {
        Ok(self.ctx.monotonic_clock.now())
    }

    fn resolution(&mut self) -> wasmtime::Result<Instant> {
        Ok(self.ctx.monotonic_clock.resolution())
    }

    fn subscribe_instant(&mut self, when: Instant) -> wasmtime::Result<Resource<DynPollable>> {
        let clock_now = self.ctx.monotonic_clock.now();
        let duration = if when > clock_now {
            Duration::from_nanos(when - clock_now)
        } else {
            Duration::from_nanos(0)
        };
        subscribe_to_duration(self.table, duration)
    }

    fn subscribe_duration(
        &mut self,
        duration: WasiDuration,
    ) -> wasmtime::Result<Resource<DynPollable>> {
        subscribe_to_duration(self.table, Duration::from_nanos(duration))
    }
}

enum Deadline {
    Past { yielded: bool },
    Instant(tokio::time::Instant),
    Never,
}

#[async_trait::async_trait]
impl Pollable for Deadline {
    async fn ready(&mut self) {
        match self {
            Deadline::Past { yielded: true } => {}
            Deadline::Past { yielded } => {
                // It is important we yield to Tokio here; otherwise we risk
                // starving `mio` such that it is unable to signal readiness for
                // other pollables (e.g. TCP sockets) when the guest is polling
                // in a busy loop.
                //
                // This is somewhat of a hack to ensure that
                // `wasmtime-wasi-io`'s implementation of `wasi:io/poll` does
                // not starve `mio` when the guest calls `wasi:io/poll#poll` in
                // a busy loop with a zero timeout.  It relies on the guest
                // using the most natural approach to making a non-blocking call
                // to `wasi:io/poll#poll`, which is to include a zero-duration
                // `monotonic_clock::subscribe_{instant,duration}` in the list
                // of pollables.  That's what `wasi-libc`'s `poll(2)`
                // implementation does as of this writing, for example.  There
                // are hypothetically other ways to generate a pollable that's
                // always immediately ready, which this hack doesn't cover, but
                // we consider this sufficient for now.
                *yielded = true;
                tokio::task::yield_now().await
            }
            Deadline::Instant(instant) => {
                with_ambient_tokio_runtime(|| tokio::time::sleep_until(*instant)).await
            }
            Deadline::Never => std::future::pending().await,
        }
    }
}

mod named {
    use crate::clocks::WasiClocksNamedView;
    use crate::p2::DynPollable;
    use crate::p2::bindings::clocks::monotonic_clock::{Duration as WasiDuration, Instant};
    use crate::p2::bindings::clocks::wall_clock::Datetime;
    use crate::p2::bindings::named_imports::wasi::clocks::{monotonic_clock, wall_clock};
    use crate::{NamedId, WasiCtxNamedView};
    use wasmtime::component::Resource;

    impl<T> wall_clock::Host for WasiCtxNamedView<'_, T>
    where
        T: WasiClocksNamedView,
    {
        fn now(&mut self, id: NamedId) -> wasmtime::Result<Datetime> {
            super::wall_clock::Host::now(&mut self.0.clocks(id))
        }

        fn resolution(&mut self, id: NamedId) -> wasmtime::Result<Datetime> {
            super::wall_clock::Host::resolution(&mut self.0.clocks(id))
        }
    }

    impl<T> monotonic_clock::Host for WasiCtxNamedView<'_, T>
    where
        T: WasiClocksNamedView,
    {
        fn now(&mut self, id: NamedId) -> wasmtime::Result<Instant> {
            super::monotonic_clock::Host::now(&mut self.0.clocks(id))
        }

        fn resolution(&mut self, id: NamedId) -> wasmtime::Result<Instant> {
            super::monotonic_clock::Host::resolution(&mut self.0.clocks(id))
        }

        fn subscribe_instant(
            &mut self,
            id: NamedId,
            when: Instant,
        ) -> wasmtime::Result<Resource<DynPollable>> {
            super::monotonic_clock::Host::subscribe_instant(&mut self.0.clocks(id), when)
        }

        fn subscribe_duration(
            &mut self,
            id: NamedId,
            duration: WasiDuration,
        ) -> wasmtime::Result<Resource<DynPollable>> {
            super::monotonic_clock::Host::subscribe_duration(&mut self.0.clocks(id), duration)
        }
    }
}
