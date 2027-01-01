## Actions: the row's name and the line under it

action-settings = Sextant Settings
action-settings-note = Sextant · AI, clipboard, results, Super key
action-clipboard-history = Clipboard history
action-clipboard-history-note = Sextant
action-clear-clipboard = Clear Clipboard History
action-clear-clipboard-note = Sextant · pinned entries stay
action-super-take = Use Sextant for the Super Key
action-super-take-note = Sextant · Super opens COSMIC Launcher now
action-super-give-back = Give the Super Key Back to COSMIC Launcher
action-super-give-back-note = Sextant · Super opens Sextant now
action-lock = Lock Screen
action-suspend = Sleep
action-log-out = Log Out…
action-restart = Restart…
action-shut-down = Shut Down…
action-firmware-setup = Restart to Firmware Setup…
action-system-note = System
action-system-asks-note = System · asks first
action-dark-mode = Toggle Dark Mode
action-dark-mode-note = Appearance
action-do-not-disturb = Toggle Do Not Disturb
action-do-not-disturb-note = Notifications
action-screenshot = Take Screenshot
action-open-trash = Trash
action-open-trash-note = Files
action-empty-trash = Empty Trash
action-empty-trash-note = Files · deletes what is in it for good

## COSMIC Settings pages

page-row = { $page } Settings
page-row-note = COSMIC Settings
page-accessibility = Accessibility
page-about = About
page-appearance = Appearance
page-applications = Applications
page-bluetooth = Bluetooth
page-date-time = Date & Time
page-default-apps = Default Applications
page-desktop = Desktop
page-displays = Displays
page-dock = Dock
page-input = Input Devices
page-keyboard = Keyboard
page-mouse = Mouse
page-network = Network
page-os-updates = OS Updates
page-panel = Panel
page-power = Power
page-region-language = Region & Language
page-sound = Sound
page-startup-apps = Startup Applications
page-system = System & Accounts
page-touchpad = Touchpad
page-users = Users
page-vpn = VPN
page-wallpaper = Wallpaper
page-window-management = Window Management
page-wired = Wired
page-wireless = Wi-Fi
page-workspaces = Workspaces

## Commands in two steps: the row, its other names, and the words that start one line

command-note = Command
command-kill = Kill…
command-kill-keywords = kill, force quit, end task, stop
command-quit = Quit…
command-quit-keywords = quit, close, exit
command-remind = Remind me…
command-remind-keywords = remind, remind me, reminder, task, todo
command-remind-words = remind
command-remind-words-alone = remind me to, remind me
command-note-new = Note…
command-note-keywords = note, jot, write down, memo
command-note-words = note
command-sound = Sound output…
command-sound-keywords = sound, audio, output, speakers, headphones

step-app-question = Which app?
step-kill-line = Force quit an app
step-quit-line = Quit an app
step-kill-none = No matching app to force quit
step-quit-none = No matching app to quit
step-remind-question = Remind you of what, and when?
step-remind-line = Remind me
step-note-question = What is the note?
step-note-line = Note
step-sound-question = Which output?
step-sound-line = Sound output
step-sound-none = No matching sound output

reminder-new = New reminder
reminder-high = High priority
reminder-medium = Medium priority
reminder-low = Low priority
reminder-flagged = Flagged
reminder-failed = The reminder was not added
reminder-late = Listastic did not answer. The reminder may have been added
note-save = Save as a note
note-failed = The note was not saved
note-late = Jotmark did not answer. The note may have been saved
sound-current = Current
sound-failed = The sound output was not changed
saving = Saving…

## Other rows of the launcher

ask-setup = Set up Ask AI…
recent-search = Recent search
sign-in-title = Contacts and calendar can't sync
sign-in-note = { $accounts } needs signing in again, with every permission allowed · Enter opens Online Accounts
no-rates = No exchange rates yet
no-rates-note = Needs the internet once
confirm-delete = Delete
confirm-cancel = Cancel
confirm-count =
    { $count ->
        [one] Delete 1 item for good?
       *[other] Delete { $count } items for good?
    }
