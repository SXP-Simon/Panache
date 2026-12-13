//! Short-lived cancellation handles. Inputs and results never enter the render queue.
use crate::{Cancellation, Error, Result};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

#[derive(Clone, Default)]
pub struct Jobs(Arc<Mutex<HashMap<String, Cancellation>>>);

pub struct Job {
    owner: Jobs,
    id: String,
    pub cancel: Cancellation,
}

impl Jobs {
    pub fn start(&self, id: String) -> Result<Job> {
        if id.is_empty()
            || id.len() > 64
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(Error::new(
                "invalid_parameter",
                "Invalid analysis request_id",
            ));
        }
        let mut current = self.0.lock().unwrap();
        if current.contains_key(&id) {
            return Err(Error::new(
                "queue_full",
                "Analysis request_id already in use",
            ));
        }
        let cancel = Cancellation::default();
        current.insert(id.clone(), cancel.clone());
        Ok(Job {
            owner: self.clone(),
            id,
            cancel,
        })
    }

    pub fn cancel(&self, id: &str) -> bool {
        if let Some(active) = self.0.lock().unwrap().get(id) {
            active.cancel();
            true
        } else {
            false
        }
    }

    pub fn cancel_all(&self) -> usize {
        let current = self.0.lock().unwrap();
        for active in current.values() {
            active.cancel();
        }
        current.len()
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.owner.0.lock().unwrap().remove(&self.id);
    }
}

#[test]
fn cancellation_stays_with_the_active_request() {
    let jobs = Jobs::default();
    let first = jobs.start("page".into()).unwrap();
    let second = jobs.start("notes".into()).unwrap();
    assert!(jobs.start("page".into()).is_err());
    assert!(jobs.start("a".repeat(65)).is_err());
    assert!(jobs.cancel("page"));
    assert_eq!(first.cancel.check().unwrap_err().code, "cancelled");
    assert!(second.cancel.check().is_ok());
    drop(first);
    assert!(!jobs.cancel("page"));
    let next = jobs.start("page".into()).unwrap();
    assert!(next.cancel.check().is_ok());
    assert_eq!(jobs.cancel_all(), 2);
    assert!(next.cancel.check().is_err() && second.cancel.check().is_err());
}
