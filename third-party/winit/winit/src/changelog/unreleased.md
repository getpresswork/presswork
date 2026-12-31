// Presswork changed this file. Refer to third-party/winit/README.md.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).

The sections should follow the order `Added`, `Changed`, `Deprecated`,
`Removed`, and `Fixed`.

Platform specific changed should be added to the end of the section and grouped
by platform name. Common API additions should have `, implemented` at the end
for platforms where the API was initially implemented. See the following example
on how to add them:

```md
### Added

- Add `Window::turbo()`, implemented on X11, Wayland, and Web.
- On X11, add `Window::some_rare_api`.
- On X11, add `Window::even_more_rare_api`.
- On Wayland, add `Window::common_api`.
- On Windows, add `Window::some_rare_api`.
```

When the change requires non-trivial amount of work for users to comply
with it, the migration guide should be added below the entry, like:

```md
- Deprecate `Window` creation outside of `EventLoop::run`

  This was done to simply migration in the future. Consider the
  following code:

  // Code snippet.

  To migrate it we should do X, Y, and then Z, for example:

  // Code snippet.

```

The migration guide could reference other migration examples in the current
changelog entry.

## Unreleased

### Added

- On macOS, add `set_open_handler` and `Opened` for the files and the links that the system gives to the application.
- On macOS, send the keyboard events of Cmd+Z, Cmd+Shift+Z, Cmd+X, Cmd+C, Cmd+V, and Cmd+A for the items of an Edit menu.
- On macOS, add `give_menu_keys_to_window` for the keys of a menu command.
- On macOS, add `close_system_panel` for a menu command that closes a window.
- On macOS, add `set_titlebar_height` for a title bar that the content draws higher than the one of the system.

### Fixed

- On macOS, keep an application with `ActivationPolicy::Accessory` or `ActivationPolicy::Prohibited` out of the Dock while it starts.
- On macOS, send `WindowEvent::ThemeChanged` for each change of the system theme, also after `Window::set_theme`.
- On macOS, go back to the place before full screen, also if `Window::request_inner_size` or `Window::set_outer_position` made it.
- On macOS, put a new window without a position beside the window in front, if both have the same size.
