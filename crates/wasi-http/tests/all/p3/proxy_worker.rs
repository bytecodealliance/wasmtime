//! A request rejected before it reaches the guest must not tear down the
//! worker that is already handling another request.

use crate::p3::Ctx;
use http_body_util::BodyExt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};
use test_programs_artifacts::P3_CLI_SERVE_SLEEP_COMPONENT;
use wasmtime::component::{Component, Linker};
use wasmtime::{Store, StoreContextMut};
use wasmtime_wasi_http::handler::{
    HandlerState, Instance, ProxyHandler, ProxyPre, ShouldAccept, WorkerExpiration, WorkerState,
    WorkerStatus,
};
use wasmtime_wasi_http::p3::bindings::ServicePre;
use wasmtime_wasi_http::{ErrorResponse, WasiBody, WasiHttpCtxView, WasiHttpView};

/// Pending polls of the in-flight worker after the guest blocks, including
/// the re-poll that publishes the worker and later turns of the store.
const WORKER_POLLS_BEFORE_REJECTED_REQUEST: usize = 4;

struct Shared {
    started: AtomicBool,
    pendings: AtomicUsize,
    instances: AtomicUsize,
}

struct TestHandler {
    shared: Arc<Shared>,
    pre: ServicePre<Ctx>,
}

struct InstanceState {
    shared: Arc<Shared>,
}

struct NeverExpire;

impl WorkerExpiration for NeverExpire {
    fn poll(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        _state: WorkerStatus,
        _start: Instant,
    ) -> Poll<()> {
        Poll::Pending
    }
}

impl WorkerState for InstanceState {
    type StoreData = Ctx;
    type RequestData = ();

    fn should_accept_request(&self, concurrent_count: usize, _total_count: usize) -> ShouldAccept {
        if concurrent_count >= 2 {
            ShouldAccept::No
        } else {
            ShouldAccept::Yes
        }
    }

    fn on_request_start(
        &self,
        _store: StoreContextMut<'_, Ctx>,
        _data: (),
        _task_group: wasmtime::component::TaskGroupId,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + Sync>> {
        self.shared.started.store(true, Relaxed);
        Box::pin(std::future::pending())
    }

    fn drop(&self, _store: Store<Ctx>, _result: Result<(), wasmtime::Error>) {}

    fn poll<T>(&self, future: Pin<&mut impl Future<Output = T>>, cx: &mut Context<'_>) -> Poll<T> {
        let poll = future.poll(cx);
        if poll.is_pending() && self.shared.started.load(Relaxed) {
            let n = self.shared.pendings.fetch_add(1, Relaxed);
            // The store may still have queued work on the first pending
            // polls, so it is not yet willing to take another call. A few
            // extra turns let that drain before the test sends the rejected
            // request to this worker.
            if n + 1 < WORKER_POLLS_BEFORE_REJECTED_REQUEST {
                cx.waker().wake_by_ref();
            }
        }
        poll
    }
}

impl HandlerState for TestHandler {
    type StoreData = Ctx;
    type WorkerExpiration = NeverExpire;
    type WorkerState = InstanceState;

    fn instantiate(
        &self,
    ) -> impl Future<Output = wasmtime::Result<Instance<Ctx, NeverExpire, InstanceState>>> + Send
    {
        let pre = self.pre.clone();
        let shared = self.shared.clone();
        async move {
            shared.instances.fetch_add(1, Relaxed);
            let mut store = Store::new(pre.engine(), Ctx::new());
            let proxy = ProxyPre::P3(pre).instantiate_async(&mut store).await?;
            Ok(Instance {
                store,
                proxy,
                view: http_view,
                expiration: NeverExpire,
                state: InstanceState { shared },
            })
        }
    }
}

fn http_view(ctx: &mut Ctx) -> WasiHttpCtxView<'_> {
    ctx.http()
}

fn request(host: bool) -> http::Request<WasiBody> {
    let mut builder = http::Request::builder()
        .method(http::Method::GET)
        .uri("http://example.com/");
    if host {
        builder = builder.header(http::header::HOST, "example.com");
    }
    builder
        .body(
            http_body_util::Empty::new()
                .map_err(|err: std::convert::Infallible| match err {})
                .boxed_unsync(),
        )
        .unwrap()
}

#[test_log::test(tokio::test(flavor = "multi_thread"))]
async fn rejected_request_keeps_other_requests() -> wasmtime::Result<()> {
    let engine = test_programs_artifacts::engine(|config| {
        config.wasm_component_model_async(true);
    });
    let component = Component::from_file(&engine, P3_CLI_SERVE_SLEEP_COMPONENT)?;
    let mut linker = Linker::new(&engine);
    wasmtime_wasi::p2::add_to_linker_async(&mut linker)?;
    wasmtime_wasi::p3::add_to_linker(&mut linker)?;
    wasmtime_wasi_http::p3::add_to_linker(&mut linker)?;
    let pre = ServicePre::new(linker.instantiate_pre(&component)?)?;

    let shared = Arc::new(Shared {
        started: AtomicBool::new(false),
        pendings: AtomicUsize::new(0),
        instances: AtomicUsize::new(0),
    });
    let handler = ProxyHandler::new(TestHandler {
        shared: shared.clone(),
        pre,
    });

    let sleep = tokio::spawn({
        let handler = handler.clone();
        async move { handler.handle((), request(true)).await }
    });

    tokio::time::timeout(Duration::from_secs(30), async {
        while shared.pendings.load(Relaxed) < WORKER_POLLS_BEFORE_REJECTED_REQUEST {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("in-flight worker never polled");

    let bad = handler.handle((), request(false)).await;
    let err = bad.expect_err("missing Host should fail the request");
    let response = err
        .downcast_ref::<ErrorResponse>()
        .expect("missing Host should be an HTTP error response");
    assert_eq!(response.status(), http::StatusCode::BAD_REQUEST);
    assert_eq!(
        shared.instances.load(Relaxed),
        1,
        "rejected request opened another instance (pendings={})",
        shared.pendings.load(Relaxed)
    );

    match tokio::time::timeout(Duration::from_secs(2), sleep).await {
        Ok(Ok(Ok(response))) => panic!("in-flight request produced a response: {response:?}"),
        Ok(Ok(Err(err))) => panic!("in-flight request ended: {err:?}"),
        Ok(Err(err)) => panic!("in-flight task panicked: {err}"),
        Err(_) => {}
    }
    Ok(())
}
