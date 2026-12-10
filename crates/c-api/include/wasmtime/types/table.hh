/**
 * \file wasmtime/types/table.hh
 */

#ifndef WASMTIME_TYPES_TABLE_HH
#define WASMTIME_TYPES_TABLE_HH

#include <optional>
#include <wasmtime/error.hh>
#include <wasmtime/table.h>
#include <wasmtime/types/val.hh>

namespace wasmtime {

/**
 * \brief Type information about a WebAssembly table.
 */
class TableType {
  friend class Table;

  struct deleter {
    void operator()(wasm_tabletype_t *p) const { wasm_tabletype_delete(p); }
  };

  std::unique_ptr<wasm_tabletype_t, deleter> ptr;

public:
  /// Non-owning reference to a `TableType`, must not be used after the original
  /// owner is deleted.
  class Ref {
    friend class TableType;

    const wasm_tabletype_t *ptr;

  public:
    /// Creates a reference from the raw underlying C API representation.
    Ref(const wasm_tabletype_t *ptr) : ptr(ptr) {}
    /// Creates a reference to the provided `TableType`.
    Ref(const TableType &ty) : Ref(ty.ptr.get()) {}

    /// Returns the minimum size of this table type, in elements.
    uint64_t minimum() const { return wasmtime_tabletype_minimum(ptr); }

    /// Returns the maximum size of this table type, in elements, if present.
    std::optional<uint64_t> maximum() const {
      uint64_t max = 0;
      if (wasmtime_tabletype_maximum(ptr, &max)) {
        return max;
      }
      return std::nullopt;
    }

    /// Returns whether or not this is a 64-bit table type.
    bool is_64() const { return wasmtime_tabletype_is64(ptr); }

    /// Returns the type of value that is stored in this table.
    ValType::Ref element() const { return wasm_tabletype_element(ptr); }
  };

private:
  Ref ref;
  TableType(wasm_tabletype_t *ptr) : ptr(ptr), ref(ptr) {}

public:
  /// Creates a new table type from the specified element type, minimum size,
  /// and optional maximum size.
  ///
  /// Returns an error if `ty` isn't a reference type or if `min` is greater
  /// than `max`.
  static Result<TableType> create(ValType ty, uint32_t min,
                                  std::optional<uint32_t> max = std::nullopt) {
    wasm_limits_t limits;
    limits.min = min;
    limits.max = max.value_or(wasm_limits_max_default);
    wasm_tabletype_t *ptr = wasm_tabletype_new(ty.ptr.release(), &limits);
    if (ptr == nullptr) {
      return Error("invalid table type");
    }
    return TableType(ptr);
  }
  /// Clones the given reference into a new table type.
  TableType(Ref other) : TableType(wasm_tabletype_copy(other.ptr)) {}
  /// Copies another table type into this one.
  TableType(const TableType &other)
      : TableType(wasm_tabletype_copy(other.ptr.get())) {}
  /// Copies another table type into this one.
  TableType &operator=(const TableType &other) {
    ptr.reset(wasm_tabletype_copy(other.ptr.get()));
    ref = ptr.get();
    return *this;
  }
  ~TableType() = default;
  /// Moves the table type resources from another type to this one.
  TableType(TableType &&other) = default;
  /// Moves the table type resources from another type to this one.
  TableType &operator=(TableType &&other) = default;

  /// \brief Returns the underlying `Ref`, a non-owning reference pointing to
  /// this instance.
  Ref *operator->() { return &ref; }
  /// \brief Returns the underlying `Ref`, a non-owning reference pointing to
  /// this instance.
  Ref *operator*() { return &ref; }
};

}; // namespace wasmtime

#endif // WASMTIME_TYPES_TABLE_HH
