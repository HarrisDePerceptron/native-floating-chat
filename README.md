# Float Chat

Float Chat is a desktop chat widget written in Rust with Native Shell. Click the speech-bubble button to open the local demo chat, or drag it to move the window. Drafts and messages stay in memory until the app exits.

## Start

Install Rust and NSH CLI 0.9.0. On Linux, install the GTK 4.14+ development libraries and Clang. On macOS, install the Xcode Command Line Tools. [NSH installation guide](https://nsh.dev/docs/installation/)

From the project directory, run this command.

```sh
nsh run
```

NSH selects the desktop backend and rebuilds the app when Rust files change. The desktop window manager can choose the launcher’s initial position and adjust it when the panel opens. On GNOME X11, NSH 0.9.0 leaves the window at the normal stacking level and can draw an opaque background in areas that still pass clicks through. [NSH desktop window API](https://nsh.dev/modules/nsh-desktop/)

Press Enter or click Send to submit a message. Press Escape or click Close to collapse the panel. New messages appear at the bottom of the transcript.

The project’s Codex configuration registers the NSH MCP documentation server.
