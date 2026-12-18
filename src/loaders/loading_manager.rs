//! Port of `three.js/src/loaders/LoadingManager.js`: counts the items the
//! loaders that share it start and finish, and tells a host when the first
//! starts (`onStart`), as each ends (`onProgress`), when one fails
//! (`onError`) and when the last ends (`onLoad`) — what a page draws a
//! loading bar from.
//!
//! The counters and the order of the calls are three's exactly:
//! `itemStart` counts an item and calls `onStart` only when nothing was
//! loading; `itemEnd` counts it loaded, calls `onProgress`, and `onLoad` once
//! the loaded count reaches the total, which ends the loading run (a later
//! `itemStart` begins a new one, with `onStart` again).
//!
//! **Divergence**: a JS manager is shared by reference and its handlers are
//! plain properties. Here [`LoadingManager`] is a cheap handle (`Clone` shares
//! the one counter), single-threaded like the page's event loop, and the
//! handlers are set with `set_on_*`. A handler may call back into the manager
//! (start another item from `onLoad`): it is taken out while it runs.
//! `DefaultLoadingManager` is not a global; a loader without one makes its
//! own.

use std::cell::RefCell;
use std::rc::Rc;

type ItemFn = Box<dyn FnMut(&str, usize, usize)>;
type UrlFn = Box<dyn FnMut(&str)>;
type LoadFn = Box<dyn FnMut()>;

/// `setURLModifier( callback )`'s callback.
type UrlModifier = Rc<dyn Fn(&str) -> String>;

#[derive(Default)]
struct State {
    is_loading: bool,
    items_loaded: usize,
    items_total: usize,
    on_start: Option<ItemFn>,
    on_progress: Option<ItemFn>,
    on_load: Option<LoadFn>,
    on_error: Option<UrlFn>,
    url_modifier: Option<UrlModifier>,
}

/// `new THREE.LoadingManager( onLoad, onProgress, onError )`.
#[derive(Clone, Default)]
pub struct LoadingManager {
    state: Rc<RefCell<State>>,
}

impl std::fmt::Debug for LoadingManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.state.borrow();
        f.debug_struct("LoadingManager")
            .field("is_loading", &state.is_loading)
            .field("items_loaded", &state.items_loaded)
            .field("items_total", &state.items_total)
            .finish_non_exhaustive()
    }
}

impl LoadingManager {
    /// `new LoadingManager()`: no handlers, nothing loading.
    pub fn new() -> Self {
        Self::default()
    }

    /// `manager.onStart = ( url, itemsLoaded, itemsTotal ) => …`: the first
    /// item of a loading run has started.
    pub fn set_on_start(&self, handler: impl FnMut(&str, usize, usize) + 'static) -> &Self {
        self.state.borrow_mut().on_start = Some(Box::new(handler));
        self
    }

    /// `manager.onProgress = ( url, itemsLoaded, itemsTotal ) => …`: an item
    /// has ended, loaded or failed.
    pub fn set_on_progress(&self, handler: impl FnMut(&str, usize, usize) + 'static) -> &Self {
        self.state.borrow_mut().on_progress = Some(Box::new(handler));
        self
    }

    /// `manager.onLoad = () => …`: every item started has ended.
    pub fn set_on_load(&self, handler: impl FnMut() + 'static) -> &Self {
        self.state.borrow_mut().on_load = Some(Box::new(handler));
        self
    }

    /// `manager.onError = ( url ) => …`: an item failed.
    pub fn set_on_error(&self, handler: impl FnMut(&str) + 'static) -> &Self {
        self.state.borrow_mut().on_error = Some(Box::new(handler));
        self
    }

    /// `manager.setURLModifier( callback )`: rewrite every URL a loader
    /// resolves through [`resolve_url`](Self::resolve_url).
    pub fn set_url_modifier(&self, modifier: impl Fn(&str) -> String + 'static) -> &Self {
        self.state.borrow_mut().url_modifier = Some(Rc::new(modifier));
        self
    }

    /// `manager.resolveURL( url )`.
    pub fn resolve_url(&self, url: &str) -> String {
        let modifier = self.state.borrow().url_modifier.clone();
        match modifier {
            Some(modifier) => modifier(url),
            None => url.to_string(),
        }
    }

