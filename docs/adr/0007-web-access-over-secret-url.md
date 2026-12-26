# Web access puts the MCP server behind a secret URL

AI assistants in a browser (claude.ai, ChatGPT and others) connect from their vendor's servers and can only be given a URL. The launcher therefore gets a third mode, `gputw-mcp.exe --web`: a small HTTP server on 127.0.0.1 that speaks MCP Streamable HTTP and passes each message to one official MCP server over stdio. Unless the user wants it for this computer only, Cloudflare Tunnel makes it public: a free tunnel, whose address changes at every start, or the user's own tunnel with a token, a fixed hostname and a choice of protocol.

**The URL is the credential.** Its path ends in 256 random bits, kept in Windows Credential Manager. Every connector form accepts a URL, while fixed request headers are offered by some services only. A URL can end up in logs and histories, so the interface calls it a password, shows only its end, and can renew it at once. Requests with any other path get 404 before their body is read. OAuth is the planned next step.

**A URL offers less than stdio.** The bridge has a list of allowed tools. `upload-to-vault` reads any local file and `exec-in-instance` is a root shell, so both are missing, and a new upstream tool stays hidden until someone adds it to `TOOLS` in `tray/src/web/bridge.rs`. An integration test fails when the official server has a tool that the list does not know. The bridge also refuses an `instanceId` that is not a plain identifier: the official server puts it into the path of an API request, and before 1.4.1 it did so unchecked, so `../` in it would reach the rest of the GPUtw API with the user's key. The check stays as a second barrier. Only named keys are used, never the `GPUTW_API_KEY` user variable, which would otherwise step in unnoticed.

**Custom images need the user's choice.** `customImage` on `create-instance` and `switch-instance-image` runs any image with any arguments in the user's account, and an assistant can be talked into it by a web page. `customImages` in `web-access.json` is therefore `disabled`, `create-only` or `create-and-switch`, and `disabled` when it is missing or invalid. Two steps, because replacing an image also erases the `/workspace` of an existing instance. The bridge refuses the whole call before it is sent, and takes the field out of `tools/list` so that the assistant does not try. The choice holds until web access is started again, for everyone who has the URL: there are no sessions to tell clients apart. `registryAuth` is always refused, so that registry passwords do not pass through an AI service.

This does not limit which images run. `template` is free text too, and whether the GPUtw API accepts only images of its catalog there has not been confirmed.

**cloudflared is downloaded on first use**, not packaged. `cloudflared.json` pins its version, size and SHA-256, and the hash is checked before every start, through a handle that keeps others from changing the file. It runs with an empty configuration file, because rules in the user's own one would replace the address of a free tunnel.

**No event streams and no sessions.** Free tunnels do not deliver server-sent events. Answers are plain JSON, and after 50 seconds a tool call is answered with "still running", because ChatGPT gives up after about 60 seconds and Cloudflare after 125.

**A connected tunnel is not yet a working URL.** The name of a free tunnel appears in DNS seconds after the tunnel is connected, and whoever asks earlier remembers for a minute that it does not exist. The launcher waits, asks Cloudflare's public DNS first, and then requests a random path of its own through the public address. That also finds a fixed hostname that points at the wrong port.

**Only a temporary URL changes its local port by itself.** cloudflared is told the port at every start, so when 47820 is taken the next nine are tried, then any free one. With a fixed URL the port is part of the service in Cloudflare, and without a tunnel it is part of the URL. Moving it there would break the setup silently, so the start fails and the message suggests a free port.

## Considered Options

- **OAuth from the start**: the proper answer for public MCP servers, but an authorization server, a consent page on this computer and client registration are much more work, and connector failures around it are common. Planned as a follow-up.
- **A bearer header instead of a secret path**: does not reach the logs of proxies, but ChatGPT offers no such field.
- **Packaging cloudflared**: works offline, but adds a program of 53 MB to every download for a feature that few use, and it would be as old as the release.
- **Serving HTTP from Node.js**: the bundled SDK has a transport for it, but the official bundle does not expose it, and a script of our own would hold the API key in a second runtime.
- **Custom images for one run only**, not saved: cannot be forgotten, but the address of a free tunnel changes at every start, and the connector with it.
- **Approving each custom image on this computer**, or **presets defined there**: stronger, and presets would keep passwords away from the assistant. Both need an interface that also works without a GUI. To be decided when it is known how custom images are used.
- **An allow list of images**: `args` replaces the command of the image, so for most images it would not limit what runs.
- **Restarting a free tunnel by itself**: it would get a new address that nobody knows. The launcher reports the end instead. The user's own tunnel is started again.

## Consequences

A browser AI with the URL can do what the key allows, including starting GPUs. Advice to use a key with few permissions replaces a technical limit.

As of December 2026, many Claude connectors fail with `trycloudflare.com` addresses ([claude-ai-mcp#1214](https://github.com/anthropics/claude-ai-mcp/issues/1214)). The manager says so and recommends a fixed URL.

Cloudflare supports a cloudflared version for one year, so `cloudflared.json` must be raised from time to time; see [Releasing](../releasing.md).
