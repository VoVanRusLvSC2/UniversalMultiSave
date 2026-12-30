use std::{
    io,
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, TryRecvError},
        Arc,
    },
};
use ums_map::{
    project,
    wizard::{
        jobs::{Action, Request, Update},
        selection, Job, Recent,
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::WM_TIMER;
mod win;
use win::Window;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum Id {
    Title = 10,
    Hint,
    Heading,
    MapLabel,
    SlotLabel,
    Status,
    Recent,
    Browse,
    Bank,
    Slots,
    Analyze,
    Build,
    World,
    Remove,
    Open,
    Mods,
    Cancel,
}

struct Active {
    job: Arc<Job>,
    rx: Receiver<Update>,
    action: Action,
}
struct Desktop {
    ui: Window,
    source: Option<PathBuf>,
    output: Option<PathBuf>,
    recent: Recent,
    storage: PathBuf,
    install: PathBuf,
    mods: Vec<PathBuf>,
    active: Option<Active>,
}
impl Desktop {
    fn refresh(&self) {
        use Id::*;
        let idle = self.active.is_none();
        for id in [Browse, Recent, Bank, Slots, Mods] {
            self.ui.enable(id, idle);
        }
        for id in [Analyze, Build, World, Remove] {
            self.ui.enable(id, idle && self.source.is_some());
        }
        self.ui.enable(Open, idle && self.output.is_some());
        self.ui.enable(
            Cancel,
            self.active
                .as_ref()
                .is_some_and(|a| !a.job.cancelled() && !a.job.publishing()),
        );
    }
    fn status(&self, s: &str) {
        self.ui.caption(Id::Status, s);
    }
    fn select(&mut self, path: PathBuf) {
        if self.active.is_some() {
            return;
        }
        let path = selection(&path);
        if !path.exists()
            || !(path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("SC2Map"))
                || path.is_dir() && path.join("ComponentList.SC2Components").is_file())
        {
            self.status("Choose an existing SC2Map or its component folder.");
            return;
        }
        self.output = None;
        self.ui.caption(Id::Browse, &path.to_string_lossy());
        self.ui.caption(Id::Bank, "");
        self.ui.caption(Id::Slots, "");
        self.mods.clear();
        self.ui.caption(Id::Mods, "Add local mod");
        let prepared = project::prepared(&path).unwrap_or(false);
        self.ui.caption(
            Id::Build,
            if prepared {
                "Pack game copy"
            } else {
                "Build Expanded"
            },
        );
        self.source = Some(path);
        self.status(
            "The original map stays unchanged. Leave settings blank for automatic detection.",
        );
        self.refresh();
    }
    fn start(&mut self, mut action: Action) -> io::Result<()> {
        let Some(source) = self.source.clone() else {
            return Ok(());
        };
        if action == Action::Expanded && project::prepared(&source)? {
            action = Action::Repack;
        }
        if action == Action::World {
            if project::prepared(&source)? {
                action = Action::Repack;
            } else if !self.ui.confirm(concat!(
                "Build world checkpoints only? This mode does not restore trigger ",
                "continuations or scripted interfaces. Use the existing expanded ",
                "wizard for full scenario conversion."
            )) {
                return Ok(());
            }
        }
        let backup = if action == Action::Remove {
            if !self
                .ui
                .confirm("Create a separate clean map using the matching recovery backup?")
            {
                return Ok(());
            }
            if !ums_map::export::backup_for(&source, &self.storage)?.is_file() {
                let Some(path) = self.ui.browse("Recovery archive\0*.zip\0") else {
                    return Ok(());
                };
                Some(path)
            } else {
                None
            }
        } else {
            None
        };
        let request = Request {
            source,
            action,
            storage: self.storage.clone(),
            install: self.install.clone(),
            backup,
            id: self.ui.input(Id::Bank),
            slots: self.ui.input(Id::Slots),
            mods: self.mods.clone(),
        };
        let (tx, rx) = mpsc::channel();
        let job = Arc::new(Job::default());
        if !self.ui.timer(true) {
            return Err(io::Error::last_os_error());
        }
        if let Err(e) = request.start(job.clone(), tx) {
            self.ui.timer(false);
            return Err(e);
        }
        self.output = None;
        self.active = Some(Active { job, rx, action });
        self.refresh();
        self.status("Reading map…");
        Ok(())
    }
    fn cancel(&self) {
        if self.active.as_ref().is_some_and(|a| a.job.cancel()) {
            self.status("Cancelling at the next stage…");
            self.refresh();
        }
    }
    fn poll(&mut self) {
        let Some(a) = self.active.as_ref() else {
            return;
        };
        let result = loop {
            match a.rx.try_recv() {
                Ok(Update::Stage(stage)) => {
                    if !a.job.cancelled() {
                        self.status(&stage);
                        self.refresh();
                    }
                }
                Ok(Update::Done(result)) => break result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    break Err(io::Error::other(
                        "Worker stopped before reporting a result.",
                    ))
                }
            }
        };
        let analyze = a.action == Action::Analyze;
        self.ui.timer(false);
        self.active = None;
        match result {
            Err(e) => self.status(&e.to_string()),
            Ok(result) => {
                self.status(&format!("{}\n{}", result.summary, result.path.display()));
                self.ui.caption(
                    Id::Open,
                    if analyze {
                        "View syntax tree"
                    } else {
                        "Open game folder"
                    },
                );
                self.output = if analyze {
                    Some(result.path)
                } else {
                    result.path.parent().map(PathBuf::from)
                };
                if let Some(source) = &self.source {
                    let _ = self
                        .recent
                        .update(Some(source.to_string_lossy().into_owned()));
                }
            }
        }
        self.refresh();
    }
    fn action(&mut self, key: usize) -> io::Result<()> {
        use Id::*;
        if key == Cancel as usize || key == 2 {
            self.cancel();
            return Ok(());
        }
        if self.active.is_some() {
            return Ok(());
        }
        if key == Browse as usize {
            if let Some(path) = self
                .ui
                .browse("StarCraft II maps\0*.SC2Map;ComponentList.SC2Components\0")
            {
                self.select(path);
            }
        } else if key == Recent as usize {
            let item = self.ui.recent(self.recent.items());
            if item == 100 {
                self.recent.update(None)?;
            } else if let Some(path) = self.recent.items().get(item.wrapping_sub(1)) {
                self.select(path.into());
            }
        } else if key == Mods as usize {
            if let Some(path) = self
                .ui
                .browse("Local mods\0*.SC2Mod;ComponentList.SC2Components\0")
            {
                let path = selection(&path);
                if !self.mods.contains(&path) {
                    self.mods.push(path);
                }
                self.ui
                    .caption(Mods, &format!("Add mod ({})", self.mods.len()));
            }
        } else if key == Analyze as usize {
            self.start(Action::Analyze)?;
        } else if key == Build as usize {
            self.start(Action::Expanded)?;
        } else if key == World as usize {
            self.start(Action::World)?;
        } else if key == Remove as usize {
            self.start(Action::Remove)?;
        } else if key == Open as usize && self.output.as_ref().is_some_and(|p| !self.ui.open(p)) {
            self.status("Could not open the result.");
        }
        Ok(())
    }
}
pub fn run() -> io::Result<()> {
    let install = std::env::current_exe()?
        .parent()
        .ok_or_else(|| io::Error::other("Missing install folder."))?
        .to_owned();
    let storage = PathBuf::from(
        std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::other("No application data folder."))?,
    )
    .join("UniversalMultiSave");
    let ui = Window::create()?;
    let mut app = Desktop {
        ui,
        source: None,
        output: None,
        recent: Recent::open(&storage),
        storage,
        install,
        mods: vec![],
        active: None,
    };
    app.refresh();
    if let Some(arg) = std::env::args_os().nth(1) {
        if arg == "--smoke" {
            app.ui.caption(Id::Bank, "Map1");
            if app.ui.input(Id::Bank) != "Map1" {
                return Err(io::Error::other("Wizard control check failed"));
            }
            if let Some(map) = std::env::args_os().nth(2) {
                app.select(map.into());
                app.start(Action::Analyze)?;
                while app.active.is_some() {
                    match app.ui.next() {
                        Some((WM_TIMER, _)) => app.poll(),
                        Some(_) => (),
                        None => return Err(io::Error::other("Window closed during analysis")),
                    }
                }
                if !app
                    .output
                    .is_some_and(|p| p.is_file() && p.with_file_name("analysis.json").is_file())
                {
                    return Err(io::Error::other(app.ui.input(Id::Status)));
                }
            }
            return Ok(());
        }
        app.select(arg.into());
    }
    app.ui.show();
    while let Some((msg, key)) = app.ui.next() {
        match msg {
            win::ACTION => {
                if let Err(err) = app.action(key) {
                    app.status(&err.to_string());
                }
            }
            win::CLOSE if app.active.is_none() => break,
            win::CLOSE => app.cancel(),
            win::DROP => {
                if let Some(path) = win::dropped(key) {
                    app.select(path)
                } else {
                    app.status("Drop one map at a time.")
                }
            }
            WM_TIMER => app.poll(),
            _ => {}
        }
    }
    Ok(())
}
