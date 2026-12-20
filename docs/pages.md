# GitHub Pages
Use Bun and the published Lilyco UI package. In web/ run bun install --frozen-lockfile; bun x vite build --mode pages. For Fingerprint also run the reference data preparation step from pages.yml. Serve dist/ over HTTP. Normal Vite builds retain the Rust backend.
The static app never invokes local agents. Fingerprint scores manually pasted samples with the browser adapter for the SDK. Convert uses sanitized HTML, Markdown and text-based DOCX export, not Pandoc. Use the local build for richer document fidelity.
Ctrl or Command + K opens commands; Escape closes. Add Shift + L or Shift + D to the modifier for language or theme. Ctrl/Command + Enter runs the main manual action. Preferences are shared on the same origin; input stays in memory only.
