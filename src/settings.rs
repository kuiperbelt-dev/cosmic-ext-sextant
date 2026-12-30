//! The settings window: `cosmic-ext-sextant settings`, its own process. It
//! writes through cosmic-config; the resident service watches the same store
//! and applies each change as it is saved.

use std::io::Write;
use std::sync::LazyLock;
use std::time::Duration;

use cosmic::app::{Core, Task};
use cosmic::cosmic_config;
use cosmic::iced::widget::scrollable::{AbsoluteOffset, scroll_to};
use cosmic::iced::widget::sensor;
use cosmic::iced::{Length, Size, Subscription, window};
use cosmic::widget::{self, ContextDrawer, about::About, settings};
use cosmic::{Application, ApplicationExt, Element, executor};

use crate::ai::api::Kind;
use crate::ai::keyring::{self, Key, Keyring, SecretService, Stored};
use crate::ai::{Backend, Found, ollama};
use crate::config::{AiTool, Config, TOGGLEABLE};
use crate::ipc::{self, Command};
use crate::providers::ProviderId;
use crate::providers::app_search::{self, Searchable};
use crate::superkey;

const NAME: &str = "Sextant";
/// The page's widest.
const PAGE_WIDTH: f32 = 800.0;
/// A window this wide has room for the page and the drawer side by side.
const SHARES_WITH_DRAWER: f32 = 880.0;
/// The scrolling page.
static PAGE: LazyLock<widget::Id> = LazyLock::new(widget::Id::unique);

/// Whether the drawer goes beside the page, at a window width and the toolkit's zoom.
fn drawer_beside(width: f32, scale: f32) -> bool {
    width / scale >= SHARES_WITH_DRAWER
}
/// The app's id: the desktop file, the icon and the metainfo component.
const ICON: &str = crate::app::APP_ID;
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");
/// How long Check waits for `<tool> --version`.
const CHECK_TIMEOUT: Duration = Duration::from_secs(5);
/// How long Check waits for a written command to answer its test question.
const CUSTOM_CHECK_WAIT: Duration = Duration::from_secs(30);
/// How long Settings waits for the keyring.
const KEYRING_WAIT: Duration = Duration::from_secs(15);
/// Width of every text field, so their edges line up.
const FIELD_WIDTH: f32 = 320.0;
/// How long a toast with Undo stays. A cleared history is held a while longer by the service.
const TOAST_FOR: Duration = Duration::from_secs(5);
/// How long "Delete old copies" is offered.
const OFFER_FOR: Duration = Duration::from_secs(15);
/// Offered clipboard retentions, in days; 0 is forever.
const KEEP_DAYS: [u32; 5] = [1, 7, 30, 90, 0];

#[derive(Debug, Clone)]
pub enum Message {
    /// The saved settings changed, here or elsewhere.
    Saved(Box<Config>),
    Tool(usize),
    Model(String),
    /// A choice in the list of Ollama's models.
    OllamaModel(usize),
    CustomName(String),
    CustomCommand(String),
    ApiKind(usize),
    ApiAddress(String),
    ApiModel(String),
    /// Opens the box for a new key.
    AddKey,
    /// The API key box changed.
    KeyText(String),
    KeyShown,
    SaveKey,
    RemoveKey,
    /// What the keyring holds for a host.
    KeyStored(String, Stored),
    /// The key taken out of the keyring for a host, to be put back by Undo.
    KeyRemoved(String, Result<Option<Key>, String>),
    UndoRemoveKey(widget::ToastId),
    LookForKey,
    /// What can answer questions, once the slow lookups finish.
    Found(Found),
    Check,
    Checked(String),
    Recording(bool),
    Keep(usize),
    ClearHistory,
    UndoClear(widget::ToastId),
    Suggestions(bool),
    HideClutter(bool),
    Forget,
    UndoForget(widget::ToastId),
    /// The history was switched off and its copies are to go too.
    DeleteCopies(widget::ToastId),
    CloseToast(widget::ToastId),
    Provider(ProviderId, bool),
    /// The apps that answer searches.
    SearchableApps(Vec<Searchable>),
    /// Whether the app with this desktop ID is asked.
    SearchApp(String, bool),
    SuperKey(bool),
    ToggleAbout,
    /// How far the page is scrolled.
    Scrolled(AbsoluteOffset),
    /// The page was built anew.
    PageShown,
    OpenUrl(String),
    /// The activation token for that link, or none when the wait is over.
    Token(u64, Option<String>),
    /// The link was handed to the browser.
    Opened,
}

