//! Automatic, store-local identities assigned during recorded construction.
//!
//! IDs are assigned by runtime object order, never by pointers or export names.
//! Pointers are used only for reverse lookup in the current process. In
//! particular an imported alias has the same ID as its underlying definition.
//!
//! These are distinct from the store's own indices, such as `InstanceId`, which
//! depend on implementation details such as the dummy instances that own host
//! memories and tables, while IDs in a trace must mean the same to other
//! versions of Wasmtime.
//!
//! Functions, memories, tables, and globals are identified canonically, by
//! [`FuncId`] and [`EntityId`]: as the definition of an instance, by its
//! defined index, or otherwise as a host object, numbered in the order in which
//! the trace defines host objects of its kind.

use super::*;
use crate::Instance;
use crate::runtime::externals::{GlobalHashKey, TableHashKey};
use crate::runtime::memory::MemoryHashKey;
use crate::runtime::vm::VMFuncRefHashKey;
use core::hash::Hash;
use core::ops::Index;
use wasmtime_environ::collections::TryPrimaryMap;
use wasmtime_environ::{
    DefinedFuncIndex, DefinedGlobalIndex, DefinedMemoryIndex, DefinedTableIndex, EntityRef,
};

macro_rules! define_ids {
    ($($(#[$attr:meta])* $name:ident;)*) => {
        $(
            $(#[$attr])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub(super) struct $name(u32);
            wasmtime_environ::entity_impl!($name);

            impl Codec for $name {
                fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
                    writer.u32(self.as_u32())
                }

                fn decode(reader: &mut Reader<'_>) -> Result<Self> {
                    Ok(Self::from_u32(reader.u32()?))
                }
            }
        )*
    };
}

define_ids! {
    /// The ID of a module in a trace.
    RecordedModule;
    /// The ID of an instance in a trace: the number of instances created
    /// before it.
    RecordedInstance;
    /// The ID of a call across the host/Wasm boundary in a trace.
    RecordedCall;
}

macro_rules! define_positions {
    ($($(#[$attr:meta])* $name:ident;)*) => {
        $(
            $(#[$attr])*
            #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub(super) struct $name(u32);
            wasmtime_environ::entity_impl!($name);
        )*
    };
}

define_positions! {
    /// The position of a memory in the order in which memories were created
    /// (see `Entities::order`): a dense index, which is the same in every
    /// replay of a trace.
    MemoryPosition;
    /// Like [`MemoryPosition`], for tables.
    TablePosition;
    /// Like [`MemoryPosition`], for globals.
    GlobalPosition;
}

codec::byte_enum! {
    /// The kind of an object ID.
    pub(super) enum IdKind("kind of object ID") {
        /// A null function reference.
        Null = 0,
        /// `Host(n)`.
        Host = 1,
        /// `Defined(instance, index)`.
        Defined = 2,
        /// `FuncId::Startup(instance)`.
        Startup = 3,
    }
}

/// Writes an object ID as its kind and two `u32`s.
fn encode_id(writer: &mut Writer<'_>, kind: IdKind, a: u32, b: u32) -> Result<()> {
    writer.encode(&kind)?;
    writer.u32(a)?;
    writer.u32(b)
}

/// Reads [`encode_id`].
fn decode_id(reader: &mut Reader<'_>) -> Result<(IdKind, u32, u32)> {
    Ok((reader.decode()?, reader.u32()?, reader.u32()?))
}

/// The canonical identity of a memory, table, or global in a trace, where
/// `I` is the kind of index of the module's definitions of that kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum EntityId<I> {
    /// An object that the host created: the `n`th such object of its kind,
    /// in the order of the records that define them.
    Host(u32),
    /// An object that an instance defines, by its defined index.
    Defined(RecordedInstance, I),
}

/// The ID of a memory in a trace.
pub(super) type MemoryId = EntityId<DefinedMemoryIndex>;
/// The ID of a table in a trace.
pub(super) type TableId = EntityId<DefinedTableIndex>;
/// The ID of a global in a trace.
pub(super) type GlobalId = EntityId<DefinedGlobalIndex>;

/// IDs are encoded as an [`IdKind`] and two `u32`s:
///
/// * `Host, n, 0`: `Host(n)`.
/// * `Defined, instance, index`: `Defined(instance, index)`.
impl<I: EntityRef> Codec for EntityId<I> {
    fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
        match self {
            Self::Host(n) => encode_id(writer, IdKind::Host, *n, 0),
            Self::Defined(instance, index) => {
                let index = u32::try_from(index.index())?;
                encode_id(writer, IdKind::Defined, instance.as_u32(), index)
            }
        }
    }

    fn decode(reader: &mut Reader<'_>) -> Result<Self> {
        Ok(match decode_id(reader)? {
            (IdKind::Host, n, 0) => Self::Host(n),
            (IdKind::Defined, instance, index) => Self::Defined(
                RecordedInstance::from_u32(instance),
                I::new(usize::try_from(index)?),
            ),
            _ => bail!("invalid object ID in trace"),
        })
    }
}

/// The canonical identity of a function in a trace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum FuncId {
    /// A host function: the `n`th host function that the trace defines, with
    /// a `HOST` record. These are names that the trace introduces, which
    /// replay binds to stubs of its own.
    Host(u32),
    /// A function that an instance defines, by its index among the module's
    /// defined functions.
    Defined(RecordedInstance, DefinedFuncIndex),
    /// An instance's startup function, which is not a function of its module
    /// and so cannot be referred to.
    Startup(RecordedInstance),
}

/// Nullable function references are encoded as an [`IdKind`] and two `u32`s:
///
/// * `Null, 0, 0`: null.
/// * `Host, n, 0`: `Host(n)`.
/// * `Defined, instance, index`: `Defined(instance, index)`.
/// * `Startup, instance, 0`: `Startup(instance)`.
impl Codec for Option<FuncId> {
    fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
        match self {
            None => encode_id(writer, IdKind::Null, 0, 0),
            Some(FuncId::Host(n)) => encode_id(writer, IdKind::Host, *n, 0),
            Some(FuncId::Defined(instance, index)) => {
                encode_id(writer, IdKind::Defined, instance.as_u32(), index.as_u32())
            }
            Some(FuncId::Startup(instance)) => {
                encode_id(writer, IdKind::Startup, instance.as_u32(), 0)
            }
        }
    }

    fn decode(reader: &mut Reader<'_>) -> Result<Self> {
        Ok(match decode_id(reader)? {
            (IdKind::Null, 0, 0) => None,
            (IdKind::Host, n, 0) => Some(FuncId::Host(n)),
            (IdKind::Defined, instance, index) => Some(FuncId::Defined(
                RecordedInstance::from_u32(instance),
                DefinedFuncIndex::from_u32(index),
            )),
            (IdKind::Startup, instance, 0) => {
                Some(FuncId::Startup(RecordedInstance::from_u32(instance)))
            }
            _ => bail!("invalid function reference in trace"),
        })
    }
}

/// Non-null function references are encoded as nullable ones are.
impl Codec for FuncId {
    fn encode(&self, writer: &mut Writer<'_>) -> Result<()> {
        writer.encode(&Some(*self))
    }

    fn decode(reader: &mut Reader<'_>) -> Result<Self> {
        reader
            .decode::<Option<Self>>()?
            .ok_or_else(|| format_err!("null function in trace"))
    }
}

impl FuncId {
    pub fn is_host(self) -> bool {
        matches!(self, Self::Host(_))
    }
}

pub(super) struct FuncInfo {
    pub func: Func,
    pub params: TryVec<Kind>,
    pub results: TryVec<Kind>,
}

/// The registered functions, by ID.
#[derive(Default)]
pub(super) struct Funcs(TryHashMap<FuncId, FuncInfo>);

impl Funcs {
    pub fn get(&self, id: FuncId) -> Option<&FuncInfo> {
        self.0.get(&id)
    }
}

impl Index<FuncId> for Funcs {
    type Output = FuncInfo;

    /// Looks up a function that is known to be registered.
    fn index(&self, id: FuncId) -> &FuncInfo {
        self.get(id).expect("function is registered")
    }
}

/// The registered memories, tables, or globals, by ID, where `K` is the key
/// that identifies an object of the kind within its store.
pub(super) struct Entities<I, T, K> {
    by_id: TryHashMap<EntityId<I>, T>,
    /// The position in `order` of each object, by its key.
    by_key: TryHashMap<K, usize>,
    /// The IDs of all registered objects, in the order in which they were
    /// created (registered).
    ///
    /// Replay creates objects in the same order as the recording did, so this
    /// order is the same in every replay of a trace, and an object's position
    /// in it is a stable, dense index for that object. Checkpoints use it to
    /// store per-object state, such as the image of each memory, as a plain
    /// vector: the `i`th image in a checkpoint belongs to the object at
    /// [`Entities::id_at`]`(i)`.
    ///
    /// Objects are never unregistered, even when a replay is rewound to a
    /// point before they were created (they are reused when replay reaches
    /// their creation again; see `replay::checkpoint`). So a checkpoint that
    /// holds `n` images covers exactly the first `n` objects in this order, and
    /// any objects after those were created after the checkpoint.
    order: TryVec<EntityId<I>>,
    /// The number of host objects, and the `n` of the next `EntityId::Host`.
    hosts: u32,
}

impl<I, T, K> Default for Entities<I, T, K> {
    fn default() -> Self {
        Self {
            by_id: TryHashMap::default(),
            by_key: TryHashMap::default(),
            order: TryVec::new(),
            hosts: 0,
        }
    }
}

impl<I: Copy + Eq + Hash, T: Copy, K: Eq + Hash> Entities<I, T, K> {
    pub fn get(&self, id: EntityId<I>) -> Option<T> {
        self.by_id.get(&id).copied()
    }

    /// Looks up an object that the trace refers to.
    pub fn get_recorded(&self, id: EntityId<I>) -> Result<T> {
        self.get(id)
            .ok_or_else(|| format_err!("invalid object ID in trace"))
    }

    /// The number of registered objects.
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// The ID of the `i`th object to have been created.
    pub fn id_at(&self, i: usize) -> EntityId<I> {
        self.order[i]
    }

    /// The registered objects, in the order in which they were created.
    pub fn values(&self) -> impl Iterator<Item = T> + '_ {
        self.order.iter().map(|id| self[*id])
    }

    pub fn find(&self, key: &K) -> Option<EntityId<I>> {
        self.position(key).map(|i| self.order[i])
    }

    /// The position of an object in the order in which objects were created
    /// (see `order`), by its key.
    pub fn position(&self, key: &K) -> Option<usize> {
        self.by_key.get(key).copied()
    }

    /// The ID that the next host object will have.
    pub fn next_host(&self) -> EntityId<I> {
        EntityId::Host(self.hosts)
    }

    /// Registers an object, which must not be registered yet, as `id`.
    pub fn add(&mut self, id: EntityId<I>, key: K, object: T) -> Result<()> {
        self.order.reserve(1)?;
        let previous = self.by_id.insert(id, object)?;
        debug_assert!(previous.is_none(), "duplicate object ID");
        self.by_key.insert(key, self.order.len())?;
        self.order.push(id)?;
        Ok(())
    }

    /// Registers a host object, which must not be registered yet, with the
    /// next host ID, returning its `n` (see [`EntityId::Host`]).
    pub fn add_host(&mut self, key: K, object: T) -> Result<u32> {
        let n = self.hosts;
        let hosts = n
            .checked_add(1)
            .ok_or_else(|| format_err!("too many host objects"))?;
        self.add(EntityId::Host(n), key, object)?;
        self.hosts = hosts;
        Ok(n)
    }
}

