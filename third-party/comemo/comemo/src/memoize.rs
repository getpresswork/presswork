// Presswork changed this file. Refer to third-party/comemo/README.md.
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};

use parking_lot::RwLock;
use siphasher::sip128::{Hasher128, SipHasher13};

use crate::accelerate;
use crate::constraint::Constraint;
use crate::input::Input;
use crate::track::Call;
use crate::tree::{CallTree, InsertError};

/// The global list of eviction functions.
static EVICTORS: RwLock<Vec<fn(usize)>> = RwLock::new(Vec::new());

/// Executes a function, trying to use a cached result for it.
#[allow(clippy::type_complexity)]
pub fn memoize<'a, In, Out, F>(
    cache: &Cache<In::Call, Out>,
    mut input: In,
    // These values must come from outside so that they have a lifetime that
    // allows them to be attached to the `input`. On the call site, they are
    // simply initialized as `&mut Default::default()`.
    (storage, constraint): &'a mut (
        In::Storage<&'a Constraint<In::Call>>,
        Constraint<In::Call>,
    ),
    enabled: bool,
    func: F,
) -> Out
where
    In: Input<'a>,
    Out: Clone + 'static,
    F: FnOnce(In) -> Out,
{
    // Early bypass if memoization is disabled.
    if !enabled {
        let output = func(input);

        // Ensure that the last call was a miss during testing.
        #[cfg(feature = "testing")]
        crate::testing::register_miss();

        return output;
    }

    // Compute the hash of the input's key part.
    let key = {
        let mut state = SipHasher13::new();
        input.key(&mut state);
        state.finish128().as_u128()
    };

    // Check if there is a cached output.
    if let Some(entry) = cache.0.read().lookup(key, &input) {
        // Replay mutations.
        for call in &entry.mutable {
            input.call_mut(call);
        }

        #[cfg(feature = "testing")]
        crate::testing::register_hit();

        Parts::add(&entry.usage);
        return entry.output.clone();
    }

    // Attach the constraint.
    input.attach(storage, constraint);

    // Execute the function with the constraint attached and collect the cached
    // results that it uses.
    let parts = Parts::collect();
    let output = func(input);
    let usage = Arc::new(Usage { age: AtomicUsize::new(0), parts: parts.finish() });

    // Insert the result into the cache.
    match cache.0.write().insert(key, constraint, output.clone(), usage.clone()) {
        Ok(()) => Parts::add(&usage),
        Err(InsertError::AlreadyExists) => {
            // A concurrent call with the same arguments may have inserted
            // a value in the meantime. That's okay.
        }
        Err(InsertError::MissingCall) => {
            // A missing call indicates a bug from a comemo user. See the
            // documentation for `InsertError::MissingCall` for more details.
            #[cfg(debug_assertions)]
            panic!("comemo: memoized function is non-deterministic");
        }
    }

    #[cfg(feature = "testing")]
    crate::testing::register_miss();

    output
}

/// Evict the global cache.
///
/// This removes all memoized results from the cache whose age is larger than or
/// equal to `max_age`. The age of a result grows by one during each eviction
/// and is reset to zero when the result produces a cache hit. A cache hit also
/// resets the age of all results that the result was made from. Set `max_age`
/// to zero to completely clear the cache.
pub fn evict(max_age: usize) {
    for subevict in EVICTORS.read().iter() {
        subevict(max_age);
    }

    accelerate::evict();
}

/// Register an eviction function in the global list.
pub fn register_evictor(evict: fn(usize)) {
    EVICTORS.write().push(evict);
}

/// A cache for a single memoized function.
pub struct Cache<C, Out>(LazyLock<RwLock<CacheData<C, Out>>>);

impl<C: 'static, Out: 'static> Cache<C, Out> {
    /// Create an empty cache.
    ///
    /// It must take an initialization function because the `evict` fn
    /// pointer cannot be passed as an argument otherwise the function
    /// passed to `Lazy::new` is a closure and not a function pointer.
    pub const fn new(init: fn() -> RwLock<CacheData<C, Out>>) -> Self {
        Self(LazyLock::new(init))
    }