pub struct Settings {
    core: Core,
    /// A link awaiting its token.
    opening: crate::activation::Pending<String>,
    config: Config,
    handle: Option<cosmic_config::Config>,
    found: Found,
    tools: Vec<(AiTool, String)>,
    tool_labels: Vec<String>,
    keep_labels: Vec<String>,
    /// What Check said, or why clearing the history did not work.
    check: Option<String>,
    cleared: Option<String>,
    /// The API key being typed. Never saved anywhere but the keyring.
    key_text: String,
    key_shown: bool,
    /// The box for a new key is open.
    adding_key: bool,
    /// The host the keyring was last asked about.
    asked_host: Option<String>,
    /// What the keyring holds for a host.
    key_stored: Option<(String, Stored)>,
    /// The key just removed, and its host, while Undo can put it back.
    removed_key: Option<(String, Key)>,
    toasts: widget::Toasts<Message>,
    searchable: Vec<Searchable>,
    super_state: superkey::State,
    super_error: Option<String>,
    about: About,
    /// How far the page is scrolled.
    scrolled: AbsoluteOffset,
}

fn about() -> About {
    About::default()
        .name(NAME)
        .icon(widget::icon::from_name(ICON))
        .version(env!("CARGO_PKG_VERSION"))
        .author("Preston Brown")
        .comments(word!("about-comment"))
        .license("GPL-3.0-or-later")
        .license_url("https://spdx.org/licenses/GPL-3.0-or-later")
        .links([
            (word!("about-source"), REPOSITORY.to_owned()),
            (
                word!("about-feedback"),
                concat!(
                    "https://kuiperbelt.dev/feedback/#sextant-",
                    env!("CARGO_PKG_VERSION")
                )
                .to_owned(),
            ),
        ])
}

/// The grayed text in the empty Model box: worded so it cannot be mistaken for a saved value.
fn model_hint(default: Option<&str>) -> String {
    match default {
        Some(model) => fl!("settings-model-default", model = model),
        None => word!("settings-optional"),
    }
}

/// Opens the settings window, with the About drawer showing when `open_about`.
pub fn run(open_about: bool) -> Result<(), Box<dyn std::error::Error>> {
    let settings = cosmic::app::Settings::default().size(Size::new(560.0, 760.0));
    cosmic::app::run::<Settings>(settings, open_about)?;
    Ok(())
}

/// The AI tool choices: Automatic, each installed tool, Ollama when it has
/// models, a written command, Off, and the saved tool when it is not available
/// (so the dropdown never shows a wrong value).
pub fn tool_options(found: &Found, current: &AiTool) -> Vec<(AiTool, String)> {
    // What Automatic would pick: a known tool, else a local model.
    let auto = if found.tools.is_empty() && found.models.is_empty() {
        word!("tool-auto-none")
    } else {
        word!("tool-auto")
    };
    let mut v = vec![(AiTool::Auto, auto)];
    for &t in &found.tools {
        v.push((AiTool::of(t), t.label.to_string()));
    }
    if !found.models.is_empty() {
        v.push((AiTool::Ollama, word!("tool-ollama")));
    }
    v.push((AiTool::Api, word!("tool-api")));
    v.push((AiTool::Custom, word!("tool-custom")));
    v.push((AiTool::Off, word!("tool-off")));
    if !v
        .iter()
        .any(|(t, _)| t.normalized() == current.normalized())
    {
        let name = match current.tool_id().and_then(crate::ai::Tool::by_id) {
            Some(t) => fl!("tool-not-installed", name = t.label),
            None if *current == AiTool::Ollama => word!("tool-ollama-not-running"),
            None => word!("tool-unknown"),
        };
        v.push((current.clone(), name));
    }
    v
}

/// The name of a switch under Results.
fn kind_label(id: ProviderId) -> String {
    match id {
        ProviderId::Windows => word!("kind-windows"),
        ProviderId::Files => word!("kind-files"),
        ProviderId::Contacts => word!("kind-contacts"),
        ProviderId::Calendar => word!("kind-calendar"),
        ProviderId::Answers => word!("kind-answers"),
        ProviderId::Actions => word!("kind-actions"),
        ProviderId::Web => word!("kind-web"),
        ProviderId::Clipboard => word!("kind-clipboard"),
        ProviderId::Ai => word!("kind-ai"),
        _ => unreachable!("only the kinds in TOGGLEABLE have a switch"),
    }
}

/// The Ollama models' names for the dropdown.
fn model_labels(found: &Found) -> Vec<String> {
    found
        .models
        .iter()
        .map(|m| ollama::short_name(m).to_string())
        .collect()
}

