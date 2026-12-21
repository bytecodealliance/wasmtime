use crate::FieldMap;
use crate::p3::bindings::http::client::{Host, HostWithStore};
use crate::p3::bindings::http::types::{Request, Response};
use crate::p3::body::{Body, BodyExt as _, BodyWithPrefix};
use crate::p3::{HttpError, HttpResult};
use crate::{Error, WasiHttp, WasiHttpCtxView};
use core::cell::Cell;
use core::future::poll_fn;
use core::pin::Pin;
use core::task::{Context, Poll, Waker};
use http_body_util::BodyExt as _;
use std::sync::Arc;
use tokio::sync::oneshot;
use tracing::debug;
use wasmtime::AsContextMut as _;
use wasmtime::component::{Accessor, HasData, Resource};
use wasmtime::error::Context as _;

const DROPPED_FUTURE_ERROR: &str =
    "Future indicating transmission result dropped without being resolved.";

async fn io_task_result(rx: oneshot::Receiver<Result<(), Error>>) -> Result<(), Error> {
    rx.await
        .unwrap_or_else(|_| Err(Error::InternalError(Some(DROPPED_FUTURE_ERROR.to_string()))))
}

fn send_dummy_io_err<T, D>(
    store: &Accessor<T, D>,
    mut getter: impl FnMut(&mut T) -> WasiHttpCtxView<'_>,
    e: Error,
    io_result_tx: oneshot::Sender<Result<(), Error>>,
) -> HttpError
where
    D: HasData,
{
    let err_code =
        store.with(|mut store| getter(store.as_context_mut().data_mut()).error_to_p3(&e));
    _ = io_result_tx.send(Err(e));
    err_code.into()
}

/// Outcome observed from the outgoing request body.
enum BodyOutcome {
    /// The body reached end-of-stream cleanly.
    Complete,
    /// The body returned an error from `poll_frame`.
    Errored,
}

/// Tracks whether the outgoing request body finished cleanly or errored.
///
/// Signals [`BodyOutcome::Complete`] when the body reaches end-of-stream and
/// [`BodyOutcome::Errored`] if `poll_frame` returns an error. If the body is
/// dropped before either happens, the sender is dropped without sending so the
/// caller only treats it as complete when the request method and headers allow
/// skipping the body (such as a bodyless HTTP/1 `GET`, `HEAD`, or `CONNECT`).
struct NotifyBody<B> {
    body: B,
    done: Cell<Option<oneshot::Sender<BodyOutcome>>>,
}

impl<B> NotifyBody<B> {
    fn new(body: B, done: oneshot::Sender<BodyOutcome>) -> Self {
        Self {
            body,
            done: Cell::new(Some(done)),
        }
    }

    fn finish(&self, outcome: BodyOutcome) {
        if let Some(tx) = self.done.take() {
            _ = tx.send(outcome);
        }
    }
}

impl<B> http_body::Body for NotifyBody<B>
where
    B: http_body::Body + Unpin,
{
    type Data = B::Data;
    type Error = B::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        let poll = Pin::new(&mut self.body).poll_frame(cx);
        match &poll {
            Poll::Ready(None) => self.finish(BodyOutcome::Complete),
            Poll::Ready(Some(Ok(frame))) if frame.is_trailers() || self.body.is_end_stream() => {
                self.finish(BodyOutcome::Complete);
            }
            Poll::Ready(Some(Err(_))) => self.finish(BodyOutcome::Errored),
            Poll::Ready(Some(Ok(_))) | Poll::Pending => {}
        }
        poll
    }

    fn is_end_stream(&self) -> bool {
        let end = self.body.is_end_stream();
        if end {
            self.finish(BodyOutcome::Complete);
        }
        end
    }

    fn size_hint(&self) -> http_body::SizeHint {
        self.body.size_hint()
    }
}

impl<T> HostWithStore<T> for WasiHttp {
    async fn send(
        store: &Accessor<T, Self>,
        req: Resource<Request>,
    ) -> HttpResult<Resource<Response>> {
        let getter = store.getter();
        send(store, getter, req).await
    }
}