    /// Evict all entries whose age is larger than or equal to `max_age`.
    pub fn evict(&self, max_age: usize) {
        self.0.write().evict(max_age);
    }
}

/// The internal data for a cache.
pub struct CacheData<C, Out> {
    /// Maps from hashes to memoized results.
    tree: CallTree<C, CacheEntry<C, Out>>,
}

/// A memoized result.
struct CacheEntry<C, Out> {
    /// The memoized function's output.
    output: Out,
    /// Mutable tracked calls that must be replayed.
    mutable: Vec<C>,
    /// When the entry has last been used.
    usage: Arc<Usage>,
}

/// Tells when a memoized result has last been used.
struct Usage {
    /// How many evictions have passed since the last use.
    age: AtomicUsize,
    /// The memoized results that this result was made from.
    parts: Box<[Arc<Usage>]>,
}

impl Usage {
    /// Reset the age of the result and of its parts.
    ///
    /// Without this, a cache hit would let the parts expire because the
    /// memoized function does not ask for them again. If an input then changes,
    /// the function would have to compute all of its parts again and not just
    /// the parts that depend on the input.
    ///
    /// The parts are never older than the result. Thus, if the age is already
    /// zero, there is nothing to do for the parts.
    fn renew(&self) {
        if self.age.swap(0, Ordering::SeqCst) != 0 {
            for part in &self.parts {
                part.renew();
            }
        }
    }
}

thread_local! {
    /// The parts of the memoized function that currently runs on this thread.
    static PARTS: RefCell<Option<Vec<Arc<Usage>>>> = const { RefCell::new(None) };
}

/// Collects the parts of a result while its function runs.
struct Parts {
    /// The parts of the function that called this function.
    outer: Option<Vec<Arc<Usage>>>,
}

impl Parts {
    /// Start to collect the parts of a result.
    fn collect() -> Self {
        Self { outer: PARTS.replace(Some(Vec::new())) }
    }

    /// Add a part to the result whose function currently runs, if any.
    fn add(part: &Arc<Usage>) {
        PARTS.with_borrow_mut(|parts| {
            if let Some(parts) = parts {
                parts.push(part.clone());
            }
        });
    }

    /// Return the parts, each of them once.
    fn finish(self) -> Box<[Arc<Usage>]> {
        let mut parts = PARTS.take().unwrap_or_default();
        parts.sort_unstable_by_key(Arc::as_ptr);
        parts.dedup_by(|a, b| Arc::ptr_eq(a, b));
        parts.into()
    }
}

impl Drop for Parts {
    /// Continue with the parts of the outer function, also after a panic.
    fn drop(&mut self) {
        PARTS.set(self.outer.take());
    }
}

impl<C, Out: 'static> CacheData<C, Out> {
    /// Evict all entries whose age is larger than or equal to `max_age`.
    fn evict(&mut self, max_age: usize) {
        self.tree.retain(|entry| {
            let age = entry.usage.age.fetch_add(1, Ordering::SeqCst) + 1;
            age <= max_age
        });
    }

    /// Look for a matching entry in the cache.
    fn lookup<'a, In>(&self, key: u128, input: &In) -> Option<&CacheEntry<C, Out>>
    where
        C: Call,
        In: Input<'a, Call = C>,
    {
        self.tree
            .get(key, |c| input.call(c))
            .inspect(|entry| entry.usage.renew())
    }

    /// Insert an entry into the cache.
    fn insert(
        &mut self,
        key: u128,
        constraint: &Constraint<C>,
        output: Out,
        usage: Arc<Usage>,
    ) -> Result<(), InsertError>
    where
        C: Call,
    {
        let (immutable, mutable) = constraint.take();
        self.tree
            .insert(key, immutable, CacheEntry { output, mutable, usage })
    }
}

impl<C, Out> Default for CacheData<C, Out> {
    fn default() -> Self {
        Self { tree: CallTree::new() }
    }
}
