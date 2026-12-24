//! What a read of a machine's saved list can say, by when it was asked. A
//! busy daemon answers late, with what was so as it was asked: such a list
//! says nothing of a session the jobs named since, nor of a change the user
//! made since. [`Reads`] numbers each machine's reads in order, and dates
//! both by them.

use std::{collections::HashMap, sync::Arc};

use crate::{MachineId, SessionKey, SessionMark};

use super::SavedSession;

/// A machine's reads, numbered from 1. One is under way at a time.
#[derive(Clone, Copy, Debug, Default)]
struct Read {
    /// The last one asked.
    asked: u64,
    /// The last one answered, with a list or a refusal.
    answered: u64,
}

/// The last read asked as a session's jobs, or its open view, first and
/// last named it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Named {
    first: u64,
    last: u64,
}

/// Something the user changed of a session, as the sidebar shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Its mark: pinned, settled, snoozed or none of them.
    Mark,
    /// Its title.
    Title,
}

/// What the daemon made of a [`Change`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It saved it.
    Saved,
    /// It refused it, or never answered.
    Refused,
}

impl Outcome {
    /// What `answer`, the daemon's to the save, comes to.
    pub fn of<T, E>(answer: &Result<T, E>) -> Self {
        match answer {
            Ok(_) => Self::Saved,
            Err(_) => Self::Refused,
        }
    }
}

/// A change to lay over each list asked before its daemon had it.
#[derive(Debug)]
struct Laid<T> {
    value: T,
    /// How many of its saves the daemon hasn't answered.
    saving: usize,
    /// The last read asked as the daemon answered the last of them.
    saved: Option<u64>,
}

impl<T> Laid<T> {
    /// Whether read `read` may lack it.
    fn is_over(&self, read: u64) -> bool {
        self.saving > 0 || self.saved.is_some_and(|saved| read <= saved)
    }
}

/// See the module's docs.
#[derive(Debug, Default)]
pub(super) struct Reads {
    machines: HashMap<MachineId, Read>,
    named: HashMap<SessionKey, Named>,
    marks: HashMap<SessionKey, Laid<SessionMark>>,
    titles: HashMap<SessionKey, Laid<Arc<str>>>,
    /// Deleted sessions, by the last read asked before.
    deleted: HashMap<SessionKey, u64>,
}

impl Reads {
    fn of(&self, machine: &MachineId) -> Read {
        self.machines.get(machine).copied().unwrap_or_default()
    }

    /// A list of `machine`'s is asked for now.
    pub(super) fn ask(&mut self, machine: &MachineId) {
        self.machines.entry(machine.clone()).or_default().asked += 1;
    }

    /// The daemon answered the read under way. With none, the answer counts
    /// as asked for just now.
    pub(super) fn answer(&mut self, machine: &MachineId) {
        let read = self.machines.entry(machine.clone()).or_default();
        if read.asked == read.answered {
            read.asked += 1;
        }
        read.answered = read.asked;
    }

    /// Session `id` is at work now, or was until now, as something besides a
    /// list says.
    pub(super) fn name(&mut self, id: &SessionKey) {
        let last = self.of(&id.machine).asked;
        self.name_at_rest(id).last = last;
    }

    /// Something besides a list says that session `id` is there, at rest: a
    /// job, which outlasts its session. So this makes no list out of date.
    pub(super) fn name_at_rest(&mut self, id: &SessionKey) -> &mut Named {
        let asked = self.of(&id.machine).asked;
        self.named.entry(id.clone()).or_insert(Named {
            first: asked,
            last: asked,
        })
    }

    /// Whether a list asked after session `id` was first known has been
    /// answered: what that lacks of it, no list has.
    pub(super) fn has_heard_of(&self, id: &SessionKey) -> bool {
        let answered = self.of(&id.machine).answered;
        self.named
            .get(id)
            .is_none_or(|named| answered > named.first)
    }