/// The retention choices in days, with the saved value added when it is not one of them.
pub fn keep_options(current: u32) -> Vec<u32> {
    let mut v = KEEP_DAYS.to_vec();
    if !v.contains(&current) {
        v.insert(v.len() - 1, current);
        let n = v.len() - 1;
        v[..n].sort_unstable();
    }
    v
}

fn keep_label(days: u32) -> String {
    match days {
        0 => word!("keep-forever"),
        n => fl!("keep-days", count = n),
    }
}

/// Runs `program --version` and says what came back, within [`CHECK_TIMEOUT`].
pub async fn check_version(program: &str) -> String {
    let child = tokio::process::Command::new(program)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    match tokio::time::timeout(CHECK_TIMEOUT, child).await {
        Err(_) => fl!(
            "check-silent",
            program = program,
            seconds = CHECK_TIMEOUT.as_secs().to_string()
        ),
        Ok(Err(e)) => {
            cosmic_ext_log::error!(
                "settings-command-failed",
                "A program could not be run: {:?}",
                e.kind()
            );
            fl!("check-not-started", program = program)
        }
        Ok(Ok(out)) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let line = text.lines().next().unwrap_or("").trim();
            if line.is_empty() {
                fl!("check-works", program = program)
            } else {
                fl!("check-says", program = program, line = line)
            }
        }
        Ok(Ok(out)) => {
            cosmic_ext_log::error!(
                "settings-command-failed",
                "A program ended with {}",
                out.status
            );
            fl!("check-stopped", program = program)
        }
    }
}

/// What Check says for the current choice, in plain words.
pub async fn check(config: Config, found: Found) -> String {
    let Some(backend) = config.backend(&found) else {
        return match config.ai_tool {
            AiTool::Custom => match crate::ai::custom::Template::parse(&config.ai_custom_command) {
                Err(e) => e,
                Ok(_) => word!("check-no-tool"),
            },
            AiTool::Ollama => word!("check-no-ollama"),
            AiTool::Api => word!("check-no-model"),
            _ => word!("check-no-tool"),
        };
    };
    match backend {
        Backend::Tool { tool, .. } => check_version(tool.program).await,
        Backend::Ollama { model } => {
            let n = tokio::task::spawn_blocking(|| ollama::models(ollama::BASE).len())
                .await
                .unwrap_or(0);
            match n {
                0 => word!("check-no-ollama"),
                n => fl!(
                    "check-ollama",
                    count = n,
                    model = ollama::short_name(&model)
                ),
            }
        }
        other @ (Backend::Custom { .. } | Backend::Api(_)) => {
            crate::ai::try_answer(other, CUSTOM_CHECK_WAIT).await
        }
    }
}

/// The line under a button that needs the running Sextant.
fn not_running(e: &std::io::Error) -> String {
    cosmic_ext_log::warning!(
        "service-silent",
        "Sextant did not answer the settings window: {:?}",
        e.kind()
    );
    word!("not-running")
}

/// Tells the running service to empty the clipboard history (pinned stay), or to keep it.
fn send(command: Command) -> std::io::Result<()> {
    let mut s = std::os::unix::net::UnixStream::connect(ipc::socket_path())?;
    s.write_all(command.to_line().as_bytes())
}

impl Settings {
    fn save<T>(
        &mut self,
        set: impl FnOnce(&mut Config, &cosmic_config::Config) -> Result<T, cosmic_config::Error>,
    ) {
        let Some(handle) = &self.handle else {
            cosmic_ext_log::error!(
                "settings-unavailable",
                "The settings store is not available"
            );
            return;
        };
        if set(&mut self.config, handle).is_err() {
            cosmic_ext_log::error!("settings-save-failed", "The settings could not be saved");
        }
    }

    /// What answers questions now: the chosen one, or the one Automatic picks.
    fn backend(&self) -> Option<Backend> {
        self.config.backend(&self.found)
    }

