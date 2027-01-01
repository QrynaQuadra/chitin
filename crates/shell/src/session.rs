use std::cell::RefCell;

use crate::ir::Envelope;

thread_local! {
    static LAST: RefCell<Vec<Envelope>> = const { RefCell::new(Vec::new()) };
    static PICK: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

pub fn set_last(list: Vec<Envelope>) {
    LAST.with(|c| *c.borrow_mut() = list);
}

pub fn last_len() -> usize {
    LAST.with(|c| c.borrow().len())
}

pub fn last_get(index_1based: usize) -> Option<Envelope> {
    if index_1based == 0 {
        return None;
    }
    LAST.with(|c| c.borrow().get(index_1based - 1).cloned())
}

pub fn last_all() -> Vec<Envelope> {
    LAST.with(|c| c.borrow().clone())
}

pub fn set_pick(indices_1based: Vec<usize>) {
    PICK.with(|c| *c.borrow_mut() = indices_1based);
}

pub fn pick_indices() -> Vec<usize> {
    PICK.with(|c| c.borrow().clone())
}

pub fn pick_envelopes() -> Vec<Envelope> {
    let indices = pick_indices();
    LAST.with(|c| {
        let last = c.borrow();
        indices
            .iter()
            .filter_map(|&i| last.get(i.saturating_sub(1)).cloned())
            .collect()
    })
}