    /// Whether a list asked after session `id` was last known at work has
    /// been answered.
    pub(super) fn is_up_to_date_on(&self, id: &SessionKey) -> bool {
        let answered = self.of(&id.machine).answered;
        self.named.get(id).is_none_or(|named| answered > named.last)
    }

    /// The user gave session `id` `mark`, which goes to its daemon now.
    pub(super) fn save_mark(&mut self, id: &SessionKey, mark: SessionMark) {
        save(&mut self.marks, id, mark);
    }

    /// The user gave session `id` `title`, which goes to its daemon now.
    pub(super) fn save_title(&mut self, id: &SessionKey, title: Arc<str>) {
        save(&mut self.titles, id, title);
    }

    /// The daemon answered a save of session `id`'s `change`.
    pub(super) fn saved(&mut self, id: &SessionKey, change: Change, outcome: Outcome) {
        let asked = self.of(&id.machine).asked;
        match change {
            Change::Mark => answered(&mut self.marks, id, outcome, asked),
            Change::Title => answered(&mut self.titles, id, outcome, asked),
        }
    }

    /// Forgets when `machine`'s sessions that `gone` picks were known.
    pub(super) fn forget_names(&mut self, machine: &MachineId, gone: impl Fn(&SessionKey) -> bool) {
        self.named
            .retain(|id, _| id.machine != *machine || !gone(id));
    }

    /// Session `id` is deleted. Its job may still name it, which makes it
    /// no session a list has yet to tell of.
    pub(super) fn delete(&mut self, id: &SessionKey) {
        let last = self.of(&id.machine).asked;
        self.named.insert(id.clone(), Named { first: 0, last });
        self.marks.remove(id);
        self.titles.remove(id);
        self.deleted.insert(id.clone(), self.of(&id.machine).asked);
    }

    /// Lays what the user changed over `saved`, the list of `machine`'s last
    /// answered read, where that read may have come before the change, and
    /// forgets each change it came after.
    pub(super) fn lay_over(&mut self, machine: &MachineId, saved: &mut Vec<SavedSession>) {
        let read = self.of(machine).answered;
        let other = |id: &SessionKey| id.machine != *machine;
        self.marks
            .retain(|id, laid| other(id) || laid.is_over(read));
        self.titles
            .retain(|id, laid| other(id) || laid.is_over(read));
        self.deleted.retain(|id, asked| other(id) || read <= *asked);
        saved.retain(|session| !self.deleted.contains_key(&session.id));
        for session in saved {
            if let Some(laid) = self.marks.get(&session.id) {
                session.mark = Some(laid.value);
            }
            if let Some(laid) = self.titles.get(&session.id) {
                session.title = Some(Arc::clone(&laid.value));
            }
        }
    }

    /// Forgets `machine`, gone from the settings.
    pub(super) fn remove_machine(&mut self, machine: &MachineId) {
        self.machines.remove(machine);
        self.named.retain(|id, _| id.machine != *machine);
        self.marks.retain(|id, _| id.machine != *machine);
        self.titles.retain(|id, _| id.machine != *machine);
        self.deleted.retain(|id, _| id.machine != *machine);
    }
}

fn save<T>(changes: &mut HashMap<SessionKey, Laid<T>>, id: &SessionKey, value: T) {
    let saving = changes.get(id).map_or(0, |laid| laid.saving) + 1;
    changes.insert(
        id.clone(),
        Laid {
            value,
            saving,
            saved: None,
        },
    );
}

fn answered<T>(
    changes: &mut HashMap<SessionKey, Laid<T>>,
    id: &SessionKey,
    outcome: Outcome,
    asked: u64,
) {
    let Some(laid) = changes.get_mut(id) else {
        return;
    };
    laid.saving = laid.saving.saturating_sub(1);
    if laid.saving > 0 {
        return;
    }
    match outcome {
        Outcome::Saved => laid.saved = Some(asked),
        Outcome::Refused => {
            changes.remove(id);
        }
    }
}