confirm-all = Delete everything in the trash for good?
default-app = Default app
open-target = Open { $name }
window-note = { $app } · open window
window-name = Window

example-calculate = Calculate
example-units = Convert units
example-money = Convert money
example-time = Time somewhere else
example-quit = Quit a program
example-command = Run a command
example-files = Search files only
example-ask = Ask AI
example-github = Search GitHub
example-youtube = Search YouTube

command-run = Run in a terminal
command-run-private = Run in a terminal · not kept
command-again = Run again

## Web search

quoted = “{ $text }”
web-own-title = Search the web for “{ $query }”
web-own-head = Search the web
web-site-title = Search { $site } for “{ $query }”
web-site-head = Search { $site }
web-opens = Opens in your browser
web-opens-in = Opens in { $browser }
web-ask-note = { $quoted } · sent only when you press Enter

## Answers

answer-rates = European Central Bank rates from { $date }
answer-conversion = Unit conversion
answer-calculation = Calculation

## Section headings, chips and kinds

section-apps = Apps
section-windows = Windows
section-actions = Actions
section-files = Files
section-clipboard = Clipboard
section-people = People
section-events = Events
section-commands = Commands
section-quit = Quit
section-force-quit = Force quit
section-web = Web
section-examples = Examples
files-some = { $label } · { $listed } of { $found }
files-some-or-more = { $label } · { $listed } of { $found }+
chip-all = All

## What Enter does, and the pane's actions

enter-open = Open
enter-copy = Copy
enter-switch = Switch
enter-run = Run
enter-quit = Quit
enter-force-quit = Force quit
enter-search = Search
enter-ask = Ask
enter-try = Try
enter-write = Write email
enter-add = Add
enter-save = Save
enter-use = Use
enter-hint = ↵ { $action }
pane-remove-from-list = Remove from list
pane-open-folder = Open folder
pane-open-with = Open with…
pane-preview = Preview
pane-pin = Pin or unpin
pane-delete = Delete
pane-run-quietly = Run without a terminal
pane-remove = Remove

## The preview pane's facts

fact-opened = Opened
fact-once = once
fact-times = { $count } times
fact-kind = Kind
fact-folder = Folder
fact-size = Size
fact-modified = Modified
fact-type = Type
fact-source = Source
fact-email = Email
fact-phone = Phone
source-system = System package
source-local = Installed locally
date-today = Today
date-tomorrow = Tomorrow
date-yesterday = Yesterday
event-all-day = { $range }, All day

## The panel

search-apps-hint = Search apps…
search-hint = Search, or type ? for examples
super-opens-sextant = Super opens Sextant
super-opens-launcher = Super opens COSMIC Launcher
super-failed = Could not change the Super key
trash-empty = The trash is empty
undo = Undo
turn-on = Turn on
escape-back = Esc goes back
open-with-title = Open { $file } with
open-with-none = No matching app opens { $file }
ask-nothing-sent = Nothing is sent until you press Enter.
note-none = No results
note-nothing-copied = Nothing copied yet
note-no-recent = No recent files
note-apps-off = Apps is off
note-files-off = Files is off
note-actions-off = Actions is off
note-clipboard-off = Clipboard history is off
note-contacts-off = Contacts is off
note-calendar-off = Calendar is off
note-web-off = Web search is off
note-kind-off = This kind is off
removed-history = History cleared
removed-one = Deleted
removed-many = { $count } deleted

## Clipboard rows

clip-note = Copied { $when } · { $what }
clip-pinned = Pinned · { $rest }
clip-characters =
    { $count ->
        [one] 1 character
       *[other] { $count } characters
    }
clip-lines =
    { $count ->
        [one] 1 line
       *[other] { $count } lines
    }
clip-files =
    { $count ->
        [one] 1 file
       *[other] { $count } files
    }
clip-image = Image
clip-image-size = Image { $width }×{ $height }
clip-more = +{ $count } more
ago-now = just now
ago-minutes = { $count } min ago
ago-hours = { $count } h ago
ago-days = { $count } d ago

## Quitting programs

