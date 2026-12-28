//! Dialog controller: page navigation, dirty tracking, restart-reason
//! accumulation and commit/cancel. Pure state over the [`PrefModel`]; the
//! adapter owns persistence and immediate-effect broadcasting.

use super::model::PrefModel;
use super::registry::{PAGES, PrefItem, PrefPage, lookup};
use super::value::{PrefError, PrefValue, RestartFlags};
use ct_storage::config::ConfigFile;
use std::collections::HashSet;

/// Headless preferences dialog state.
pub struct PrefController {
    model: PrefModel,
    current_page: usize,
    dirty: HashSet<&'static str>,
    restart_flags: RestartFlags,
}

impl PrefController {
    /// Build the controller over a working config copy.
    pub fn new(model: PrefModel) -> Self {
        Self {
            model,
            current_page: 0,
            dirty: HashSet::new(),
            restart_flags: RestartFlags::NONE,
        }
    }

    /// The 12 static pages in upstream order.
    pub fn pages() -> &'static [PrefPage] {
        PAGES
    }

    /// Current page.
    pub fn current_page(&self) -> &PrefPage {
        &PAGES[self.current_page]
    }

    /// Switch to a page by index.
    pub fn goto_page(&mut self, index: usize) -> Result<(), PrefError> {
        if index >= PAGES.len() {
            return Err(PrefError::UnknownItem(format!("page {index}")));
        }
        self.current_page = index;
        Ok(())
    }

    /// Read an item after applying the dependency visibility gate.
    pub fn get(&self, item_id: &str) -> Result<PrefValue, PrefError> {
        let item = self.resolve(item_id)?;
        self.check_dependency(item)?;
        self.model.read(item)
    }

    /// Validate, write, mark dirty and accumulate restart bits.
    pub fn set(&mut self, item_id: &str, value: PrefValue) -> Result<(), PrefError> {
        let item = self.resolve(item_id)?;
        self.check_dependency(item)?;
        self.model.write(item, value)?;
        self.dirty.insert(item.id);
        self.restart_flags = self.restart_flags.union(item.restart);
        Ok(())
    }

    /// Reset an item to its documented default.
    pub fn reset_item(&mut self, item_id: &str) -> Result<(), PrefError> {
        let item = self.resolve(item_id)?;
        self.check_dependency(item)?;
        self.model.reset_item(item)?;
        self.dirty.insert(item.id);
        self.restart_flags = self.restart_flags.union(item.restart);
        Ok(())
    }

    /// Ids of items changed since the last commit.
    pub fn dirty_items(&self) -> Vec<&'static str> {
        let mut items: Vec<&'static str> = self.dirty.iter().copied().collect();
        items.sort_unstable();
        items
    }

    /// Whether any changed item requires a restart.
    pub fn needs_restart(&self) -> bool {
        !self.restart_flags.is_empty()
    }

    /// Accumulated restart reason mask.
    pub fn restart_reasons(&self) -> RestartFlags {
        self.restart_flags
    }

    /// Consume the controller and hand the working copy to the adapter for
    /// persistence; dirty marks are cleared with the model.
    pub fn commit(self) -> Result<ConfigFile, PrefError> {
        Ok(self.model.config().clone())
    }

    /// Discard the working copy without persisting anything.
    pub fn cancel(self) {}

    fn resolve(&self, item_id: &str) -> Result<&'static PrefItem, PrefError> {
        lookup(item_id).ok_or_else(|| PrefError::UnknownItem(item_id.to_string()))
    }

    fn check_dependency(&self, item: &PrefItem) -> Result<(), PrefError> {
        let Some(dep_id) = item.depends_on else {
            return Ok(());
        };
        let dep = self
            .resolve(dep_id)
            .map_err(|_| PrefError::UnknownItem(dep_id.to_string()))?;
        let dep_value = self.model.read(dep)?;
        match dep_value {
            PrefValue::Bool(active) if active => Ok(()),
            PrefValue::Bool(_) => Err(PrefError::HiddenByDependency(item.id.to_string())),
            _ => Err(PrefError::KindMismatch(dep_id.to_string())),
        }
    }
}
