# Virtual desktops in WinRust Task View

When WinRust replaces Explorer, press **Win+Tab** or click **Task View**. By default the window cards belong to the current desktop. Turn on **All windows** to show windows across all desktops and monitors. Each card then shows its desktop name. The choice is saved in %APPDATA%/topbar-task-view-all.txt. The bottom row shows each named desktop with a preview of the switcher's monitor and an underline on the active desktop. On an empty desktop the row can appear on its own.

| Control | Result |
| --- | --- |
| Drag a window card onto a different desktop | Move that window and keep Task View open on your current desktop. Scroll during the drag to change pages |
| Click a window card | Switch to its desktop, then focus the window |
| Click a desktop | Dismiss Task View and switch to that desktop |
| Click + | Create a desktop |
| Click × on a desktop | Close that desktop. Windows moves its windows to the active desktop, or a neighbour when closing the active one. The last desktop has no × |
| Click ‹ or › | Browse additional desktops when the row is full |
| Down from the last row of windows | Focus the active desktop |
| Left or Right in the desktop row | Select a desktop or +, across pages |
| Enter | Confirm the selected item |
| Up in the desktop row | Go back to the windows if any are open |
| Escape or Win+Tab | Dismiss without applying the selection |

Alt+Tab still opens the window switcher alone. With Explorer running, Windows handles Win+Tab as before.

## Compatibility

This feature reads the Windows desktop IDs, current ID and names from the registry. It never writes these values or starts Explorer. When the current ID is missing or inconsistent, the regular window grid remains available. The list is refreshed on open. If desktops change while the grid is open, dismiss it and reopen to refresh.

On Windows 11 build 22631 from revision 3085 the picker addresses desktops by GUID through the internal Immersive Shell service. Its interface is build-specific. See the [version table](https://github.com/ramensoftware/windhawk-mods/blob/main/mods/virtual-desktop-helper.wh.cpp) for the different layouts. On unsupported builds or if the service cannot be obtained, the keyboard fallback handles switching, creation and closing the active desktop only. On builds without the compatible interface, Task View hides the close button for other desktops and disables dragging. A failed operation sounds a warning. A close is never retried. Adjacent desktop clicks use Win+Ctrl+Left/Right after the picker closes. More distant destinations use the shell service directly when available. The switcher checks whether the destination remains active and can retry once with the other method if Windows bounces back. Failed stability checks log the desktop numbers, time and retry flags in %APPDATA%/topbar-desktops.log (about 32 KiB maximum). Moving a window requires the supported shell service. Windows may refuse moves for pinned or protected apps.

Previews combine the WinRust desktop and visible, non-minimized windows as DWM thumbnails. [GetWindowDesktopId](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ivirtualdesktopmanager-getwindowdesktopid) identifies windows on other desktops. Windows that are protected, suspended or unavailable to DWM may not appear. No screenshots are saved. The thumbnails are released on dismissal or page change.

## Verification

Run `scripts\check.ps1 -p topbar` on Windows. The desktop row tests include offscreen drawing, multi-monitor clipping, pagination and separate hit targets for each close button.

Five interactive tests are ignored by default. The live_prepared_popup test checks DWM registration before display. The read-only live_security_has_one_card_per_frame test needs Windows Security on an inactive desktop. On a supported system run `cargo test -p topbar --bin topbar live_registry_matches_the_shell -- --ignored` first. The separate `live_temporary_desktop` test changes the visible desktop. Only run it when a short interruption is acceptable. It creates a new desktop, switches there and back, and removes only the newly created desktop by its ID. The separate live_move_roundtrip test also creates a disposable window and exercises the mouse handlers for dragging, clicking a remote card and returning by desktop click.

In a test installation, verify Alt+Tab before and after Win+Tab. Check both directions, create an empty desktop with + and close it with × from another desktop. Also test Escape, keyboard selection and a narrow display with multiple pages.