    /// The rows for a web API: kind, address, model and key.
    fn api_rows<'a>(
        &'a self,
        mut ai: settings::Section<'a, Message>,
    ) -> settings::Section<'a, Message> {
        let spec = self.config.api_spec();
        let kind_at = Kind::ALL.iter().position(|k| *k == spec.kind);
        let kinds: Vec<String> = Kind::ALL.iter().map(|k| k.label().to_string()).collect();
        ai = ai
            .add(settings::item(
                word!("api-row"),
                widget::dropdown(kinds, kind_at, Message::ApiKind),
            ))
            .add(settings::item(
                word!("address-row"),
                widget::text_input(spec.kind.address_hint(), &self.config.ai_api_address)
                    .on_input(Message::ApiAddress)
                    .on_submit(|_| Message::LookForKey)
                    .width(FIELD_WIDTH),
            ))
            .add(settings::item(
                word!("model-row"),
                widget::text_input(word!("model-name-hint"), &self.config.ai_api_model)
                    .on_input(Message::ApiModel)
                    .width(FIELD_WIDTH),
            ));
        ai.add(self.key_row())
    }

    /// One row for the key: none or saved, with the button that changes that.
    fn key_row(&self) -> Element<'_, Message> {
        let host = self.key_host();
        let stored = self
            .key_stored
            .as_ref()
            .filter(|(of, _)| host.as_deref() == Some(of.as_str()))
            .map(|(_, s)| s);
        let item = settings::item::builder(word!("key-row"));
        if self.adding_key {
            let field = widget::secure_input(
                word!("key-hint"),
                self.key_text.as_str(),
                Some(Message::KeyShown),
                !self.key_shown,
            )
            .id(key_field())
            .on_input(Message::KeyText)
            .on_submit(|_| Message::SaveKey)
            .width(FIELD_WIDTH);
            let save = widget::button::suggested(word!("save"))
                .on_press_maybe(Key::new(&self.key_text).map(|_| Message::SaveKey));
            return item
                .control(
                    widget::row::with_capacity(2)
                        .spacing(cosmic::theme::spacing().space_xxs)
                        .align_y(cosmic::iced::Alignment::Center)
                        .push(field)
                        .push(save),
                )
                .into();
        }
        let add = |label: String| widget::button::standard(label).on_press(Message::AddKey);
        let (item, says, button) = match stored {
            Some(Stored::Saved) => (
                item,
                word!("key-saved"),
                widget::button::standard(word!("remove")).on_press(Message::RemoveKey),
            ),
            Some(Stored::Empty) => (item, word!("key-none"), add(word!("add"))),
            Some(Stored::Failed(why)) => (
                item.description(why.as_str()),
                String::new(),
                add(word!("add")),
            ),
            // Not asked yet, or no usable address to ask about.
            None => (
                item,
                word!("key-none"),
                widget::button::standard(word!("add")),
            ),
        };
        item.control(
            widget::row::with_capacity(2)
                .spacing(cosmic::theme::spacing().space_xs)
                .align_y(cosmic::iced::Alignment::Center)
                .push(widget::text::body(says))
                .push(button),
        )
        .into()
    }

    /// The address the key box belongs to, when the address is usable.
    fn key_host(&self) -> Option<String> {
        self.config.api_spec().host()
    }

    /// Runs a keyring call off the UI thread and makes a message of its answer for `host`.
    fn keyring_task<T: Send + 'static>(
        &self,
        host: String,
        run: impl FnOnce(&dyn Keyring, &str) -> T + Send + 'static,
        late: impl FnOnce(String) -> T + Send + 'static,
        answer: impl FnOnce(String, T) -> Message + Send + 'static,
    ) -> Task<Message> {
        cosmic::task::future(async move {
            let asked = host.clone();
            let call = tokio::task::spawn_blocking(move || run(&SecretService::session(), &asked));
            // A keyring waiting on a person must not leave the row waiting forever.
            let done = match tokio::time::timeout(KEYRING_WAIT, call).await {
                Ok(Ok(done)) => done,
                _ => late(word!("keyring-silent")),
            };
            answer(host, done)
        })
    }

    fn look_for_key(&self) -> Task<Message> {
        let Some(host) = self.key_host() else {
            return Task::none();
        };
        self.keyring_task(host, keyring::look, Stored::Failed, Message::KeyStored)
    }

    fn save_key(&self, host: String, key: Key) -> Task<Message> {
        self.keyring_task(
            host,
            move |k, h| keyring::save(k, h, &key),
            Stored::Failed,
            Message::KeyStored,
        )
    }

    /// Asks about the key when the address has come to name another host.
    fn look_for_new_host(&mut self) -> Task<Message> {
        let host = self.key_host();
        if self.config.ai_tool != AiTool::Api || host == self.asked_host {
            return Task::none();
        }
        self.asked_host = host;
        self.look_for_key()
    }

    /// A toast with Undo, which `undo` makes the message of.
    fn say_undoable(
        &mut self,
        text: String,
        undo: fn(widget::ToastId) -> Message,
    ) -> Task<Message> {
        let toast = widget::Toast::new(text)
            .action(word!("undo"), undo)
            .duration(TOAST_FOR);
        self.toasts.push(toast).map(cosmic::Action::App)
    }

    fn refresh_labels(&mut self) {
        self.tools = tool_options(&self.found, &self.config.ai_tool);
        self.tool_labels = self.tools.iter().map(|(_, l)| l.clone()).collect();
        self.keep_labels = keep_options(self.config.clipboard_keep_days)
            .into_iter()
            .map(keep_label)
            .collect();
    }
}

