# Sextant manual

Sextant is a launcher for the COSMIC desktop. You press a key, type a few letters, and press Enter. It opens apps and files, switches to open windows, runs system actions and commands, does quick math and conversions, keeps a history of what you copy, and can pass a question to an AI tool.

This manual covers using it. For installing, building, and the details of what Sextant stores and sends, see the [README](../README.md).

## Contents

- [Opening Sextant](#opening-sextant)
- [The window](#the-window)
- [Apps and windows](#apps-and-windows)
- [Commands](#commands)
- [Files and folders](#files-and-folders)
- [Answers: math, units, money and time](#answers-math-units-money-and-time)
- [Clipboard history](#clipboard-history)
- [System actions and Settings pages](#system-actions-and-settings-pages)
- [Quitting programs](#quitting-programs)
- [Running terminal commands](#running-terminal-commands)
- [Searching the web](#searching-the-web)
- [Asking an AI](#asking-an-ai)
- [Contacts and calendar](#contacts-and-calendar)
- [Search in apps](#search-in-apps)
- [Narrowing a search](#narrowing-a-search)
- [Settings](#settings)
- [Keyboard reference](#keyboard-reference)
- [Command line](#command-line)
- [Troubleshooting](#troubleshooting)

## Opening Sextant

Sextant runs a small service in the background from the moment you log in, so the window appears as soon as you press the key.

**With the Super key.** The first time the service starts, a notification asks whether Super should open Sextant. Click it to open Settings, where the switch is. The first few times Sextant opens, its first row is **Use Sextant for the Super Key**: press Enter, and Ctrl + Z takes it back. Later, type `super` to find the same row.

![Typing `super` finds the row that gives Super to Sextant.](images/manual/super.webp)

**With a key of your own.** To leave Super on COSMIC’s launcher, open COSMIC Settings, then Input Devices, Keyboard, Keyboard Shortcuts, Custom Shortcuts. Add a shortcut with the command `cosmic-ext-sextant toggle` and a free key, such as Super + Space.

**From a terminal.** `cosmic-ext-sextant toggle` opens it, and closes it if it is open.

To give Super back to COSMIC’s launcher, type `super` and press Enter on **Give the Super Key Back to COSMIC Launcher**, or switch it off in [Settings](#settings).

## The window

The window has a search box, a list of results, and a preview pane on the right.

- Results are grouped by kind: apps, windows, files, actions, and so on.
- The right edge of each row says what Enter does: Open, Switch, Run, Copy, Search or Ask.
- The preview pane shows more about the selected row: a file’s picture and details, the full text of a clipboard entry, an answer in large type. The keys that work on that row are listed under it, and you can click them.
- Things you pick often rise toward the top.

![A file selected. The pane lists the keys for it.](images/manual/files.webp)

Type `?` to see the commands and some examples of what you can type.

Press Escape or click outside the window to close it. The service keeps running.

**An empty search box** shows the apps and actions you use most, recent searches and recent files. Delete takes a search off the list. Press Up to bring back earlier searches, one at a time.

**Typos.** Search forgives one wrong, extra, missing or swapped letter in a word of four or more letters, as long as the first letter is right (or the first two are swapped). Anything that matches what you typed comes first. Words with digits must be exact, and files are searched this way only when no file matches as typed.

## Apps and windows

Type part of an app’s name. `fire` finds Firefox, `term` finds the terminal. Enter starts the app.

![Apps first, then actions and files. The pictures use made-up apps.](images/manual/launcher.webp)

Open windows appear as results too, matched by their title and their app. Enter switches to that window, on whatever workspace it is on.

## Commands

A command does one thing and asks for the rest. Type part of its name, press Enter or Tab, and answer the question. Escape, or Backspace in the empty box, goes back to your search. Type `?` to see the commands.

![Typing ? lists the commands, then things you can type.](images/manual/commands.webp)

| Command | Asks | Enter |
|---|---|---|
| **Kill…** | Which app? | Forces it to quit. Unsaved work is lost |
| **Quit…** | Which app? | Closes it the normal way |
| **Remind me…** | What, and when? | Adds the reminder to Listastic |
| **Note…** | What is the note? | Saves it as a note in Jotmark |
| **Sound output…** | Which output? | Makes it the one in use. The current one is marked |

![Remind me… shows the day, time and list before you add the reminder.](images/manual/remind.webp)

![Sound output… lists the outputs, with the one in use first.](images/manual/sound.webp)

You can also type it all in one line: `kill fire`, `quit firefox`, `remind me call anna tomorrow 3pm`, `remind me to call anna` or `note buy milk`, then Enter. A line starting with `note` or `remind` also lists the apps, actions and files that match the whole line. It is not sent to web search, AI or app search.

In **Remind me…**, the row shows the title, day, time and list as Listastic reads them. If a reminder or note can’t be saved, Sextant says so. If the app does not answer within 5 seconds, it may still have been saved.

Text you typed in **Note…** or **Remind me…** and did not save comes back, selected, when you open that command again within a minute.

A command is listed only when what it uses is installed: **Remind me…** needs Listastic, **Note…** needs a Jotmark that has `add`, and **Sound output…** needs PipeWire’s `pw-dump` and `wpctl`.

What you save as a reminder or a note is not kept in your earlier searches or in the log. If you open an app or a file from a one-line `note` or `remind`, the line is kept as any search.

## Files and folders

Type part of a file or folder name. Sextant searches the names of the files and folders in your home folder. It does not search inside files, and it leaves out hidden files and folders, build output and caches.

- Enter opens the file in its default app.
- Ctrl + Enter opens the folder that holds it.
- Ctrl + Shift + O lets you choose the app. The apps for that kind of file come first, the default at the top. Type to find any other installed app. Escape goes back.
- Alt + Space previews the file without opening it, if [cosmic-ext-previewer](https://github.com/kuiperbelt-dev/cosmic-ext-previewer) is installed. Sextant closes and the preview opens. If you gave the previewer a different key, that key does it.

![The apps that open a text file. The default is first.](images/manual/openwith.webp)

Right after login, Sextant builds its list of your files in the background. Until that finishes, it asks `plocate` instead, if it is installed. Files you make later show up within a few minutes.

**Typing a path** opens it directly. Type or paste `~/Documents/notes.md`, `/etc/fstab` or a `file://` address and the first row opens that file. While you type, Sextant lists what is in the folder, and **Tab** fills in the selected name. A web address such as `https://example.com` opens in your browser.

![A typed path becomes the first row.](images/manual/path.webp)

**Recent files.** With the search box empty, Sextant lists files you opened lately. Temporary, hidden and build files are left out. The list comes from the recent files list that most Linux apps keep, plus what you opened from Sextant itself. Files on network drives are listed without being checked, so a drive that is not connected never slows the window down. Files an app marked as private are left out.

![The empty box lists recent files, newest first.](images/manual/recent.webp)

## Answers: math, units, money and time

Type a question and the answer is the first row. Enter copies it.

| Type | Get |
|---|---|
| `12*34`, `2^10`, `sqrt(2)` | The result |
| `5 miles in km`, `70 f to c`, `3 cups in ml` | The conversion |
| `100 usd to eur`, `50 gbp in jpy` | The amount in the other currency |
| `usd to eur`, `gbp jpy`, `yen to dollars` | The exchange rate for 1 |
| `3pm pst in london`, `noon in tokyo` | The time in the other zone |
| `days until Dec 25 2027` | The number of days |

![A calculation.](images/manual/answer.webp)

![A conversion, with the same distance in related units.](images/manual/convert.webp)

For a conversion, the preview pane also shows the same amount in a few related units: `5 miles in km` also shows meters, feet and yards.

![A currency conversion. The rates in this picture are examples.](images/manual/currency.webp)

![A time in another zone.](images/manual/timezone.webp)

Exchange rates are the European Central Bank’s daily reference rates. Sextant keeps a copy and fetches new rates when the copy is more than 12 hours old, checking once an hour while it runs. They are for information, not for trading. To stop the fetch, switch **Answers** off in Settings.

## Clipboard history

Sextant keeps the text, images and file lists you copy.

- Press Ctrl + 4, or type `kind:clip`, to see only clipboard entries. Type to search them.
- Enter copies the entry again, ready to paste.
- Ctrl + Shift + P pins an entry. Pinned entries are kept until you unpin them.
- Ctrl + D deletes an entry. Ctrl + Z brings it back while Sextant shows Undo.

![Clipboard history. The Clipboard chip is lit.](images/manual/clipboard.webp)

Entries are kept for 30 days unless you pin them. Settings lets you change that, turn the history off, or clear it. Copies that a password manager marks as secret are never recorded.

The first time it starts, Sextant imports the history of COSMIC’s clipboard applet, if you used it.

## System actions and Settings pages

Type what you want to do:

| Type | Row |
|---|---|
| `lock` | Lock Screen |
| `sleep`, `suspend` | Sleep |
| `logout` | Log Out… |
| `restart`, `reboot` | Restart… |
| `shutdown`, `power off` | Shut Down… |
| `bios`, `firmware` | Restart to Firmware Setup… |
| `dark`, `light` | Toggle Dark Mode |
| `dnd`, `quiet` | Toggle Do Not Disturb |
| `screenshot` | Take Screenshot |
| `trash` | Empty Trash |
| `clear clipboard` | Clear Clipboard History (pinned entries stay) |

Log out, restart, shut down and firmware setup ask before they go ahead.

The names of COSMIC Settings pages open those pages: `bluetooth`, `wifi`, `wallpaper`, `dock`, `power`, `mouse`, `workspaces` and the rest.

![An action.](images/manual/action.webp)

![A COSMIC Settings page.](images/manual/settingspage.webp)

## Quitting programs

Type `quit` and a name, such as `quit firefox`, and press Enter. The program closes as it would with its close button, so it can still ask about unsaved work.

If it is still there after 5 seconds, a notification offers **Force quit**. If your desktop shows no button, click the notification.

`kill firefox` ends the program at once. Unsaved work is lost.

`quit` or `kill` alone shows the command. Press Enter for the list of running apps, then type part of a name or move to one.

![Quit… lists the running apps and the memory they use.](images/manual/quit.webp)

- With nothing typed in the list, move to a row before you press Enter.
- In one line, `kill` with only part of a name also waits for you to move to the row.
- All running copies of a program end together. The row says how many.
- The desktop’s own programs are never listed.

## Running terminal commands

Type `>` and a command, such as `> df -h`.

- Enter runs it in your terminal, which stays open until you press Enter there.
- Shift + Enter runs it without a terminal. You hear about it only if it fails.
- Earlier commands are listed as you type. Ctrl + D removes one, Ctrl + Z brings it back.
- Two spaces after `>` keep a command out of the list.

![Earlier commands. Move to one before you press Enter.](images/manual/command.webp)

## Searching the web

When nothing else fits, the last row searches the web for what you typed, with the search engine chosen in your default browser. Start with a short word to search somewhere else:

| Start with | Searches |
|---|---|
| `g` | Google |
| `ddg` | DuckDuckGo |
| `gh` | GitHub |
| `yt` | YouTube |
| `w` | Wikipedia |
| `maps` | Google Maps |
| `crates` | crates.io |
| `gmail`, `drive`, `cal` | Your Gmail, Google Drive or Google Calendar |

`gh libcosmic` searches GitHub for libcosmic. Enter opens the search in your browser.

![A search shortcut.](images/manual/web.webp)

## Asking an AI

Type a question and press Enter on the **Ask** row, or start with `/ask`. The answer appears in the window as it arrives. Press Enter again to copy it.

![An answer arriving. The picture uses a stand-in program, not a real AI.](images/manual/ask.webp)

Nothing is sent while you type. The question goes out only when you press Enter on the Ask row.

Sextant does not come with an AI of its own. Pick one in Settings:

- **An AI command-line tool you already use**: Claude, Codex, Gemini, Grok, Qwen Code, GitHub Copilot or Mistral Vibe. Sign in to the tool first. Sextant runs it with its tools turned off, in an empty folder, so it answers and does nothing else. The README has [the details for each tool](ASK-AI.md).
- **Ollama**, if it runs on this computer with a model installed. The question stays on your computer.
- **Your own API key**, for OpenAI, Anthropic, or any service that works like OpenAI’s (OpenRouter, LM Studio, vLLM and others). Enter the address, the model and the key. The key is kept in your keyring, never in a file.
- **Another command** of your own. Put `{prompt}` where the question goes, or leave it out to send the question on standard input. **Check** sends a short test question.

**Automatic** uses the first tool it finds installed, then Ollama. It never picks your API key on its own.

To stop an answer, press Escape.

## Contacts and calendar

If you have accounts in GNOME Online Accounts, such as Google, people and events show up as results. Type a name or a word from a meeting.

- Enter on a person with an email address starts an email. Ctrl + Enter copies their details.
- Enter on an event opens it in your calendar.

To add an account, run `gnome-online-accounts-gtk`. On Google’s sign-in page, allow every permission. If an account stops syncing, Sextant says “Contacts and calendar can’t sync” when it opens, and Enter takes you to Online Accounts.

## Search in apps

Some apps let the desktop search what’s in them. From three letters, Sextant shows their matches under the app’s name, a moment after you stop typing. Enter opens the match in its app.

Your open reminders in Listastic come up this way. In Settings, under Search in apps, there’s a switch for each app that can do it. My own apps are on, and others are off until you turn them on.

## Narrowing a search

Ctrl + 1 shows only apps, Ctrl + 2 only files, Ctrl + 3 only actions and Ctrl + 4 only the clipboard. Press the same key again to see everything.

![The chips show which kind is on.](images/manual/narrow.webp)

For other kinds, start the search with `kind:` or `/` and the kind:

| Start with | Shows only |
|---|---|
| `kind:app`, `/app` | Apps |
| `kind:window` | Open windows |
| `kind:file`, `kind:folder` | Files and folders |
| `kind:action`, `kind:settings` | Actions and Settings pages |
| `kind:clip` | Clipboard entries |
| `kind:people` | Contacts |
| `kind:event` | Calendar events |
| `kind:web` | Web searches |
| `kind:ask` | The Ask row |

`/file taxes` finds files named for taxes and nothing else.

## Settings

Type `sextant settings` and press Enter, or run `cosmic-ext-sextant settings`. Changes take effect at once.

- **Opening Sextant**: whether Super opens Sextant.
- **AI**: which tool answers questions, and its model. Each tool remembers its own model. Choose Off to do without.
- **Clipboard**: turn the history on or off, set how long to keep copies, and clear the history. Clearing also removes the commands you ran with `>`, and can be undone.
- **Before you type**: turn the suggestions off, keep temporary and build files in them, or clear the searches and picks Sextant remembers.
- **Results**: switch whole kinds of results off, such as files or answers.
- **Search in apps**: which apps Sextant asks for matches.

![The Settings window.](images/manual/settings.webp)

## Keyboard reference

| Key | Does |
|---|---|
| Enter | Open, switch, run, copy, search or ask, as the row says |
| Tab | On a command, open it; in a path, fill in the selected name |
| Backspace, in a command’s empty box | Back to the search |
| Shift + Enter | Run a command without a terminal |
| Ctrl + Enter | Open the file’s folder; copy a contact |
| Ctrl + O | Open the file with its default app |
| Ctrl + Shift + O | Choose the app to open the file with |
| Alt + Space | Preview the file (needs cosmic-ext-previewer) |
| Ctrl + 1, Ctrl + 2, Ctrl + 3, Ctrl + 4 | Only apps, files, actions, clipboard; again for all |
| Down, Up or Ctrl + N, Ctrl + P | Move through the results |
| Page Up, Page Down | Move by a page |
| Up, in an empty box | Earlier searches |
| Delete | Take an earlier search off the list |
| Ctrl + Shift + P | Pin or unpin a clipboard entry |
| Ctrl + D | Delete a clipboard entry or an earlier command |
| Ctrl + Z | Undo a delete, or taking the Super key |
| Escape | Close the window, go back from a command, or stop an answer |

The mouse works too: click a row to select it, double-click to open it, and use the wheel to scroll.

## Command line

| Command | Does |
|---|---|
| `cosmic-ext-sextant toggle` | Open Sextant, or close it if open |
| `cosmic-ext-sextant show` | Open Sextant |
| `cosmic-ext-sextant hide` | Close Sextant |
| `cosmic-ext-sextant settings` | Open Settings |
| `cosmic-ext-sextant quit` | Stop the service until next login or the next `toggle` |
| `cosmic-ext-sextant --version` | Print the version |



## Troubleshooting

**Super opens COSMIC’s launcher, not Sextant.** Type `super` in Sextant and press Enter on **Use Sextant for the Super Key**. If Settings says COSMIC’s shortcuts file has a format Sextant won’t edit, add a custom shortcut instead, as described under [Opening Sextant](#opening-sextant).

**Nothing happens when I press the key.** The service may not be running. Run `cosmic-ext-sextant toggle` in a terminal; it starts the service if it has to.

**A file I know is there doesn’t show up.** Sextant searches file names in your home folder only, not their contents and not other drives, and it skips hidden files and folders. A brand-new file can take a few minutes. Check that **Files** is on under Results in Settings.

**Remind me…, Note… or Sound output… is missing.** The program it needs is not installed. See [Commands](#commands).

**The Ask row is missing.** No AI tool is set up, or none was found. Open Settings and pick one. For a command-line tool, check that it runs in a terminal and that you are signed in. The row also needs a search of at least four characters.

**“Saved passwords are locked.”** Your API key is in the keyring, and the keyring needs unlocking. Unlock it, for example by opening your password manager, and ask again. Sextant never pops up the keyring’s unlock prompt itself.

**Contacts and calendar can’t sync.** Open Online Accounts (Enter on that row does it) and sign in to the account again.

**Something else.** Sextant writes its problems to the system log. `journalctl -t cosmic-ext-sextant` shows them. It never records what you type. Include the output when you report a problem at [the issue tracker](https://github.com/kuiperbelt-dev/cosmic-ext-sextant/issues).