    /// Whether a loading run is under way (three's closure variable
    /// `isLoading`).
    pub fn is_loading(&self) -> bool {
        self.state.borrow().is_loading
    }

    /// `itemsLoaded`.
    pub fn items_loaded(&self) -> usize {
        self.state.borrow().items_loaded
    }

    /// `itemsTotal`.
    pub fn items_total(&self) -> usize {
        self.state.borrow().items_total
    }

    /// `manager.itemStart( url )`.
    pub fn item_start(&self, url: &str) {
        let (call, loaded, total) = {
            let mut state = self.state.borrow_mut();
            state.items_total += 1;
            let call = !state.is_loading;
            state.is_loading = true;
            (call, state.items_loaded, state.items_total)
        };
        if call {
            self.call_item(|s| &mut s.on_start, url, loaded, total);
        }
    }

    /// `manager.itemEnd( url )`.
    pub fn item_end(&self, url: &str) {
        let (loaded, total) = {
            let mut state = self.state.borrow_mut();
            state.items_loaded += 1;
            (state.items_loaded, state.items_total)
        };
        self.call_item(|s| &mut s.on_progress, url, loaded, total);
        if loaded == total {
            self.state.borrow_mut().is_loading = false;
            let handler = self.state.borrow_mut().on_load.take();
            if let Some(mut handler) = handler {
                handler();
                self.state.borrow_mut().on_load.get_or_insert(handler);
            }
        }
    }

    /// `manager.itemError( url )`.
    pub fn item_error(&self, url: &str) {
        let handler = self.state.borrow_mut().on_error.take();
        if let Some(mut handler) = handler {
            handler(url);
            self.state.borrow_mut().on_error.get_or_insert(handler);
        }
    }

    /// Calls the `(url, itemsLoaded, itemsTotal)` handler `slot` picks, taken
    /// out of the state while it runs so it may use the manager.
    fn call_item(
        &self,
        slot: impl Fn(&mut State) -> &mut Option<ItemFn>,
        url: &str,
        loaded: usize,
        total: usize,
    ) {
        let handler = slot(&mut self.state.borrow_mut()).take();
        if let Some(mut handler) = handler {
            handler(url, loaded, total);
            slot(&mut self.state.borrow_mut()).get_or_insert(handler);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_progress_and_load_in_threes_order() {
        let log = Rc::new(RefCell::new(Vec::<String>::new()));
        let manager = LoadingManager::new();
        let l = log.clone();
        manager.set_on_start(move |url, loaded, total| {
            l.borrow_mut().push(format!("start {url} {loaded}/{total}"))
        });
        let l = log.clone();
        manager.set_on_progress(move |url, loaded, total| {
            l.borrow_mut()
                .push(format!("progress {url} {loaded}/{total}"))
        });
        let l = log.clone();
        manager.set_on_load(move || l.borrow_mut().push("load".into()));
        let l = log.clone();
        manager.set_on_error(move |url| l.borrow_mut().push(format!("error {url}")));

        manager.item_start("a");
        manager.item_start("b");
        manager.item_end("a");
        manager.item_error("b");
        manager.item_end("b");
        // A new run: onStart again.
        manager.item_start("c");
        manager.item_end("c");

        assert_eq!(
            *log.borrow(),
            [
                "start a 0/1",
                "progress a 1/2",
                "error b",
                "progress b 2/2",
                "load",
                "start c 2/3",
                "progress c 3/3",
                "load",
            ]
        );
        assert!(!manager.is_loading());
    }

    #[test]
    fn a_handler_may_use_the_manager() {
        let manager = LoadingManager::new();
        let inner = manager.clone();
        manager.set_on_start(move |_, _, _| assert!(inner.is_loading()));
        manager.item_start("x");
        manager.set_url_modifier(|url| format!("mirror/{url}"));
        assert_eq!(manager.resolve_url("a.bin"), "mirror/a.bin");
        manager.item_end("x");
        assert_eq!((manager.items_loaded(), manager.items_total()), (1, 1));
    }
}
