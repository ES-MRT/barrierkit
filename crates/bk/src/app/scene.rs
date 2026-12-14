use freya_core::integration::AppComponent;
use freya_core::prelude::*;
use std::borrow::Cow;

use crate::app::commands::Commands;
use crate::app::windows::{MAIN_WINDOW, Scene, Scenes, WindowGroup};
use crate::platform::{
    RunError, WindowFactory, WindowOptions, app_name, open_utility_window, run_application,
    run_service,
};
use crate::styles::Theme;

pub struct Application {
    id: String,
    name: Option<String>,
    theme: Theme,
    scenes: Vec<Scene>,
    commands: Commands,
    terminates_after_last_window_closed: bool,
    windowless_menu_items: Vec<String>,
}

impl Application {
    /// `id` is reverse DNS, like a bundle identifier: `com.example.notes`.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: None,
            theme: Theme::tengen(),
            scenes: Vec::new(),
            commands: Commands::new(),
            terminates_after_last_window_closed: true,
            windowless_menu_items: Vec::new(),
        }
    }

    /// `CFBundleDisplayName`: the name of the app menu, About and Quit; the last part of the id by default.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        let name = name.into();
        for scene in &mut self.scenes {
            scene.options.app_name = name.clone();
        }
        self.name = Some(name);
        self
    }

    fn display_name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| app_name(&self.id).to_owned())
    }

    pub fn theme(mut self, theme: Theme) -> Self {
        for scene in &mut self.scenes {
            scene.options.theme = theme.clone();
        }
        self.theme = theme;
        self
    }

    pub fn window<E: IntoElement>(
        self,
        title: impl Into<Cow<'static, str>>,
        content: impl Fn() -> E + 'static,
    ) -> Self {
        self.scene(WindowGroup::new(MAIN_WINDOW, title, content))
    }

    pub fn scene(mut self, scene: impl Into<Scene>) -> Self {
        let mut scene = scene.into();
        scene.options.app_id = self.id.clone();
        scene.options.app_name = self.display_name();
        scene.options.theme = self.theme.clone();
        self.scenes.push(scene);
        self
    }

    /// Configures the window added last, so it goes after its `window` or `scene`.
    pub fn options(mut self, configure: impl FnOnce(WindowOptions) -> WindowOptions) -> Self {
        if let Some(scene) = self.scenes.last_mut() {
            scene.options = configure(scene.options.clone());
        }
        self
    }

    pub fn commands(mut self, commands: Commands) -> Self {
        self.commands = commands;
        self
    }

    /// AppKit's `applicationShouldTerminateAfterLastWindowClosed`: false keeps a Linux app running with no windows
    /// after a `launch`, as Finder; Activate or Open opens a window again. Scene apps on macOS stay open already.
    pub fn should_terminate_after_last_window_closed(mut self, terminates: bool) -> Self {
        self.terminates_after_last_window_closed = terminates;
        self
    }

    /// The menu bar items that stay on while an app that keeps running has no window, as Finder's New Finder Window
    /// and Go menu; every other item shows greyed. On Linux the shell reads that menu at `/MenuBar/app` on the app's
    /// bus name; choosing New Window opens a window, and any other item opens one that then runs it.
    pub fn windowless_menu_items<S: Into<String>>(
        mut self,
        ids: impl IntoIterator<Item = S>,
    ) -> Self {
        self.windowless_menu_items = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn run(self) -> Result<(), RunError> {
        let id = self.id.clone();
        let stays_open = !self.terminates_after_last_window_closed;
        let items = self.windowless_menu_items.clone();
        let (scenes, launch) = self.launch()?;
        let desktop = scenes.desktop().map(|index| {
            let scenes = scenes.clone();
            Box::new(move || scenes.window(index, None)) as WindowFactory
        });
        let window = move || scenes.window(launch, None);
        let ran = match crate::app::service_requests() {
            Some(requests) => run_service(&id, window, desktop, requests, stays_open, items),
            None => match crate::app::primary_requests().filter(|_| stays_open) {
                // A start by hand opens its first window as an activation would.
                Some(requests) => {
                    crate::app::present(&requests, None);
                    run_service(&id, window, desktop, requests, true, items)
                }
                None => run_application(&id, window, desktop),
            },
        };
        crate::app::defaults::flush_app_storage();
        ran
    }

    pub(crate) fn launch(self) -> Result<(Scenes, usize), RunError> {
        let about = Scene::about(&self.display_name());
        let app = self.scene(about);
        let (scenes, launch) = Scenes::new(app.display_name(), app.scenes, app.commands);
        Ok((scenes, launch.ok_or(RunError::NoWindow)?))
    }
}

pub struct UtilityWindow {
    options: WindowOptions,
    content: AppComponent,
}

impl UtilityWindow {
    pub fn new<E: IntoElement>(
        title: impl Into<Cow<'static, str>>,
        app_id: impl Into<String>,
        content: impl Fn() -> E + 'static,
    ) -> Self {
        Self {
            options: WindowOptions::new(title, app_id),
            content: AppComponent::from(content),
        }
    }

    pub fn options(mut self, configure: impl FnOnce(WindowOptions) -> WindowOptions) -> Self {
        self.options = configure(self.options);
        self
    }

    pub fn open(self) {
        open_utility_window(self.content, self.options);
    }
}
