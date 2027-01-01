# Sextant changelog

## 0.11.0 (not released yet)

- Commands that ask for the rest: Kill, Quit, Remind me, Note and Sound output. Type part of the name, press Enter, then answer the question. Escape goes back.
- `remind me call anna tomorrow 3pm`, `remind me to call anna` and `note buy milk` work in one line. A line starting with `note` or `remind` also lists the apps, actions and files that match it.
- A note or reminder that was not saved comes back, selected, when Note… or Remind me… is opened again within a minute.
- `kill` or `quit` alone now shows the command; press Enter for the list of apps.
- `?` lists the commands before the examples.
- Two currencies without an amount give the exchange rate for 1: `usd to eur`, `usd eur` or `yen to dollars`.
- `days until Dec 25 2027` counts the days.

## 0.10.1 (2026-12-31)

- Ask AI shows a turning spinner beside "Thinking…" until the answer starts.

## 0.10.0 (2026-12-30)

- Shows matches from apps that answer searches, under each app's name: from three letters, a moment after you stop typing. Our own apps are on; switch others on in Settings.
- Buttons and spacing follow the density set in COSMIC.
- The launcher fits on short screens: it opens higher, and the list is shorter where it must be.
- The preview pane's picture is as large as the keys and details leave room for.
- Problems are written to the system log.
- AppImages opened from Sextant keep running when Sextant is updated or restarted.
- Finds apps, windows, actions and people when the first letter or two is missing: "elescope" finds Telescope.

## 0.9.0 (2026-12-29)

- Type a path and Sextant lists what is in that folder, narrowed as you type. Tab fills in the selected name.
- Recent files include what you opened from Sextant, also when the app does not add it to the desktop's list.

## 0.8.1 (2026-12-27)

- Messages in plain words.
- A new icon and a new app ID, dev.kuiperbelt.Sextant. Your settings and picks come along.
- Before you type, Sextant lists the apps and actions you use most, recent searches and recent files. Delete takes a search off the list.
- Recent files leave out temporary, hidden and build files, and one folder cannot fill the list. Both are settings.
- The Apps and Actions filters list what you use most with nothing typed.
- "Search the web" uses the search engine chosen in your default browser.
- Apps, files and searches opened from Sextant come to the front.
- When an app, file or link fails to open, a notification says so.
- In a wide settings window, About opens beside the settings.
- Settings stay in a column in the middle of a wide window.
- With the desktop set to square corners, the rows in the launcher are square too.
- About has a link to send feedback.
- Typing "trash" opens the trash. Empty Trash and Clear Clipboard History are only done once you move to them.
- Empty Trash asks first, with the number of items.
- "Clipboard history" is the first row for "clipboard" and opens the list of copies.
- A cleared clipboard history can still be brought back for 10 seconds after closing Sextant.
- Settings begin with "Opening Sextant", where the Super key is chosen. The notification about it says so in fewer words.
- "/ask" with no AI set up shows a row that opens Settings, and an error about the key has an "Open Settings" button.
- Currency without exchange rates says "No exchange rates yet".
- An empty list says why: no results, nothing copied yet, or a kind switched off, with "Turn on". Its button is hidden while it is off.
- Among equally good file matches the last changed comes first, and file rows show a date.
- File names are found with or without their accents.
- "force quit" and "end task" work like "kill", "close" like "quit".
- Times follow the desktop's 12-hour or 24-hour clock.
- Settings say "Automatic: none found" when no AI tool is there, and have no Check button while AI is off.
- The pane shows a copied text in full, wrapped, as far as it has room.
- A file's "Modified" line gives the date, as its row does.
- Quitting Sextant no longer crashes it now and then.
- A temperature typed alone, like "72f", is converted to the other scale.
- Unit conversions show two decimals.
- When more files match than are listed, the Files heading says how many.
- A program that stays open after "quit" is brought to the front after a second, where it may be asking to save.
- "Your own API key" works with the address box left empty: the grayed address is used.
- "?" lists examples of what can be typed, and Enter fills one in.
- A click outside closes Sextant. What was typed is back if it is opened again within a minute.
- Turning the clipboard history off offers to delete the old copies.
- "80 + 20%" is 96: a percentage added or taken off is of the first number. Amounts of money show two decimals.
- The first keys typed as Sextant opens are no longer lost when the computer is busy.
- Pressing Down before the rows are all in no longer leaves the web search selected.
- A list heading is no longer shown alone at the bottom of the list.

## 0.8.0 (2026-12-25)

- Type "quit" and a name to close a program. If it is still there after 5 seconds, a notification offers to force it. Clicking it shows the program's window, or a Force quit row in Sextant.
- Type "kill" and a name to force a program to quit. Unsaved work is lost.
- Each row shows the memory in use and how many processes or copies end.
- "quit" or "kill" alone lists the running apps. Move to one before pressing Enter.
- Type ">" and a command to run it in your terminal, or press Shift+Enter to run it without one.
- Earlier commands come back after ">". Ctrl+D removes one. Two spaces after ">" keep a command out.
- "Clear history" in Settings also removes earlier commands.
- Deleting with Ctrl+D or clearing the history can be undone: Ctrl+Z in the launcher, Undo in Settings.
- On the first openings, Enter on "Use Sextant for the Super Key" sets it up. Ctrl+Z takes it back.
- Settings: the API key is one row, and removing it can be undone.
- Settings: one switch for the clipboard history. To turn Ask AI off, choose Off as the tool.
- Choosing an app to open a file no longer shrinks the panel.
- The preview pane shows pictures, videos and other files with a thumbnail large and sharp, like copied pictures.
- Fixed: PDFs show their first page as the picture, where only the icon was shown.
- Fixed: bits of the last file name no longer stay in the preview pane.
- Fixed: the panel no longer looks squeezed or stretched for a moment when its height changes.
- Fixed: Sextant no longer stops when recent files arrive just as the launcher opens.
- Fixed: Characters and voice typing can write in the search box after another popup was open.

## 0.7.4 (2026-12-24)

- Voice typing and input methods such as Fcitx can write in the search box.
- The package now includes the licenses of the fonts built into it.

## 0.7.3 (2026-12-22)

- Search forgives one wrong, extra, missing or swapped letter in a word of four or more letters.
- Results no longer change places while late ones come in.

## 0.7.2 (2026-12-22)

- Recently used files show before you type.
- Copied images show as thumbnails in the clipboard history and in the preview pane.
- Ask AI can use an API address with a key, which is kept in your keyring.
- With frosted interface on, the blur stops at the rounded panel.
- A change to the Super key setting is picked up sooner.
- An About page in Settings.

## 0.7.0 (2026-12-20)

- Ctrl+O opens a file in its default app.
- The mouse works in the list.
- Files show thumbnails.
- Ask AI works with more tools and with local models.

## 0.6.0 (2026-12-19)

- Ctrl+O on a file or folder lists the apps that can open it.
- The preview pane has room for all of a file's details.

## 0.5.0 (2026-12-19)

- First release: apps, windows, files, system actions, Settings pages, answers to math, unit, currency and time questions, clipboard history, contacts, calendar, and questions to an AI tool you have installed.
