//! Memory that is wiped as it is let go.
//!
//! A secret passes through more buffers than the ones that hold it: a string
//! that outgrew its first allocation, the row SQLite handed over, the page it
//! was read from. Wiping the types a secret is kept in leaves all of those
//! behind, and a program that goes on running - the desktop app after it has
//! locked, `sefy edit` while an editor is open - leaves them for hours.
//!
//! So nothing tries to name them. [`Wiping`] is an allocator that overwrites
//! every block before giving it back, and SQLite, which allocates for itself,
//! is told to do the same before the first database is opened. What is left is
//! what no allocator sees: a value on a stack, until something writes over it.

// The one module of this crate that may: an allocator is `unsafe` to be, and
// SQLite's is set through its C interface.
#![allow(unsafe_code)]

use rusqlite::ffi;
use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::{c_int, c_void};
use std::sync::OnceLock;

/// An allocator that overwrites a block before giving it back.
///
/// A program that opens vaults makes it its own:
///
/// ```
/// #[global_allocator]
/// static ALLOCATOR: sefy_core::memory::Wiping = sefy_core::memory::Wiping::new();
/// ```
pub struct Wiping<A = System>(A);

impl Wiping {
    /// The system's allocator, wiping.
    pub const fn new() -> Self {
        Self(System)
    }
}

impl Default for Wiping {
    fn default() -> Self {
        Self::new()
    }
}

// SAFETY: every block comes from the allocator inside and goes back to it with
// the layout it was asked for. In between it is only written to, whole, by the
// one place that has just been handed it to give back.
unsafe impl<A: GlobalAlloc> GlobalAlloc for Wiping<A> {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { self.0.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        unsafe { self.0.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        unsafe {
            wipe(block, layout.size());
            self.0.dealloc(block, layout);
        }
    }

    // `realloc` is the trait's own on purpose: it takes a new block, copies and
    // gives the old one back through `dealloc`. The system's would move the
    // bytes and leave the old block as it was.
}

/// Overwrites `len` bytes at `block` in a way the compiler keeps, though
/// nothing reads them again.
///
/// # Safety
///
/// `block` is `len` bytes nothing else is using.
unsafe fn wipe(block: *mut u8, len: usize) {
    zeroize::zeroize_bytes(unsafe { std::slice::from_raw_parts_mut(block, len) });
}

/// SQLite's own allocator, wiping: what stood in place of [`free`] and
/// [`realloc`], which pass their calls on to it.
struct Sqlite {
    malloc: unsafe extern "C" fn(c_int) -> *mut c_void,
    free: unsafe extern "C" fn(*mut c_void),
    size: unsafe extern "C" fn(*mut c_void) -> c_int,
}

impl Sqlite {
    /// Gives a block back, overwritten.
    ///
    /// # Safety
    ///
    /// `block` came from this allocator and is not used again.
    unsafe fn give_back(&self, block: *mut c_void) {
        unsafe {
            wipe(block.cast(), usize::try_from((self.size)(block)).unwrap_or(0));
            (self.free)(block);
        }
    }

    /// Makes a block hold `size` bytes. One that has to move leaves nothing
    /// where it was; when there is nowhere to move it, it stays and the answer
    /// is null.
    ///
    /// # Safety
    ///
    /// `block` came from this allocator, and is not used again unless it is
    /// what this returns or the answer is null.
    unsafe fn grow(&self, block: *mut c_void, size: c_int) -> *mut c_void {
        unsafe {
            let held = (self.size)(block);
            if size <= held {
                return block;
            }
            let moved = (self.malloc)(size);
            if !moved.is_null() {
                std::ptr::copy_nonoverlapping(block.cast::<u8>(), moved.cast(), usize::try_from(held).unwrap_or(0));
                self.give_back(block);
            }
            moved
        }
    }
}

static SQLITE: OnceLock<Option<Sqlite>> = OnceLock::new();

/// Makes SQLite wipe what it frees: the pages of a database, the rows read out
/// of it, a database serialized to be sealed.
///
/// SQLite takes an allocator only before it is first used, so this comes before
/// every connection this crate opens. In a program that had used SQLite already,
/// it changes nothing and says so.
pub(crate) fn wipe_what_sqlite_frees() -> bool {
    SQLITE.get_or_init(take_over).is_some()
}

fn take_over() -> Option<Sqlite> {
    let mut methods = ffi::sqlite3_mem_methods {
        xMalloc: None,
        xFree: None,
        xRealloc: None,
        xSize: None,
        xRoundup: None,
        xInit: None,
        xShutdown: None,
        pAppData: std::ptr::null_mut(),
    };
    // SAFETY: `SQLITE_CONFIG_GETMALLOC` fills in the structure it is given, and
    // `SQLITE_CONFIG_MALLOC` copies it. Both refuse once SQLite is running. Two
    // threads configuring it at once is what SQLite forbids, and the lock this
    // runs under is what keeps to that.
    unsafe {
        if ffi::sqlite3_config(ffi::SQLITE_CONFIG_GETMALLOC, &raw mut methods) != ffi::SQLITE_OK {
            return None;
        }
        let own = Sqlite { malloc: methods.xMalloc?, free: methods.xFree?, size: methods.xSize? };
        methods.xFree = Some(free);
        methods.xRealloc = Some(realloc);
        (ffi::sqlite3_config(ffi::SQLITE_CONFIG_MALLOC, &raw const methods) == ffi::SQLITE_OK).then_some(own)
    }
}

fn sqlite() -> &'static Sqlite {
    // Blocks when SQLite was asked to use these and this is not done recording
    // what stood there before, which is a moment.
    SQLITE.wait().as_ref().expect("SQLite calls these only once it has taken them")
}

