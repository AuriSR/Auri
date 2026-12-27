//! Looking for an object inside a window: the one that has the focus, or
//! the first on screen with a role. Asked of the application in one
//! question where it can answer one, else by a bounded walk.

use super::office;
use super::*;
use std::sync::atomic::{AtomicBool, Ordering};

impl AtspiProvider {
    /// The first object inside `root`, breadth first, that has focus
    /// (`role` is `None`) or that has `role` and is on screen.
    pub(super) async fn search(&self, root: &NodeId, role: Option<Role>) -> AxResult<Option<NodeId>> {
        match self.search_by_matching(root, role, false).await {
            Ok(Some(found)) => return Ok(Some(found)),
            Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
            _ => {}
        }
        let cut_short = AtomicBool::new(false);
        match self.walk_within(root, role, &cut_short).await {
            // A window of more objects than the walk looks at (an IDE's, with its tool bars and views) may
            // hold the focus past them: the application is asked for it then, as the last thing tried. Only
            // a GTK 3 program is (a browser asked so names a page too early), only where the walk stopped at
            // its bound, and for less time than makes a program one that does not respond: no answer in time
            // is no focus found, as it was without the question.
            Ok(None) if role.is_none() && cut_short.load(Ordering::Relaxed) && self.ensure_application(&root.app).await.toolkit == Toolkit::Gtk3 => {
                let asked = tokio::time::timeout(self.caller.timeout.mul_f32(0.75), self.search_by_matching(root, None, true)).await;
                Ok(asked.ok().and_then(Result::ok).flatten())
            }
            found => found,
        }
    }

    /// The same for a role, asked of the application in one question
    /// instead of a walk of hundreds. Only an answer that
    /// leaves no doubt is taken: one object, which says itself that it has
    /// the role and is on screen. More than one, none, or an application
    /// that cannot answer such a question (GTK 4): the walk decides, as it
    /// always did.
    ///
    /// Not for the focus. Asked that way, Chromium names the focused page
    /// before it has given the page its name, which the walk never reached:
    /// the page was said early, without its name, and then a second time.
    ///
    /// `walked`: the walk found no focus, and the question is asked for it after all.
    async fn search_by_matching(&self, root: &NodeId, role: Option<Role>, walked: bool) -> AxResult<Option<NodeId>> {
        // LibreOffice: asked of a window with a spreadsheet in it, the
        // question goes through the sheet's million rows (Orca asks it no
        // such question there either). The walk passes the sheet over.
        if role.is_none() && !walked {
            return Ok(None);
        }
        let info = self.ensure_application(&root.app).await;
        if info.toolkit == Toolkit::Gtk4 || info.libreoffice {
            return Ok(None);
        }
        let (roles, states): (Vec<u32>, Vec<u32>) = match role {
            None => (Vec::new(), vec![State::Focused as u32, State::Showing as u32]),
            // Every platform role that is this role to Auri.
            Some(role) => ((0..128).filter(|raw| Role::from_atspi(*raw, false) == role).collect(), vec![State::Showing as u32]),
        };
        if role.is_some() && roles.is_empty() {
            return Ok(None);
        }
        let found = self.matching(root, &roles, &states, 2).await?;
        let [only] = found.as_slice() else { return Ok(None) };
        let (states, raw_role) =
            tokio::join!(self.live_states(only), self.caller.call::<_, u32>(&only.app, &only.path, IFACE_ACCESSIBLE, "GetRole", &()));
        let states = states?;
        let confirmed = match role {
            None => states.contains(State::Focused) && states.contains(State::Showing),
            Some(role) => states.contains(State::Showing) && raw_role.is_ok_and(|r| Role::from_atspi(r, false) == role),
        };
        Ok(confirmed.then(|| only.clone()))
    }

    /// The search by walking the window.
    pub(super) async fn walk_for(&self, root: &NodeId, role: Option<Role>) -> AxResult<Option<NodeId>> {
        self.walk_within(root, role, &AtomicBool::new(false)).await
    }

