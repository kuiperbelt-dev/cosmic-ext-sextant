<img src="https://raw.githubusercontent.com/kuiperbelt-dev/cosmic-ext-sextant/main/res/dev.kuiperbelt.Sextant.svg" alt="" width="96" align="right">

# Sextant

A search box on steroids for your desktop. Find and open apps, windows and files, search the web and your clipboard history, do math, run commands, or ask your AI a question.

[Manual](https://kuiperbelt.dev/sextant/manual/) · [kuiperbelt.dev/sextant](https://kuiperbelt.dev/sextant/) · [What's new](https://github.com/kuiperbelt-dev/cosmic-ext-sextant/blob/main/CHANGELOG.md)

![Search results for "lake": an open window, an app and files, with the selected photo in the preview pane](https://raw.githubusercontent.com/kuiperbelt-dev/cosmic-ext-sextant/main/docs/images/launcher.png)

It replaces COSMIC's launcher on the Super key, if you want it to. If you have accounts in GNOME Online Accounts, your contacts and calendar events come up too. So do matches from apps that answer desktop searches, such as your reminders in Listastic.

## Install

For Pop!_OS, Ubuntu 24.04 or newer, Debian 13, and Fedora 44 and 45, on 64-bit Intel and AMD processors. Sextant needs COSMIC.

On Pop!_OS, Ubuntu and Debian, add my package source once, and you get updates with the rest of your system:

```sh
wget https://apt.kuiperbelt.dev/kuiperbelt-archive.deb
sudo apt install ./kuiperbelt-archive.deb
sudo apt update
sudo apt install cosmic-ext-sextant
```

After that all my apps are in COSMIC Store too.

On Fedora:

```sh
sudo curl -Lo /etc/yum.repos.d/kuiperbelt.repo \
  https://dnf.kuiperbelt.dev/kuiperbelt.repo
sudo dnf install cosmic-ext-sextant
```

To install without the package source, download the `.deb` from the [releases page](https://github.com/kuiperbelt-dev/cosmic-ext-sextant/releases), open a terminal in that folder and run `sudo apt install ./cosmic-ext-sextant_*_amd64.deb`. The Fedora `.rpm` is on the same page.

For file previews with Alt+Space, install [Previewer](https://github.com/kuiperbelt-dev/cosmic-ext-previewer) as well.

## First steps

Open Sextant from the app library and press Enter on **Use Sextant for the Super Key**. From then on Super opens it. If you'd rather keep Super as it is, add a shortcut in COSMIC Settings with the command `cosmic-ext-sextant toggle`.

| Type | Get |
|---|---|
| `fire` | Firefox, or its window if it's open |
| `lake` | Files and folders with "lake" in the name |
| `5 miles in km`, `100 usd to eur`, `usd to eur`, `3pm pst in london` | The answer. Enter copies it |
| `bluetooth`, `dark`, `restart` | A Settings page, dark mode on or off, a restart |
| `gh wayland` | A GitHub search. `g`, `w`, `yt` and `maps` search Google, Wikipedia, YouTube and Google Maps |
| `> df -h` | The command, run in your terminal |
| `quit firefox`, `kill firefox` | Firefox closed, or forced to |
| `kill`, `remind`, `note`, `sound`, then Enter | A command that asks for the rest: which app, what reminder, which output |
| `/ask why is the sky blue` | An answer from your AI |

Ctrl+4 lists what you copied earlier. Ctrl+Enter shows a file in its folder, and Ctrl+Shift+O opens it in another app. Type `?` for more examples.

### Asking an AI

Sextant has no AI of its own. It uses the first tool it finds on your computer, or you choose one in its settings (type `sextant settings`):

- a command-line tool you're already signed in to: Claude, Codex, Gemini, Grok, Qwen Code, GitHub Copilot or Mistral Vibe
- Ollama on your own computer
- your own API key, for Anthropic or a service that works like OpenAI's. It's never used unless you choose it
- any other command

[Ask AI tools](https://github.com/kuiperbelt-dev/cosmic-ext-sextant/blob/main/docs/ASK-AI.md) says how each tool is held back from doing more than answering, and what it can still do.

## Known limits

- It searches file names in your home folder, not what's inside the files.
- `quit` and `kill` act on every running copy of a program.
- There's no Flatpak. COSMIC doesn't let sandboxed apps do what a launcher has to do.
- English only.

## Privacy and files

Sextant doesn't collect anything. It downloads the European Central Bank's exchange rates, and nothing you type goes along. Switch **Answers** off in the settings to stop that. A question to an AI is sent when you press Enter, not while you type, and only to the tool or service set in the settings.

Copies are kept for 30 days unless you change that or pin them. What a password manager marks as secret is never recorded.

| Where | What |
|---|---|
| `~/.config/cosmic/dev.kuiperbelt.Sextant/` | Settings |
| `~/.local/share/cosmic-ext-sextant/clipboard/` | Clipboard history |
| `~/.local/state/cosmic-ext-sextant/` | Earlier searches and commands, and what you pick often |
| `~/.cache/cosmic-ext-sextant/` | Exchange rates |

An API key is kept in your keyring. If you remove Sextant, Super opens the launcher you had before.

## Build it yourself

You need a current stable [Rust](https://rustup.rs) and these packages:

```sh
sudo apt install build-essential just pkg-config libxkbcommon-dev libwayland-dev
git clone https://github.com/kuiperbelt-dev/cosmic-ext-sextant
cd cosmic-ext-sextant
just build-release
sudo just install
```

## Feedback and contributing

My apps don't phone home, so I only know what you tell me. What broke, what's missing, what gets on your nerves? [Send feedback](https://kuiperbelt.dev/feedback/) or open an [issue](https://github.com/kuiperbelt-dev/cosmic-ext-sextant/issues). Tell me if you like something, too.

If you like to tinker, it's all here. Take Sextant apart, build your own version, send me a pull request. [docs/DESIGN.md](https://github.com/kuiperbelt-dev/cosmic-ext-sextant/blob/main/docs/DESIGN.md) explains how it works inside.

## License

[GPL-3.0-or-later](https://github.com/kuiperbelt-dev/cosmic-ext-sextant/blob/main/LICENSE). The package includes some GPL-3.0-only code from COSMIC, so the package as a whole is GPL-3.0. [THIRD-PARTY-LICENSES.md](https://github.com/kuiperbelt-dev/cosmic-ext-sextant/blob/main/THIRD-PARTY-LICENSES.md) lists everything built into it.

COSMIC is a trademark of System76, Inc. Sextant is an independent project and is not affiliated with or endorsed by System76.

This project was written with substantial help from AI coding tools, and reviewed and tested by a human.
