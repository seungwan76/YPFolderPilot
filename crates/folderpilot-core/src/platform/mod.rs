//! OS abstraction layer and security path boundaries.

pub mod fs_ops;
pub mod hash;
pub mod path_guard;
pub mod windows;

pub use fs_ops::{FileSystem, LocalFileSystem, OsEntryMetadata};
pub use hash::hash_file_blake3;
pub use path_guard::RootGuard;