    /// The walk; `cut_short` is set when it ended at its bound on objects with more of them to look at.
    async fn walk_within(&self, root: &NodeId, role: Option<Role>, cut_short: &AtomicBool) -> AxResult<Option<NodeId>> {
        // Every call has its deadline, but a walk is hundreds of calls: an
        // application that answers each one slowly, in time, would hold the
        // caller for minutes. The walk as a whole is bounded too, and gives up
        // as "nothing found" when its time is over.
        // LibreOffice marks its documents as making their children when asked
        // (they do, for what is on screen): they are looked into, and a sheet
        // with its million cells is passed over by the bound on children.
        let libreoffice = self.known_libreoffice(&root.app);
        let walk = async {
            let mut queue: VecDeque<NodeId> = VecDeque::from([root.clone()]);
            // LibreOffice's tool bars, looked into only once the rest was.
            let mut later: VecDeque<NodeId> = VecDeque::new();
            let mut at_last = false;
            let mut visited = 0usize;
            while (!queue.is_empty() || !later.is_empty()) && visited < self.max_walk {
                if queue.is_empty() {
                    queue = std::mem::take(&mut later);
                    at_last = true;
                }
                // A few objects at a time: fewer round trips one after the
                // other, without piling more calls on the application than it
                // can answer within one deadline.
                let take = WALK_BATCH.min(queue.len()).min(self.max_walk - visited);
                let batch: Vec<NodeId> = queue.drain(..take).collect();
                let answers = join_all(batch.iter().map(|n| async move {
                    let raw_role = async {
                        if role.is_some() || libreoffice {
                            self.caller.call::<_, u32>(&n.app, &n.path, IFACE_ACCESSIBLE, "GetRole", &()).await.ok()
                        } else {
                            None
                        }
                    };
                    tokio::join!(self.live_states(n), raw_role)
                }))
                .await;
                // What is looked into, once what each object is is known: never
                // what is not on screen, and never a container that makes its
                // children when they are asked for (such a list can freeze for
                // seconds when it is asked for all of them).
                let mut into = Vec::new();
                for (n, (states, raw_role)) in batch.into_iter().zip(answers) {
                    visited += 1;
                    match states {
                        Ok(s) if role.is_none() && s.contains(State::Focused) => return Ok(Some(n)),
                        Ok(s) if role.is_some() && s.contains(State::Showing) && raw_role.map(|r| Role::from_atspi(r, false)) == role => {
                            return Ok(Some(n))
                        }
                        Err(AxError::Unresponsive) => return Err(AxError::Unresponsive),
                        Ok(s) if visited > 1 && !s.contains(State::Showing) => continue,
                        // Of LibreOffice's, a document is looked into: it makes only the
                        // children on screen, and a sheet is passed over by the bound on children.
                        Ok(s)
                            if s.contains(State::ManagesDescendants) && !(libreoffice && raw_role.is_some_and(|r| office::kind_of(r).is_some())) =>
                        {
                            continue
                        }
                        // LibreOffice's menus and status bar hold hundreds of objects, and the
                        // focus is not there when it is looked for; its tool bars may hold it
                        // (its Find bar, the Name Box) and come after the rest.
                        Ok(_) if libreoffice && matches!(role, None | Some(Role::Document)) && raw_role.is_some_and(office::passed_over) => continue,
                        Ok(_) if libreoffice && role == Some(Role::Document) && raw_role.is_some_and(office::looked_at_last) => continue,
                        Ok(_) if libreoffice && role.is_none() && !at_last && raw_role.is_some_and(office::looked_at_last) => later.push_back(n),
                        _ => into.push(n),
                    }
                }
                for children in join_all(into.iter().map(|n| self.children(n))).await.into_iter().flatten() {
                    let room = (self.max_walk * 4).saturating_sub(queue.len());
                    queue.extend(children.into_iter().take(room));
                }
            }
            if visited >= self.max_walk && (!queue.is_empty() || !later.is_empty()) {
                cut_short.store(true, Ordering::Relaxed);
            }
            Ok(None)
        };
        match tokio::time::timeout(self.caller.timeout * WALK_DEADLINES, walk).await {
            Ok(found) => found,
            Err(_) => {
                tracing::debug!("a search of the window took too long and was given up");
                Ok(None)
            }
        }
    }
}
