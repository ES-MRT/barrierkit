/// The tabs of one window in their order and the one it shows, as Finder's tab bar: a new tab goes last.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TabGroup<T> {
    tabs: Vec<T>,
    selected: usize,
}

impl<T: Clone + PartialEq> TabGroup<T> {
    pub(crate) fn new(first: T) -> Self {
        Self {
            tabs: vec![first],
            selected: 0,
        }
    }

    pub(crate) fn tabs(&self) -> &[T] {
        &self.tabs
    }

    pub(crate) fn selected(&self) -> &T {
        &self.tabs[self.selected]
    }

    pub(crate) fn append(&mut self, tab: T) {
        self.tabs.push(tab);
        self.selected = self.tabs.len() - 1;
    }

    pub(crate) fn select(&mut self, tab: &T) -> bool {
        let found = self.tabs.iter().position(|own| own == tab);
        if let Some(at) = found {
            self.selected = at;
        }
        found.is_some()
    }

    /// The tab after the shown one, or the first after the last.
    pub(crate) fn next(&self) -> &T {
        &self.tabs[(self.selected + 1) % self.tabs.len()]
    }

    pub(crate) fn previous(&self) -> &T {
        &self.tabs[(self.selected + self.tabs.len() - 1) % self.tabs.len()]
    }

    /// Drops `tab`; when it was shown, its right neighbor is shown, or its left one at the end. False for the last tab,
    /// which closes with its window.
    pub(crate) fn remove(&mut self, tab: &T) -> bool {
        let Some(at) = self.tabs.iter().position(|own| own == tab) else {
            return false;
        };
        if self.tabs.len() == 1 {
            return false;
        }
        self.tabs.remove(at);
        if at < self.selected || self.selected == self.tabs.len() {
            self.selected -= 1;
        }
        true
    }
}

#[cfg(test)]
mod tests;
