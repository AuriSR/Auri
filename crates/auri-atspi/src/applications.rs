//! The applications on the accessibility bus as a whole: their names on
//! the bus, their processes, the toolkits they say they are built with.
//! For the parts of Auri that read a program another way and must know
//! which application of the bus is the same program.

use super::*;

impl AtspiProvider {
    /// The names on the bus of the applications the registry lists.
    pub async fn application_buses(&self) -> Vec<String> {
        let apps: Vec<ObjRef> = self.caller.call(REGISTRY_BUS, ROOT_PATH, IFACE_ACCESSIBLE, "GetChildren", &()).await.unwrap_or_default();
        apps.iter().map(|a| a.0.to_string()).collect()
    }

    /// The process of the application `bus` and the name of the toolkit it says it is built with, asked of it
    /// (the process once). For telling an application that is also read another way.
    pub async fn process_and_toolkit(&self, bus: &str) -> (Option<u32>, String) {
        let c = &self.caller;
        let (pid, toolkit) = tokio::join!(c.process(bus), c.property(bus, ROOT_PATH, IFACE_APPLICATION, "ToolkitName"));
        (pid, toolkit.ok().and_then(|v| String::try_from(v).ok()).unwrap_or_default())
    }

    /// The process of the application `bus`, asked of the bus once.
    pub async fn process_of_application(&self, bus: &str) -> Option<u32> {
        self.caller.process(bus).await
    }

    /// Process identifiers of the applications on the accessibility bus:
    /// those the registry lists, and those only connected to it yet (GTK 4
    /// registers its application a moment after its first window shows).
    pub async fn application_pids(&self) -> Vec<u32> {
        const BUS: &str = "org.freedesktop.DBus";
        let c = &self.caller;
        let apps: Vec<ObjRef> = c.call(REGISTRY_BUS, ROOT_PATH, IFACE_ACCESSIBLE, "GetChildren", &()).await.unwrap_or_default();
        let connected: Vec<String> = c.call(BUS, "/org/freedesktop/DBus", BUS, "ListNames", &()).await.unwrap_or_default();
        let mut names: Vec<String> = apps.iter().map(|a| a.0.to_string()).chain(connected.into_iter().filter(|n| n.starts_with(':'))).collect();
        names.sort_unstable();
        names.dedup();
        let pids = names.iter().map(|name| async move {
            c.call::<_, u32>(BUS, "/org/freedesktop/DBus", BUS, "GetConnectionUnixProcessID", &(name.as_str(),)).await.ok()
        });
        let mut pids: Vec<u32> = join_all(pids).await.into_iter().flatten().collect();
        pids.sort_unstable();
        pids.dedup();
        pids
    }

    /// True for a document whose content is one application, directly or in containers that hold
    /// nothing else. All of the look under one deadline: a document is read at every change of
    /// focus inside it.
    pub(super) async fn holds_one_application(&self, document: &NodeId) -> bool {
        let c = &self.caller;
        let look = async {
            let mut at = document.clone();
            for _ in 0..4 {
                let Ok(child) = c.call::<_, ObjRef>(&at.app, &at.path, IFACE_ACCESSIBLE, "GetChildAtIndex", &(0i32,)).await else { return false };
                let Some(child) = self.node_of(&child) else { return false };
                let (child_role, grandchildren) = tokio::join!(
                    c.call::<_, u32>(&child.app, &child.path, IFACE_ACCESSIBLE, "GetRole", &()),
                    c.property(&child.app, &child.path, IFACE_ACCESSIBLE, "ChildCount"),
                );
                if child_role.is_ok_and(|r| Role::from_atspi(r, false).is_embedded_application()) {
                    return true;
                }
                if grandchildren.ok().and_then(|v| i32::try_from(v).ok()) != Some(1) {
                    return false;
                }
                at = child;
            }
            false
        };
        tokio::time::timeout(c.timeout, look).await.unwrap_or(false)
    }
}
