use std::fmt;
use std::sync::Arc;

/// Identity of one accessible object.
///
/// Some toolkits reuse object paths. The generation is advanced by the
/// provider when the object at a path is reported defunct or removed, so a
/// stale `NodeId` never compares equal to a new object that reuses the path.
/// A `NodeId` is a cheap value; holding one keeps nothing alive.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct NodeId {
    /// Unique bus name of the owning application connection.
    pub app: Arc<str>,
    /// Object path within the application.
    pub path: Arc<str>,
    pub generation: u32,
}

impl NodeId {
    pub fn new(app: impl Into<Arc<str>>, path: impl Into<Arc<str>>, generation: u32) -> Self {
        NodeId { app: app.into(), path: path.into(), generation }
    }
}

impl fmt::Debug for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tail = self.path.rsplit('/').next().unwrap_or("");
        write!(f, "{}#{}", self.app, tail)?;
        if self.generation != 0 {
            write!(f, "@{}", self.generation)?;
        }
        Ok(())
    }
}