impl Application for Settings {
    type Executor = executor::Default;
    type Flags = bool;
    type Message = Message;
    const APP_ID: &'static str = "dev.kuiperbelt.Sextant.settings";

    fn core(&self) -> &Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, open_about: bool) -> (Self, Task<Message>) {
        core.set_header_title(word!("settings-title"));
        let mut app = Settings {
            core,
            opening: Default::default(),
            config: Config::load(),
            handle: crate::config::handle(),
            found: Found::quick(),
            tools: Vec::new(),
            tool_labels: Vec::new(),
            keep_labels: Vec::new(),
            check: None,
            cleared: None,
            key_text: String::new(),
            key_shown: false,
            adding_key: false,
            asked_host: None,
            key_stored: None,
            removed_key: None,
            toasts: widget::Toasts::new(Message::CloseToast),
            searchable: Vec::new(),
            super_state: superkey::state(&superkey::config_home()),
            super_error: None,
            about: about(),
            scrolled: AbsoluteOffset::default(),
        };
        app.core.set_show_context(open_about);
        app.refresh_labels();
        let title = match app.core.main_window_id() {
            Some(id) => app.set_window_title(word!("settings-title"), id),
            None => Task::none(),
        };
        let probe = cosmic::task::future(async { Message::Found(Found::probe().await) });
        let key = app.look_for_new_host();
        let apps = cosmic::task::future(async {
            let apps = tokio::task::spawn_blocking(app_search::installed).await;
            Message::SearchableApps(apps.unwrap_or_default())
        });
        (app, Task::batch([title, probe, key, apps]))
    }

    fn on_window_resize(&mut self, id: window::Id, width: f32, _: f32) {
        if self.core.main_window_id() == Some(id) {
            self.core.window.context_is_overlay = !drawer_beside(width, self.core.scale_factor());
            // Brings the toolkit's own narrow-window flag up to date.
            self.core.set_show_context(self.core.show_context());
        }
    }

    /// Asked for only while the drawer is on screen.
    fn context_drawer(&self) -> ContextDrawer<'_, Message> {
        widget::context_drawer(
            widget::about(&self.about, |url| Message::OpenUrl(url.to_owned())),
            Message::ToggleAbout,
        )
    }

    fn on_escape(&mut self) -> Task<Message> {
        // The top thing only: the drawer, else the open key box.
        if self.core.show_context() {
            self.core.set_show_context(false);
        } else {
            self.close_key_box();
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        self.core()
            .watch_config::<Config>(crate::config::ID)
            .map(|u| Message::Saved(Box::new(u.config)))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Saved(config) => {
                self.config = *config;
                self.refresh_labels();
                return self.look_for_new_host();
            }
            Message::Tool(i) => {
                if let Some((tool, _)) = self.tools.get(i).cloned() {
                    self.check = None;
                    // A model saved before models were kept per tool goes with
                    // the tool it was chosen with.
                    let models = self.config.models_migrated(&self.found);
                    self.save(|c, h| c.set_ai_models(h, models));
                    self.save(|c, h| c.set_ai_model(h, String::new()));
                    self.close_key_box();
                    // An "Ask AI" switched off among the results is on again with a tool.
                    let mut on = self.config.clone();
                    on.set_provider(ProviderId::Ai, true);
                    let off = on.providers_off;
                    self.save(|c, h| c.set_providers_off(h, off));
                    self.save(|c, h| c.set_ai_tool(h, tool));
                    self.refresh_labels();
                    return self.look_for_new_host();
                }
            }
            Message::Model(m) => {
                if let Some(key) = self.config.model_key(&self.found) {
                    let models = self.config.models_with(&self.found, &key, &m);
                    self.save(|c, h| c.set_ai_models(h, models));
                    self.save(|c, h| c.set_ai_model(h, String::new()));
                }
            }
            Message::OllamaModel(i) => {
                if let Some(m) = self.found.models.get(i).cloned() {
                    self.save(|c, h| c.set_ai_ollama_model(h, m));
                }
            }
            Message::ApiKind(i) => {
                if let Some(kind) = Kind::ALL.get(i) {
                    self.check = None;
                    self.save(|c, h| c.set_ai_api_kind(h, kind.id().to_string()));
                    return self.look_for_new_host();
                }
            }
            Message::ApiAddress(a) => {
                self.check = None;
                self.close_key_box();
                self.save(|c, h| c.set_ai_api_address(h, a));
                return self.look_for_new_host();
            }
            Message::ApiModel(m) => {
                self.check = None;
                self.save(|c, h| c.set_ai_api_model(h, m));
            }
            Message::AddKey => {
                self.adding_key = true;
                return widget::text_input::focus(key_field());
            }
            Message::KeyText(t) => self.key_text = t,
            Message::KeyShown => self.key_shown = !self.key_shown,
            Message::SaveKey => {
                let (Some(host), Some(key)) = (self.key_host(), Key::new(&self.key_text)) else {
                    return Task::none();
                };
                self.close_key_box();
                return self.save_key(host, key);
            }
            Message::RemoveKey => {
                let Some(host) = self.key_host() else {
                    return Task::none();
                };
                return self.keyring_task(host, keyring::take_out, Err, Message::KeyRemoved);
            }
            Message::KeyStored(host, stored) => self.key_stored = Some((host, stored)),
            Message::KeyRemoved(host, Ok(key)) => {
                self.key_stored = Some((host.clone(), Stored::Empty));
                if let Some(key) = key {
                    self.removed_key = Some((host, key));
                    return self.say_undoable(word!("key-removed"), Message::UndoRemoveKey);
                }
            }
            Message::KeyRemoved(host, Err(why)) => {
                self.key_stored = Some((host, Stored::Failed(why)));
            }
            Message::UndoRemoveKey(id) => {
                self.toasts.remove(id);
                if let Some((host, key)) = self.removed_key.take() {
                    return self.save_key(host, key);
                }
            }
            Message::CloseToast(id) => self.toasts.remove(id),
            Message::LookForKey => return self.look_for_key(),
            Message::CustomName(n) => self.save(|c, h| c.set_ai_custom_name(h, n)),
            Message::CustomCommand(t) => {
                self.check = None;
                self.save(|c, h| c.set_ai_custom_command(h, t));
            }
            Message::Found(found) => {
                self.found = found;
                self.refresh_labels();
            }
            Message::Check => {
                self.check = Some(word!("checking"));
                let (config, found) = (self.config.clone(), self.found.clone());
                return cosmic::task::future(async move {
                    Message::Checked(check(config, found).await)
                });
            }
            Message::Checked(line) => self.check = Some(line),
            // One switch: copies are recorded and listed, or neither.
            Message::Recording(on) => {
                let mut listed = self.config.clone();
                listed.set_provider(ProviderId::Clipboard, on);
                let off = listed.providers_off;
                self.save(|c, h| c.set_providers_off(h, off));
                self.save(|c, h| c.set_clipboard_enabled(h, on));
                if on {
                    // A toast saying it is off would be wrong now.
                    self.toasts = widget::Toasts::new(Message::CloseToast);
                } else {
                    let toast = widget::Toast::new(word!("history-off"))
                        .action(word!("delete-old-copies"), Message::DeleteCopies)
                        .duration(OFFER_FOR);
                    return self.toasts.push(toast).map(cosmic::Action::App);
                }
            }
            Message::DeleteCopies(id) => {
                self.toasts.remove(id);
                match send(Command::DeleteCopies) {
                    Ok(()) => {
                        self.cleared = None;
                        return self.say_undoable(word!("old-copies-deleted"), Message::UndoClear);
                    }
                    Err(e) => self.cleared = Some(not_running(&e)),
                }
            }
            Message::Keep(i) => {
                if let Some(&days) = keep_options(self.config.clipboard_keep_days).get(i) {
                    self.save(|c, h| c.set_clipboard_keep_days(h, days));
                    self.refresh_labels();
                }
            }
            Message::ClearHistory => match send(Command::ClearClipboard) {
                Ok(()) => {
                    self.cleared = None;
                    return self.say_undoable(word!("history-cleared"), Message::UndoClear);
                }
                Err(e) => self.cleared = Some(not_running(&e)),
            },
            Message::UndoClear(id) => {
                self.toasts.remove(id);
                if let Err(e) = send(Command::UndoClear) {
                    self.cleared = Some(not_running(&e));
                }
            }
            Message::Suggestions(on) => self.save(|c, h| c.set_suggestions(h, on)),
            Message::HideClutter(on) => self.save(|c, h| c.set_hide_clutter(h, on)),
            Message::Forget => match send(Command::Forget) {
                Ok(()) => {
                    self.cleared = None;
                    return self.say_undoable(word!("cleared"), Message::UndoForget);
                }
                Err(e) => self.cleared = Some(not_running(&e)),
            },
            Message::UndoForget(id) => {
                self.toasts.remove(id);
                if let Err(e) = send(Command::UndoForget) {
                    self.cleared = Some(not_running(&e));
                }
            }
            Message::Provider(id, on) => {
                let mut off = self.config.clone();
                off.set_provider(id, on);
                let list = off.providers_off;
                self.save(|c, h| c.set_providers_off(h, list));
            }
            Message::SearchableApps(apps) => self.searchable = apps,
            Message::SearchApp(id, on) => {
                let without = |list: &[String]| {
                    list.iter()
                        .filter(|a| **a != id)
                        .cloned()
                        .collect::<Vec<_>>()
                };
                let mut apps_on = without(&self.config.apps_on);
                let mut apps_off = without(&self.config.apps_off);
                if on { &mut apps_on } else { &mut apps_off }.push(id.clone());
                self.save(|c, h| c.set_apps_on(h, apps_on));
                self.save(|c, h| c.set_apps_off(h, apps_off));
            }
            Message::SuperKey(take) => {
                let (config, state) = (superkey::config_home(), superkey::state_home());
                let done = if take {
                    superkey::take(&config, &state)
                } else {
                    superkey::give_back(&config, &state)
                };
                if done.is_ok() {
                    superkey::settled(&state);
                }
                if done.is_err() {
                    cosmic_ext_log::error!(
                        "super-key-failed",
                        "The Super key could not be changed"
                    );
                }
                self.super_error = done.err();
                self.super_state = superkey::state(&config);
            }
            Message::ToggleAbout => {
                let show = !self.core.show_context();
                self.core.set_show_context(show);
            }
            Message::Scrolled(to) => self.scrolled = to,
            // A drawer laid over the page rebuilds it at the top.
            Message::PageShown => return scroll_to(PAGE.clone(), self.scrolled.into()),
            Message::OpenUrl(url) => {
                let n = self.opening.hold(url);
                return match self.core.main_window_id() {
                    Some(id) => crate::activation::request(Self::APP_ID, id, n, Message::Token),
                    None => self.update(Message::Token(n, None)),
                };
            }
            Message::Token(n, token) => {
                let Some(url) = self.opening.take(n) else {
                    return Task::none();
                };
                return cosmic::task::future(async move {
                    crate::launch::open(&url, token.as_deref()).await;
                    Message::Opened
                });
            }
            Message::Opened => {}
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let shown = if self.config.provider_enabled(ProviderId::Ai) {
            self.config.ai_tool.clone()
        } else {
            AiTool::Off
        };
        let tool_at = self
            .tools
            .iter()
            .position(|(t, _)| t.normalized() == shown.normalized());
        let default_model = model_hint(match self.backend() {
            Some(Backend::Tool { tool, .. }) => tool.default_model,
            _ => None,
        });
        let mut ai = settings::section()
            .title(word!("ai-section"))
            .add(settings::item(
                word!("answers-from"),
                widget::dropdown(self.tool_labels.clone(), tool_at, Message::Tool),
            ));
        if self.config.ai_tool == AiTool::Ollama {
            let at = self
                .found
                .models
                .iter()
                .position(|m| *m == self.config.ai_ollama_model)
                .or(Some(0).filter(|_| !self.found.models.is_empty()));
            ai = ai.add(
                settings::item::builder(word!("model-row"))
                    .description(word!("models-local"))
                    .control(widget::dropdown(
                        model_labels(&self.found),
                        at,
                        Message::OllamaModel,
                    )),
            );
        } else if self.config.ai_tool == AiTool::Api {
            ai = self.api_rows(ai);
        } else {
            if self.config.ai_tool == AiTool::Custom {
                ai = ai
                    .add(settings::item(
                        word!("name-row"),
                        widget::text_input(word!("custom-name-hint"), &self.config.ai_custom_name)
                            .on_input(Message::CustomName)
                            .width(FIELD_WIDTH),
                    ))
                    .add(
                        settings::item::builder(word!("command-row"))
                            .description(word!("command-example"))
                            .control(
                                widget::text_input(
                                    word!("command-hint"),
                                    &self.config.ai_custom_command,
                                )
                                .on_input(Message::CustomCommand)
                                .width(FIELD_WIDTH),
                            ),
                    );
            }
            if self.config.model_key(&self.found).is_some() {
                ai = ai.add(settings::item(
                    word!("model-row"),
                    widget::text_input(default_model, self.config.model_text(&self.found))
                        .on_input(Message::Model)
                        .width(FIELD_WIDTH),
                ));
            }
        }
        // What Check said takes the title's place, so nothing below moves.
        if self.config.ai_tool != AiTool::Off {
            let says = self.check.clone().unwrap_or_else(|| word!("check-idle"));
            ai =
                ai.add(settings::item::builder(says).control(
                    widget::button::standard(word!("check-button")).on_press(Message::Check),
                ));
        }

        let keep_at = keep_options(self.config.clipboard_keep_days)
            .iter()
            .position(|&d| d == self.config.clipboard_keep_days);
        let mut clipboard = settings::section()
            .title(word!("clipboard-section"))
            .add(settings::item::builder(word!("clipboard-history")).toggler(
                self.config.clipboard_enabled
                    && self.config.provider_enabled(ProviderId::Clipboard),
                Message::Recording,
            ))
            .add(settings::item(
                word!("keep-for"),
                widget::dropdown(self.keep_labels.clone(), keep_at, Message::Keep),
            ))
            .add(
                settings::item::builder(word!("clear-history"))
                    .description(word!("clear-history-note"))
                    .control(
                        widget::button::standard(word!("clear")).on_press(Message::ClearHistory),
                    ),
            );
        if let Some(line) = &self.cleared {
            clipboard = clipboard.add(widget::text::caption(line.clone()));
        }

        let start = settings::section()
            .title(word!("before-section"))
            .add(
                settings::item::builder(word!("suggestions"))
                    .toggler(self.config.suggestions, Message::Suggestions),
            )
            .add(
                settings::item::builder(word!("hide-clutter"))
                    .toggler(self.config.hide_clutter, Message::HideClutter),
            )
            .add(
                settings::item::builder(word!("remembers"))
                    .description(word!("remembers-note"))
                    .control(widget::button::standard(word!("clear")).on_press(Message::Forget)),
            );

        let mut results = settings::section().title(word!("results-section"));
        // The clipboard and Ask AI have their switches above.
        for &id in TOGGLEABLE
            .iter()
            .filter(|id| !matches!(id, ProviderId::Clipboard | ProviderId::Ai))
        {
            results = results.add(
                settings::item::builder(kind_label(id))
                    .toggler(self.config.provider_enabled(id), move |on| {
                        Message::Provider(id, on)
                    }),
            );
        }

        let mut in_apps = settings::section()
            .title(word!("apps-search-title"))
            .add(widget::text::caption(word!("apps-search-note")));
        for app in &self.searchable {
            let on = app.on(&self.config.apps_on, &self.config.apps_off);
            let id = app.id.clone();
            in_apps = in_apps.add(
                settings::item::builder(app.name)
                    .toggler(on, move |on| Message::SearchApp(id.clone(), on)),
            );
        }

        let ours = self.super_state == superkey::State::Ours;
        let unreadable = self.super_state == superkey::State::Unreadable;
        let mut row = settings::item::builder(word!("super-row"));
        if unreadable {
            row = row.description(word!("super-unreadable"));
        }
        let mut key = settings::section()
            .title(word!("opening-section"))
            .add(row.toggler_maybe(ours, (!unreadable).then_some(Message::SuperKey)));
        if self.super_error.is_some() {
            key = key.add(widget::text::caption(word!("super-error")));
        }

        let mut sections = vec![
            key.into(),
            ai.into(),
            clipboard.into(),
            start.into(),
            results.into(),
        ];
        if !self.searchable.is_empty() {
            sections.push(in_apps.into());
        }
        sections.push(about_entry());
        let page = settings::view_column(sections).max_width(PAGE_WIDTH);
        let page = sensor(
            widget::container(page)
                .padding([
                    0,
                    cosmic::theme::spacing().space_s,
                    cosmic::theme::spacing().space_s,
                    cosmic::theme::spacing().space_s,
                ])
                .center_x(Length::Fill),
        )
        .on_show(|_| Message::PageShown);
        let page = widget::container(
            widget::scrollable(page)
                .id(PAGE.clone())
                .on_scroll(|v| Message::Scrolled(v.absolute_offset())),
        )
        .width(Length::Fill)
        .height(Length::Fill);
        widget::toaster(&self.toasts, page)
    }
}

impl Settings {
    fn close_key_box(&mut self) {
        self.adding_key = false;
        self.key_shown = false;
        self.key_text.clear();
    }
}

fn key_field() -> widget::Id {
    widget::Id::new("api-key")
}

/// The last row of the page: opens and closes the About drawer.
fn about_entry<'a>() -> Element<'a, Message> {
    settings::section()
        .add(
            widget::list::button(widget::text::body(fl!("about-row", name = NAME)))
                .on_press(Message::ToggleAbout),
        )
        .into()
}
