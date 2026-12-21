/**
 * \file wasmtime/future.h
 *
 * \brief Wasmtime future type declaration
 *
 * This file declares the `wasmtime_call_future_t` type so it can be used by
 * both `wasi.h` and `wasmtime/async.h`.
 *
 */

#ifndef WASMTIME_FUTURE_H
#define WASMTIME_FUTURE_H

/**
 * \brief The structure representing a asynchronously running function.
 *
 * This structure is always owned by the caller and must be deleted using
 * #wasmtime_call_future_delete.
 *
 * Functions that return this type require that the parameters to the function
 * are unmodified until this future is destroyed.
 */
typedef struct wasmtime_call_future wasmtime_call_future_t;

#endif // WASMTIME_FUTURE_H