impl<I: Copy + Eq + Hash, T: Copy, K: Eq + Hash> Index<EntityId<I>> for Entities<I, T, K> {
    type Output = T;

    /// Looks up an object that is known to be registered.
    fn index(&self, id: EntityId<I>) -> &T {
        self.by_id.get(&id).expect("object is registered")
    }
}

#[derive(Default)]
pub(super) struct Objects {
    pub funcs: Funcs,
    funcs_by_key: TryHashMap<VMFuncRefHashKey, FuncId>,
    /// The number of host functions, and the `n` of the next `FuncId::Host`.
    hosts: u32,
    pub instances: TryPrimaryMap<RecordedInstance, Instance>,
    pub memories: Entities<DefinedMemoryIndex, Memory, MemoryHashKey>,
    pub tables: Entities<DefinedTableIndex, crate::Table, TableHashKey>,
    pub globals: Entities<DefinedGlobalIndex, crate::Global, GlobalHashKey>,
    pub modules: TryPrimaryMap<RecordedModule, crate::Module>,
}

impl Objects {
    /// The function that `id` refers to in a trace.
    pub fn referable_func(&self, id: FuncId) -> Result<Func> {
        ensure!(
            !matches!(id, FuncId::Startup(_)),
            "instance startup cannot be used as a function reference"
        );
        let func = self
            .funcs
            .get(id)
            .ok_or_else(|| format_err!("invalid function ID in trace"))?;
        Ok(func.func)
    }