async fn send<T, D>(
    store: &Accessor<T, D>,
    mut getter: impl FnMut(&mut T) -> WasiHttpCtxView<'_> + Copy + Unpin + Send + 'static,
    req: Resource<Request>,
) -> HttpResult<Resource<Response>>
where
    D: HasData,
    T: 'static,
{
    // The I/O result will be sent on this channel
    let (io_result_tx, io_result_rx) = oneshot::channel();

    // Signaled once the request body finishes cleanly so `transmit` does not
    // have to wait for the response body to be consumed.
    let (body_done_tx, body_done_rx) = oneshot::channel();

    // Response processing result will be sent on this channel
    let (res_result_tx, res_result_rx) = oneshot::channel();

    let fut = store.with(|mut store| {
        let WasiHttpCtxView { table, .. } = getter(store.data_mut());
        let req = table
            .delete(req)
            .context("failed to delete request from table")
            .map_err(HttpError::trap)?;
        let (req, options) =
            req.into_http_with_getter(&mut store, io_task_result(io_result_rx), getter)?;
        // HTTP/1 skips reading the body (sending `Content-Length: 0` and
        // dropping it without calling `poll_frame`) for `GET`, `HEAD`, and
        // `CONNECT` when no body length or transfer encoding is specified.
        let body_may_be_skipped = matches!(
            *req.method(),
            http::Method::GET | http::Method::HEAD | http::Method::CONNECT
        ) && http_body::Body::size_hint(req.body()).exact().is_none()
            && !req.headers().contains_key(http::header::CONTENT_LENGTH)
            && !req.headers().contains_key(http::header::TRANSFER_ENCODING);
        let req = req.map(|body| NotifyBody::new(body, body_done_tx).boxed_unsync());
        HttpResult::Ok((
            getter(store.data_mut()).hooks.send_request(
                req,
                options.as_deref().copied(),
                Box::new(async {
                    // Forward the response processing result to `WasiHttpCtx` implementation
                    let Ok(fut) = res_result_rx.await else {
                        return Ok(());
                    };
                    Box::into_pin(fut).await
                }),
            ),
            body_may_be_skipped,
        ))
    });
    let (fut, body_may_be_skipped) = match fut {
        Ok(fut) => fut,
        Err(e) => match e.downcast() {
            Ok(err_code) => {
                _ = io_result_tx.send(Err(err_code.clone().into()));
                return Err(err_code.into());
            }
            Err(e) => {
                let e = Error::InternalError(Some(format!("{e}")));
                return Err(send_dummy_io_err(store, getter, e, io_result_tx));
            }
        },
    };
    let (res, io) = match Box::into_pin(fut).await {
        Ok(r) => r,
        Err(e) => {
            return Err(send_dummy_io_err(store, getter, e, io_result_tx));
        }
    };
    let (
        http::response::Parts {
            status,
            headers,
            extensions,
            ..
        },
        body,
    ) = res.into_parts();

    let mut io = Box::into_pin(io);
    let body = match io.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(Ok(())) => {
            _ = io_result_tx.send(Ok(()));
            body
        }
        Poll::Ready(Err(e)) => {
            return Err(send_dummy_io_err(store, getter, e, io_result_tx));
        }
        Poll::Pending => {
            // I/O driver still needs to be polled, spawn a task
            let (done_tx, done_rx) = oneshot::channel::<()>();
            let io = Arc::new(wasmtime_wasi::runtime::spawn(async move {
                let _done_tx = done_tx;
                let mut io_result_tx = Some(io_result_tx);
                let mut body_done = Some(body_done_rx);
                let res = poll_fn(|cx| {
                    if let Poll::Ready(res) = io.as_mut().poll(cx) {
                        return Poll::Ready(res);
                    }
                    if let Some(rx) = body_done.as_mut() {
                        if let Poll::Ready(res) = Pin::new(rx).poll(cx) {
                            body_done = None;
                            let complete = match res {
                                Ok(BodyOutcome::Complete) => true,
                                Ok(BodyOutcome::Errored) => false,
                                Err(_) => body_may_be_skipped,
                            };
                            if complete {
                                // Resolve `transmit` once the request body has
                                // finished cleanly (or been dropped for a
                                // bodyless HTTP/1 request), while continuing
                                // to drive `io` until the response completes.
                                if let Some(tx) = io_result_tx.take() {
                                    _ = tx.send(Ok(()));
                                }
                            }
                        }
                    }
                    Poll::Pending
                })
                .await;
                debug!(?res, "`send_request` I/O future finished");
                if let Some(tx) = io_result_tx.take() {
                    _ = tx.send(res);
                }
            }));
            // The store holds a reference to the task until it finishes, so
            // that dropping the store cancels any I/O not referenced by
            // anything outside the store, e.g. a response body handed to the
            // host.
            let store_io = Arc::clone(&io);
            store
                .spawn(async move |_| {
                    let _io = store_io;
                    _ = done_rx.await;
                    Ok(())
                })
                .map_err(HttpError::trap)?;
            // Attach a reference to the io task to the response body so that
            // it isn't cancelled while the body is being read.
            body.with_state(io).boxed_unsync()
        }
    };
    store.with(|mut store| {
        let view = getter(store.data_mut());
        let res = Response {
            status,
            headers: FieldMap::new_immutable(view.hooks, headers),
            extensions,
            body: Body::Host {
                body: BodyWithPrefix::new(body),
                result_tx: res_result_tx,
            },
        };
        view.table
            .push(res)
            .context("failed to push response to table")
            .map_err(HttpError::trap)
    })
}

impl Host for WasiHttpCtxView<'_> {}

mod named {
    use crate::p3::bindings::http::types::{ErrorCode, Request, Response};
    use crate::p3::bindings::named_imports::wasi::http::client::{Host, HostWithStore};
    use crate::p3::{HttpError, HttpResult};
    use crate::{WasiHttpNamed, WasiHttpNamedView};
    use wasmtime::component::{Accessor, Resource};
    use wasmtime_wasi::{NamedId, WasiCtxNamedView};

    impl<T, U> HostWithStore<U> for WasiHttpNamed<T>
    where
        T: WasiHttpNamedView,
        U: 'static,
    {
        async fn send(
            store: &Accessor<U, Self>,
            id: NamedId,
            req: Resource<Request>,
        ) -> HttpResult<Resource<Response>> {
            let getter = store.getter();
            super::send(store, move |data| getter(data).0.http(id), req).await
        }
    }

    impl<T> Host for WasiCtxNamedView<'_, T>
    where
        T: WasiHttpNamedView,
    {
        fn convert_error_code(&mut self, error: HttpError) -> wasmtime::Result<ErrorCode> {
            error.downcast()
        }
    }
}
