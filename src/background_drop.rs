//! The `BackgroundDrop` wrapper.

use std::borrow::{Borrow, BorrowMut};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};

#[cfg(feature = "serde")]
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::drop_thread;

/// A value that drops on another thread.
///
/// `BackgroundDrop<T>` holds a `T` and gives access to it through `Deref`
/// and `DerefMut`. When the `BackgroundDrop` drops, it puts the value in a
/// `Box`, sends the box to the drop thread, and returns. The drop thread
/// drops the value a moment later.
///
/// The memory layout of `BackgroundDrop<T>` is the same as the layout of `T`.
///
/// # Examples
///
/// Wrap the field whose drop is slow. The other code does not change.
///
/// ```rust
/// use charon::BackgroundDrop;
///
/// // A ship log with many entries. Its drop frees each entry.
/// struct Ship {
///     name: String,
///     log: BackgroundDrop<Vec<String>>,
/// }
///
/// let mut ship = Ship {
///     name: "Argo".to_owned(),
///     log: BackgroundDrop::default(),
/// };
/// for day in 0..10_000 {
///     ship.log.push(format!("Day {day}: the sea is calm."));
/// }
/// assert_eq!(ship.log.len(), 10_000);
///
/// // Returns at once. The log drops on the drop thread.
/// drop(ship);
/// ```
///
/// To move one drop only to the drop thread, wrap the value at that point:
///
/// ```rust
/// use std::collections::HashMap;
/// use std::mem;
///
/// use charon::BackgroundDrop;
///
/// let mut cache: HashMap<u64, String> =
///     (0..10_000).map(|key| (key, key.to_string())).collect();
///
/// // Replace the cache, and drop the old one on the drop thread.
/// let old = mem::take(&mut cache);
/// drop(BackgroundDrop::new(old));
/// ```
///
/// The value must be `Send` and `'static`, because another thread drops
/// it:
///
/// ```compile_fail
/// use std::rc::Rc;
///
/// // `Rc` is not `Send`.
/// let shared = charon::BackgroundDrop::new(Rc::new(5));
/// ```
///
/// # Shared values
///
/// Put the `BackgroundDrop` inside the `Arc`, as in
/// `Arc<BackgroundDrop<T>>`. Then the value goes to the drop thread when
/// the last `Arc` drops. A `BackgroundDrop<Arc<T>>` sends each `Arc` that
/// drops to the drop thread. Most of these drops only decrease the count,
/// so most of these sends are waste.
///
/// # Cost
///
/// A drop of a `BackgroundDrop` allocates the box and sends it through a
/// bounded channel. When the drop thread sleeps, the send also wakes it,
/// and most of the cost is that wake: about 1 µs at the median and 4 µs
/// at the 90th percentile. The crate documentation gives the
/// measurements.
#[repr(transparent)]
pub struct BackgroundDrop<T: Send + 'static> {
    value: ManuallyDrop<T>,
}

impl<T: Send + 'static> BackgroundDrop<T> {
    /// Wraps `value`, so that it drops on another thread.
    pub const fn new(value: T) -> Self {
        Self {
            value: ManuallyDrop::new(value),
        }
    }

    /// Unwraps the value, so that it drops in place again.
    ///
    /// The value does not go to the drop thread. It drops where its new
    /// owner drops it.
    ///
    /// This is an associated function, not a method, so that it does not
    /// hide a method of `T` with the same name. Call it as
    /// `BackgroundDrop::into_inner(wrapped)`.
    ///
    /// # Examples
    ///
    /// ```rust
    /// use charon::BackgroundDrop;
    ///
    /// let crew = BackgroundDrop::new(vec!["Jason", "Orpheus"]);
    /// let crew: Vec<&str> = BackgroundDrop::into_inner(crew);
    /// assert_eq!(crew, ["Jason", "Orpheus"]);
    /// ```
    pub fn into_inner(this: Self) -> T {
        let mut this = ManuallyDrop::new(this);
        // SAFETY: `this` does not drop, so nothing reads `value` after this.
        unsafe { ManuallyDrop::take(&mut this.value) }
    }
}

impl<T: Send + 'static> Drop for BackgroundDrop<T> {
    fn drop(&mut self) {
        // SAFETY: `drop` runs one time, and nothing reads `value` after it.
        let value = unsafe { ManuallyDrop::take(&mut self.value) };
        drop_thread::send(value);
    }
}

impl<T: Send + 'static> Deref for BackgroundDrop<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: Send + 'static> DerefMut for BackgroundDrop<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

impl<T: Send + 'static> AsRef<T> for BackgroundDrop<T> {
    fn as_ref(&self) -> &T {
        self
    }
}

impl<T: Send + 'static> AsMut<T> for BackgroundDrop<T> {
    fn as_mut(&mut self) -> &mut T {
        self
    }
}

impl<T: Send + 'static> Borrow<T> for BackgroundDrop<T> {
    fn borrow(&self) -> &T {
        self
    }
}

impl<T: Send + 'static> BorrowMut<T> for BackgroundDrop<T> {
    fn borrow_mut(&mut self) -> &mut T {
        self
    }
}

impl<T: Send + 'static> From<T> for BackgroundDrop<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T: Send + 'static + Default> Default for BackgroundDrop<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

/// Clones the value into a new `BackgroundDrop`.
///
/// `clone_from` is not forwarded to `T`. A forwarded `clone_from` can drop
/// parts of the old value in place (for example, the extra items of a
/// `Vec`). The default replaces the whole value, and the old value goes to
/// the drop thread.
impl<T: Send + 'static + Clone> Clone for BackgroundDrop<T> {
    fn clone(&self) -> Self {
        Self::new(T::clone(self))
    }
}

impl<T: Send + 'static + fmt::Debug> fmt::Debug for BackgroundDrop<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        T::fmt(self, formatter)
    }
}

impl<T: Send + 'static + fmt::Display> fmt::Display for BackgroundDrop<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        T::fmt(self, formatter)
    }
}

impl<T: Send + 'static + PartialEq> PartialEq for BackgroundDrop<T> {
    fn eq(&self, other: &Self) -> bool {
        T::eq(self, other)
    }
}

impl<T: Send + 'static + Eq> Eq for BackgroundDrop<T> {}

impl<T: Send + 'static + PartialOrd> PartialOrd for BackgroundDrop<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        T::partial_cmp(self, other)
    }
}

impl<T: Send + 'static + Ord> Ord for BackgroundDrop<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        T::cmp(self, other)
    }
}

impl<T: Send + 'static + Hash> Hash for BackgroundDrop<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        T::hash(self, state);
    }
}

#[cfg(feature = "serde")]
impl<T: Send + 'static + Serialize> Serialize for BackgroundDrop<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        T::serialize(self, serializer)
    }
}

#[cfg(feature = "serde")]
impl<'de, T: Send + 'static + Deserialize<'de>> Deserialize<'de> for BackgroundDrop<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Self::new)
    }
}