    /// The function that a decoded function reference refers to.
    pub fn decode_ref(&self, id: Option<FuncId>) -> Result<Option<Func>> {
        id.map(|id| self.referable_func(id)).transpose()
    }

    /// The ID that the next host function will have.
    pub fn next_host(&self) -> FuncId {
        FuncId::Host(self.hosts)
    }

    /// Registers a host function, which must not be registered yet, with the
    /// next host function ID, returning its `n` (see [`FuncId::Host`]).
    pub fn add_host_func(&mut self, store: &StoreOpaque, func: Func) -> Result<u32> {
        let n = self.hosts;
        let hosts = n
            .checked_add(1)
            .ok_or_else(|| format_err!("too many host functions"))?;
        self.add_func(store, func, FuncId::Host(n))?;
        self.hosts = hosts;
        Ok(n)
    }

    /// Registers `func`, which must not be registered yet, as `id`.
    pub fn add_func(&mut self, store: &StoreOpaque, func: Func, id: FuncId) -> Result<()> {
        // SAFETY: the store owns the function and its context.
        let (key, magic) = unsafe {
            let raw = func.vm_func_ref(store);
            let raw = raw.as_ref();
            (raw.hash_key(), raw.vmctx.as_non_null().as_ref().magic)
        };
        let host = match magic {
            wasmtime_environ::VMCONTEXT_MAGIC => false,
            wasmtime_environ::VM_ARRAY_CALL_HOST_FUNC_MAGIC => true,
            // Component trampolines and intrinsics are host functions to the
            // core Wasm that imports them.
            #[cfg(feature = "component-model")]
            wasmtime_environ::component::VMCOMPONENT_MAGIC => true,
            _ => bail!("unsupported function context in record/replay"),
        };
        ensure!(
            host == id.is_host(),
            "unregistered guest function crossed the record/replay boundary"
        );
        let ty = func.load_ty(store);
        let mut params = TryVec::with_capacity(ty.params().len())?;
        for param in ty.params() {
            params.push(Kind::new(&param))?;
        }
        let mut results = TryVec::with_capacity(ty.results().len())?;
        for result in ty.results() {
            results.push(Kind::new(&result))?;
        }
        // Replay reconstructs host functions from their signatures.
        if host
            && params
                .iter()
                .chain(&results)
                .any(|k| *k == Kind::Unsupported)
        {
            bail!(codec::UNSUPPORTED);
        }
        let previous = self.funcs.0.insert(
            id,
            FuncInfo {
                func,
                params,
                results,
            },
        )?;
        debug_assert!(previous.is_none(), "duplicate function ID {id:?}");
        self.funcs_by_key.insert(key, id)?;
        Ok(())
    }

