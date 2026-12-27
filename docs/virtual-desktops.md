# Virtual desktops in WinRust Task View

When WinRust replaces Explorer, press **Win+Tab** or click **Task View**. The window cards belong to the current desktop. The bottom row lists Windows virtual desktops by name, with an underline on the active desktop. On an empty desktop the row can appear on its own.

| Control | Result |
| --- | --- |
| Click a desktop | Dismiss Task View and switch to that desktop |
| Click + | Create a desktop |
| Click × on the active desktop | Close that desktop using Windows’ own shortcut. The last desktop has no × |
| Click ‹ or › | Browse additional desktops when the row is full |
| Down from the last row of windows | Focus the active desktop |
| Left or Right in the desktop row | Select a desktop or +, across pages |
| Enter | Confirm the selected item |
| Up in the desktop row | Go back to the windows if any are open |
| Escape or Win+Tab | Dismiss without applying the selection |

Alt+Tab still opens the window switcher alone. With Explorer running, Windows handles Win+Tab as before.

## Compatibility

This feature reads the Windows desktop IDs, current ID and names from the registry. It never writes these values or starts Explorer. When the current ID is missing or inconsistent, the regular window grid remains available. The list is refreshed on open. If desktops change while the grid is open, dismiss it and reopen to refresh.

Desktop actions depend on Windows handling Win+Ctrl+Left/Right, Win+Ctrl+D and Win+Ctrl+F4 without Explorer. Test these shortcuts on the target Windows build first. The switcher uses SendInput and checks the order and current desktop again before each shortcut. It stops sending arrows if the expected change does not arrive. Desktop buttons are labels, not live previews of other desktops.

## Verification

Run `scripts\check.ps1 -p topbar` on Windows. The desktop row tests use synthetic IDs and offscreen drawing. They do not send desktop shortcuts to the signed-in session.

For a live check on a test installation, start with two desktops. Verify Alt+Tab before and after Win+Tab, switch in both directions, create an empty desktop with +, then close that new desktop with ×. Also test Escape, keyboard selection and a narrow display with multiple pages.