force-quit-row = Force quit { $name }
program-copies =
    { $count ->
        [one] 1 copy
       *[other] { $count } copies
    }
program-processes =
    { $count ->
        [one] 1 process
       *[other] { $count } processes
    }
program-windows =
    { $count ->
        [one] 1 window
       *[other] { $count } windows
    }
program-ends =
    { $count ->
        [one] ends 1 process
       *[other] ends { $count } processes
    }
program-ends-unasked = ends without asking
program-loses-work = unsaved work is lost
card-still-open = { $name } is still open
card-click = Click to show it
card-still-running = { $name } is still running
card-not-asked = { $name } was not asked to quit
card-loses = Force quit loses unsaved work.
force-quit-button = Force quit
force-quit-failed = Could not force quit { $name }

## Notifications and things that did not work

did-not-open = { $name } didn't open
the-terminal = The terminal
name-settings = Settings
name-files = Files
trash-failed = Couldn't empty the trash
link-failed = Couldn't open the link
mail-failed = Couldn't open a new email
open-failed = Couldn't open { $name }
terminal-failed = Could not open a terminal
command-failed = Command failed, { $how }
ended-exit = exit { $code }
ended-signal = signal { $signal }
ended-unknown = no exit code
notify-show = Show
flatpak-broken = Some apps can’t start right now. Log out and back in to fix it.

## The Super key

super-question = Open Sextant with the Super key?
super-question-body = Click to choose
super-open-settings = Open Settings
super-use = Use Super
super-not-now = Not now
shortcuts-format = the shortcuts file has a format Sextant doesn't edit

## Ask AI

ask-title = Ask { $name }: “{ $question }”
ask-title-local = Ask { $name }, on this computer: “{ $question }”
ask-title-at = Ask { $name } at { $host }: “{ $question }”
ask-head = Ask { $name }
ask-head-local = Ask { $name }, on this computer
ask-head-at = Ask { $name } at { $host }
ask-the-service = the service
ask-answers-with = Answers with { $program }; nothing is sent until you press Enter
ask-runs-here = Runs on this computer; sent only when you press Enter
ask-sent-to = Sent to { $host } when you press Enter
ask-failed = Couldn’t get an answer: { $error }
ask-stopped = Stopped: { $error }
ask-thinking = Thinking…
ask-no-answer = No answer came back.
ask-open-settings = Open Settings
ask-hint-copy = Enter copies the answer · Escape goes back
ask-hint-back = Escape goes back
ask-asked = Asked: { $question }
ask-cut = (The answer was cut off at the length limit.)
ask-too-long = The answer was too long.
ask-question-too-long = The question is too long for { $name }.
ask-bad-character = The question has a character { $name } cannot take.
ask-could-not-start = could not start { $name }: { $error }
ask-tool-error = { $name } stopped with an error.
ask-not-sent = The question could not be sent.
ask-disk-full = The question could not be sent. The disk is full.
ask-request-failed = the request failed
try-missing = { $program } is not installed, or needs its full path.
try-timeout = No answer: { $program } did not finish within { $seconds } seconds.
try-error = No answer: { $error }
try-nothing = No answer: { $program } ran but printed nothing.
try-works = Works: { $program } answered “{ $answer }”

custom-quote = A quotation mark is missing.
custom-empty = Type a program to run.
custom-prompt-first = Put the program’s name first, not {"{"}prompt{"}"}.
custom-full-path = Use the full path of { $program }, starting with /.

api-bad-address = The service’s address is not valid. Use https://, or http:// for this computer.
api-needs-https = The service’s address must start with https:// (http:// works only for this computer).
api-key-refused = The service did not accept the key. Check it in Settings.
api-not-found = The service did not find that address or model. Check both in Settings.
api-allowance = Too many questions, or your allowance is used up. Try again later.
api-question-refused = The service did not accept the question. Check the model name in Settings.
api-moved = The service has moved. Use its new address.
api-problem = The service had a problem. Try again later.
api-no-key = No API key is saved for { $host }. Add it in Settings.
api-error = The service reported an error while answering.
api-busy = The service is too busy. Try again later.
api-rate = Too many questions. Try again later.
api-unknown-host = Could not find { $host }. Check the address and the network.
api-no-connection = Could not connect to { $host }. Check the address and the network.
api-timeout = { $host } stopped answering.
api-insecure = Could not make a secure connection to { $host }.
api-request-failed = The request to { $host } failed.
api-no-model = No model name is set. Add one in Settings.
api-incomplete = The service stopped before the answer was complete.
keyring-silent = Saved passwords did not answer. Try again.