    pub fn find_func(&self, store: &StoreOpaque, func: Func) -> Result<FuncId> {
        // SAFETY: the store owns the function.
        self.find_func_ref(unsafe { func.vm_func_ref(store).as_ref() })
    }

    pub fn find_func_ref(&self, func: &VMFuncRef) -> Result<FuncId> {
        self.lookup_func_ref(func)
            .ok_or_else(|| format_err!("unregistered function crossed the record/replay boundary"))
    }

    /// Like `find_func`, for a function that may not be registered.
    pub fn lookup_func(&self, store: &StoreOpaque, func: Func) -> Option<FuncId> {
        // SAFETY: the store owns the function.
        self.lookup_func_ref(unsafe { func.vm_func_ref(store).as_ref() })
    }

    fn lookup_func_ref(&self, func: &VMFuncRef) -> Option<FuncId> {
        self.funcs_by_key.get(&func.hash_key()).copied()
    }

    /// Registers a memory that the host created.
    pub fn add_host_memory(&mut self, store: &StoreOpaque, memory: Memory) -> Result<u32> {
        self.memories.add_host(memory.hash_key(store), memory)
    }

    pub fn find_memory(&self, store: &StoreOpaque, memory: Memory) -> Option<MemoryId> {
        self.memories.find(&memory.hash_key(store))
    }

    /// The position of a memory in the order in which memories were created
    /// (see `Entities::order`).
    pub fn memory_position(&self, store: &StoreOpaque, memory: Memory) -> Option<usize> {
        self.memories.position(&memory.hash_key(store))
    }

    #[cfg(feature = "component-model")]
    pub fn find_global_definition(
        &self,
        definition: NonNull<crate::runtime::vm::VMGlobalDefinition>,
    ) -> Option<GlobalId> {
        self.globals.find(&GlobalHashKey::new(definition))
    }

    /// Registers a table that the host created.
    pub fn add_host_table(&mut self, store: &StoreOpaque, table: crate::Table) -> Result<u32> {
        self.tables.add_host(table.hash_key(store), table)
    }

    pub fn find_table(&self, store: &StoreOpaque, table: crate::Table) -> Option<TableId> {
        self.tables.find(&table.hash_key(store))
    }

    /// Registers a global that the host created.
    pub fn add_host_global(&mut self, store: &StoreOpaque, global: crate::Global) -> Result<u32> {
        self.globals.add_host(global.hash_key(store), global)
    }

    pub fn find_global(&self, store: &StoreOpaque, global: crate::Global) -> Option<GlobalId> {
        self.globals.find(&global.hash_key(store))
    }
}
