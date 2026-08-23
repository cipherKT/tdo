# cipher.tdo

An [Omarchy](https://omarchy.org/) shell plugin that puts your
[tdo](https://github.com/cipherKT/tdo) tasks on the status bar.

- Shows the number of tasks due today that are not done yet
- Click the bar widget to open a panel listing today's tasks
- Tick the checkbox next to a task to mark it done (click again to undo)
- The list refreshes automatically while the panel is open

## Requirements

- Omarchy (Hyprland + Quickshell shell)
- [`tdo`](https://github.com/cipherKT/tdo) installed and on `PATH`
  (`~/.cargo/bin` counts). The widget reads today's tasks with
  `tdo --today` and toggles completion with `tdo --mark-done <id>`.

## Install

```bash
omarchy plugin add https://github.com/cipherKT/omarchy-tdo.git
omarchy plugin enable cipher.tdo
```

The widget appears in the right section of the bar; move it with:

```bash
omarchy bar move cipher.tdo --section center
```

## Install from source

Copy this directory into `~/.config/omarchy/plugins/cipher.tdo/`, then:

```bash
omarchy-shell shell rescanPlugins
omarchy plugin enable cipher.tdo
```

## License

MIT