/// SQLite's `xFree`. It is never called with a null pointer.
unsafe extern "C" fn free(block: *mut c_void) {
    unsafe { sqlite().give_back(block) }
}

/// SQLite's `xRealloc`, for a block that is there and a size above zero.
unsafe extern "C" fn realloc(block: *mut c_void, size: c_int) -> *mut c_void {
    unsafe { sqlite().grow(block, size) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Gives blocks out, and looks at what is in them when they come back.
    struct Watching {
        returned: AtomicUsize,
        dirty: AtomicUsize,
    }

    unsafe impl GlobalAlloc for Watching {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            unsafe { System.alloc(layout) }
        }

        unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
            let left = unsafe { std::slice::from_raw_parts(block, layout.size()) };
            self.returned.fetch_add(1, Ordering::Relaxed);
            if left.iter().any(|byte| *byte != 0) {
                self.dirty.fetch_add(1, Ordering::Relaxed);
            }
            unsafe { System.dealloc(block, layout) }
        }
    }

    #[test]
    fn a_block_is_empty_when_it_is_given_back() {
        let allocator = Wiping(Watching { returned: AtomicUsize::new(0), dirty: AtomicUsize::new(0) });
        // Odd sizes: a wipe by words must not stop short of the last bytes.
        for size in [1, 7, 64, 4097] {
            let layout = Layout::from_size_align(size, 8).unwrap();
            unsafe {
                let block = allocator.alloc(layout);
                block.write_bytes(0xA5, size);
                // Outgrown, the first block goes back as well.
                let grown = allocator.realloc(block, layout, size * 2);
                let layout = Layout::from_size_align(size * 2, 8).unwrap();
                assert!(std::slice::from_raw_parts(grown, size).iter().all(|byte| *byte == 0xA5));
                grown.write_bytes(0x5A, size * 2);
                allocator.dealloc(grown, layout);
            }
        }
        assert_eq!(allocator.0.returned.load(Ordering::Relaxed), 8);
        assert_eq!(allocator.0.dirty.load(Ordering::Relaxed), 0);
    }

    /// Blocks that say how long they are in front, as SQLite's do, and are
    /// looked at when they come back.
    mod plain {
        use super::*;

        pub static CLEAN: AtomicUsize = AtomicUsize::new(0);
        pub static DIRTY: AtomicUsize = AtomicUsize::new(0);

        fn layout(size: usize) -> Layout {
            Layout::from_size_align(size + 8, 8).unwrap()
        }

        pub unsafe extern "C" fn malloc(size: c_int) -> *mut c_void {
            let size = usize::try_from(size).unwrap();
            unsafe {
                let start = System.alloc(layout(size));
                start.cast::<usize>().write(size);
                start.add(8).cast()
            }
        }

        pub unsafe extern "C" fn size(block: *mut c_void) -> c_int {
            c_int::try_from(unsafe { block.cast::<u8>().sub(8).cast::<usize>().read() }).unwrap()
        }

        pub unsafe extern "C" fn free(block: *mut c_void) {
            unsafe {
                let held = usize::try_from(size(block)).unwrap();
                let left = std::slice::from_raw_parts(block.cast::<u8>(), held);
                let seen = if left.iter().all(|byte| *byte == 0) { &CLEAN } else { &DIRTY };
                seen.fetch_add(1, Ordering::Relaxed);
                System.dealloc(block.cast::<u8>().sub(8), layout(held));
            }
        }
    }

    #[test]
    fn a_block_sqlite_has_outgrown_is_empty_when_it_is_given_back() {
        let sqlite = Sqlite { malloc: plain::malloc, free: plain::free, size: plain::size };
        unsafe {
            let block = (sqlite.malloc)(100);
            block.cast::<u8>().write_bytes(0xA5, 100);
            assert_eq!(sqlite.grow(block, 60), block, "a block that is large enough stays");

            let moved = sqlite.grow(block, 300);
            assert_ne!(moved, block);
            assert!(std::slice::from_raw_parts(moved.cast::<u8>(), 100).iter().all(|byte| *byte == 0xA5));
            moved.cast::<u8>().write_bytes(0x5A, 300);
            sqlite.give_back(moved);
        }
        assert_eq!((plain::CLEAN.load(Ordering::Relaxed), plain::DIRTY.load(Ordering::Relaxed)), (2, 0));
    }

    #[test]
    fn sqlite_takes_the_allocator_before_its_first_database() {
        // Whatever test of this crate comes first, it opens its database
        // through `db`, which asks for this; so the answer is the same always.
        assert!(wipe_what_sqlite_frees());
    }
}
