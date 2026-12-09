# MCPB bundle (draft)

`manifest.json` describes a desktop-extension bundle for QuicQue. It is not built or
released yet. A bundle holds one compiled binary per platform, so building it needs a release
step per OS (CI can do this later).

To try it by hand on one platform:

1. `cargo build --release`
2. Make a folder with `manifest.json` and `server/quicque` (the binary from step 1).
3. `npx @anthropic-ai/mcpb pack` in that folder.

Check the field names against the current MCPB spec before releasing:
https://github.com/modelcontextprotocol/mcpb/blob/main/MANIFEST.md
