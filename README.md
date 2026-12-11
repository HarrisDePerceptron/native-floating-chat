# Float Chat

A native Linux chat widget written in Rust with Native Shell and GTK4. Click the speech-bubble button to open a local demo chat. Drag the button to move it. Drafts and messages stay in memory until the app exits.

## Run

Install Rust and the GTK 4.14+ development libraries, then run:

```sh
cargo run
```

On GNOME X11 the button appears above ordinary windows in the bottom-right corner. Other display backends use a regular GTK window. Use Enter or Send to submit a message, and Escape or Close to collapse the panel.

The project was scaffolded with NSH CLI 0.9.0. The project Codex configuration registers the NSH MCP documentation server.
