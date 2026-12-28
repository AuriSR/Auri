//! The machine the rules of a language run on: its memory, its objects, the language at work and what it reports.

use std::collections::HashMap;

use crate::mem::{Mem, Ref};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpKind {
    Landing,
    Outermost,
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jump {
    pub name: Ref,
    pub value: i32,
    pub kind: JumpKind,
}

pub type R<T> = Result<T, Jump>;

pub type HandleFn = fn(&mut Machine, &[i32]) -> R<i32>;

const HANDLE_BASE: i32 = 0x7800_0000;

const OBJECT_BASE: i32 = 0x7400_0000;

#[derive(Default)]
struct Objects {
    slots: Vec<Option<Box<dyn std::any::Any + Send>>>,
}

impl std::fmt::Debug for Objects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let live = self.slots.iter().filter(|slot| slot.is_some()).count();
        write!(f, "Objects({live} used of {})", self.slots.len())
    }
}

#[derive(Debug, Default)]
pub struct Machine {
    pub mem: Mem,
    pub lang: crate::lang::LangState,
    pub vm: crate::interp::VmState,
    pub g: crate::delta::Globals,
    pub host: crate::engine::Host,
    literals: HashMap<Vec<u8>, Ref>,
    handles: Vec<HandleFn>,
    objects: Objects,
    notes: Vec<String>,
    pub last_fault: Option<String>,
}

impl Machine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn lit(&mut self, text: &[u8]) -> Ref {
        if let Some(&at) = self.literals.get(text) {
            return at;
        }
        let at = self.mem.strdup(text);
        self.literals.insert(text.to_vec(), at);
        at
    }

    pub fn handle_of(&mut self, f: HandleFn) -> Ref {
        let wanted = f as usize;
        let index = match self.handles.iter().position(|&h| h as usize == wanted) {
            Some(index) => index,
            None => {
                self.handles.push(f);
                self.handles.len() - 1
            }
        };
        HANDLE_BASE + index as i32
    }

    pub fn call_handle(&mut self, handle: Ref, args: &[i32]) -> R<i32> {
        let index = handle.wrapping_sub(HANDLE_BASE);
        match usize::try_from(index).ok().and_then(|i| self.handles.get(i).copied()) {
            Some(f) => f(self, args),
            None => Err(self.fault(format!("not the handle of a function: {handle:#x}"))),
        }
    }

    pub fn obj_put<T: std::any::Any + Send>(&mut self, object: T) -> Ref {
        let boxed: Box<dyn std::any::Any + Send> = Box::new(object);
        let index = match self.objects.slots.iter().position(Option::is_none) {
            Some(index) => {
                self.objects.slots[index] = Some(boxed);
                index
            }
            None => {
                self.objects.slots.push(Some(boxed));
                self.objects.slots.len() - 1
            }
        };
        OBJECT_BASE + index as i32
    }

    /// ```ignore
    /// let mut k: Box<KlattState> = m.obj_take(handle)?;
    /// // ... k and m are used together ...
    /// m.obj_restore(handle, k)?;
    /// ```
    pub fn obj_take<T: std::any::Any + Send>(&mut self, handle: Ref) -> R<Box<T>> {
        let index = usize::try_from(handle.wrapping_sub(OBJECT_BASE)).ok();
        let taken = index.and_then(|i| self.objects.slots.get_mut(i)).and_then(Option::take);
        match taken.map(|object| object.downcast::<T>()) {
            Some(Ok(object)) => Ok(object),
            Some(Err(other)) => {
                if let Some(slot) = index.and_then(|i| self.objects.slots.get_mut(i)) {
                    *slot = Some(other);
                }
                Err(self.fault(format!("the handle of an object of another kind: {handle:#x}")))
            }
            None => Err(self.fault(format!("not the handle of an object, or of none: {handle:#x}"))),
        }
    }

    pub fn obj_restore<T: std::any::Any + Send>(&mut self, handle: Ref, object: Box<T>) -> R<()> {
        let index = usize::try_from(handle.wrapping_sub(OBJECT_BASE)).ok();
        match index.and_then(|i| self.objects.slots.get_mut(i)) {
            Some(slot) if slot.is_none() => {
                *slot = Some(object);
                Ok(())
            }
            _ => Err(self.fault(format!("the place of an object is taken, or there is none: {handle:#x}"))),
        }
    }

    pub fn obj_free(&mut self, handle: Ref) {
        if let Some(slot) = usize::try_from(handle.wrapping_sub(OBJECT_BASE)).ok().and_then(|i| self.objects.slots.get_mut(i)) {
            *slot = None;
        }
    }

    pub fn note(&mut self, text: impl Into<String>) {
        if self.notes.len() >= 64 {
            self.notes.remove(0);
        }
        self.notes.push(text.into());
    }

    pub fn fault(&mut self, what: impl Into<String>) -> Jump {
        let what = what.into();
        self.note(format!("fault: {what}"));
        self.last_fault = Some(what);
        Jump { name: 0, value: 0, kind: JumpKind::Fault }
    }
}
