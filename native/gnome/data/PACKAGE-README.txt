Codex Thread Studio — native GNOME edition

Target: Ubuntu 26.04 GNOME, Wayland.

Extract the complete bundle into an empty directory. Run these commands there.
  bash ./install.sh --verify
  bash ./install-runtime-deps.sh
  bash ./install.sh
  ~/.local/bin/codex-thread-studio-gnome

The runtime dependency installer supports --print and --simulate. The application
links GTK4, libadwaita, GtkSourceView, VTE and WebKitGTK 6 at startup; WebKit content
processes start only for actual HTML, EPUB or browser content. No Rust compiler,
Node.js, Python, Chrome or separate MarkNoria checkout is needed to install or run
this bundle. Git Review uses the system Git executable.
Java/Graphviz and Bubblewrap support the packaged diagram engines.

The installer checks all files against SHA256SUMS. Keep extra files, links and
local notes outside the package. Obtain the bundle from a trusted source.
The manifest checks file integrity and does not authenticate the publisher.

The installer defaults to ~/.local. Optional arguments are BUNDLE_DIRECTORY and
PREFIX. Application files and engines live in a versioned libexec directory;
only the three Studio executable links, launcher, icon and notices are installed
outside it. Existing versions are retained, so a running application keeps its
matching engines. Reinstalling the same bundle reuses its checked version.

The existing Tauri Studio and this application share the normal Studio profile.
Close any other Studio or server using that profile first. Markdown Preview
scrolls continuously. Source and Edit use pages. Save edits explicitly or by
moving to a different page.