ollama-not-running = Ollama is not running on this computer.
ollama-silent = Ollama stopped answering.
ollama-incomplete = Ollama stopped before the answer was complete.
ollama-status = Ollama answered with status { $status }.

keyring-absent = Saved passwords are not available, so the key can’t be read or saved.
keyring-locked = Saved passwords are locked. Unlock them, then try again.
keyring-no-default = There is no place to save the key: this computer has no default keyring. Make one in Passwords and Keys.
keyring-failed = Saved passwords did not answer as expected. Try again.

## Settings

settings-title = Sextant Settings
about-comment = Keyboard launcher for the COSMIC™ desktop
about-source = Source code
about-feedback = Send feedback
about-row = About { $name }…
settings-model-default = Default: { $model }
settings-optional = Optional
tool-auto-none = Automatic: none found
tool-auto = Automatic (first installed)
tool-ollama = Ollama (on this computer)
tool-api = An online service, with your own key
tool-custom = Another command
tool-off = Off
tool-not-installed = { $name } (not installed)
tool-ollama-not-running = Ollama (not running)
tool-unknown = Unknown tool
api-kind-openai = OpenAI-compatible
keep-forever = Forever
keep-days =
    { $count ->
        [one] 1 day
       *[other] { $count } days
    }
check-silent = { $program } did not answer within { $seconds } s
check-not-started = { $program } could not be started.
check-works = { $program }: works
check-says = { $program }: { $line }
check-stopped = { $program } stopped with an error.
check-no-tool = No AI tool is selected or installed.
check-no-ollama = Ollama is not running on this computer, or has no models.
check-no-model = Set the model first.
check-ollama =
    { $count ->
        [one] Ollama is running with 1 model; using { $model }
       *[other] Ollama is running with { $count } models; using { $model }
    }
not-running = Sextant is not running. Open it, then try again.
api-row = API
address-row = Address
model-row = Model
model-name-hint = Model name
key-row = API key
key-hint = Paste the key
save = Save
remove = Remove
key-saved = Saved
key-none = None
add = Add…
key-removed = API key removed
history-off = Clipboard history is off
delete-old-copies = Delete old copies
old-copies-deleted = Old copies deleted
history-cleared = History cleared
cleared = Cleared
checking = Checking…
ai-section = AI
answers-from = Answers from
models-local = Models on this computer only.
name-row = Name
custom-name-hint = Shown as “Ask NAME”
command-row = Command
command-example = Example: llm -m {"{"}model{"}"} {"{"}prompt{"}"}
command-hint = program --flag {"{"}prompt{"}"}
check-idle = Check the tool runs
check-button = Check
clipboard-section = Clipboard
clipboard-history = Clipboard history
keep-for = Keep for
clear-history = Clear history
clear-history-note = Copies and commands run with >.
clear = Clear
before-section = Before you type
suggestions = Suggestions before you type
hide-clutter = Leave out temporary and build files
remembers = What Sextant remembers
remembers-note = Searches and what you picked.
results-section = Results
kind-windows = Windows
kind-files = Files
kind-contacts = Contacts
kind-calendar = Calendar events
kind-answers = Answers
kind-actions = Actions and COSMIC Settings pages
kind-web = Web search
kind-clipboard = Clipboard history
kind-ai = Ask AI
apps-search-title = Search in apps
apps-search-note = What you type is passed to the apps that are on.
super-row = Super key opens Sextant
super-unreadable = Sextant can’t change this key. Set it in COSMIC Settings, under Keyboard.
opening-section = Opening Sextant
super-error = The key could not be changed. Set it in COSMIC Settings, under Keyboard.
