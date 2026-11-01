//! One hash index for a process sample.
//!
//! Session rows used to scan the whole sample for every member. Scrolling
//! repeated that search on each frame.

use std::collections::HashMap;

use sweeploom_core::{ProcessKey, ProcessSnapshot};

/// Positions of processes in one sample, keyed by pid and start time.
pub struct ProcessIndex<'a> {
    order: HashMap<ProcessKey, usize>,
    processes: &'a [ProcessSnapshot],
}

impl<'a> ProcessIndex<'a> {
    /// Index `processes` in sample order. The first copy of a key wins.
    #[must_use]
    pub fn new(processes: &'a [ProcessSnapshot]) -> Self {
        let mut order = HashMap::with_capacity(processes.len());
        for (index, process) in processes.iter().enumerate() {
            order.entry(process.key).or_insert(index);
        }
        Self { order, processes }
    }

    /// Process for `key`, if this sample still contains it.
    #[must_use]
    pub fn get(&self, key: ProcessKey) -> Option<&'a ProcessSnapshot> {
        self.order.get(&key).map(|&index| &self.processes[index])
    }

    /// Every process in this sample, in sample order.
    #[must_use]
    pub fn all(&self) -> &'a [ProcessSnapshot] {
        self.processes
    }
}
