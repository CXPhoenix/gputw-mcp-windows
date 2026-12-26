# Browser AI (MCP URL)

AI assistants that run in a browser, such as claude.ai and ChatGPT, cannot start a program on your computer. They need a URL. **Web access** puts the official GPUtw MCP server behind one.

This page uses GPUtw MCP Manager on Windows. Linux and macOS offer the same functions [on the command line](./linux-macos#web-access).

::: warning Treat the URL like a password
The URL contains a random secret. Anyone who has the whole URL can use the key behind it, including starting GPUs that cost money. Use a [named key](./api-keys) with as few permissions as possible, and stop web access when you do not need it.
:::

## Choose a URL {#choose-a-url}

| Choice | URL | Use it for |
| --- | --- | --- |
| **Temporary URL** | Free Cloudflare Tunnel, no account needed. **It changes at every start.** | Trying it out. |
| **Fixed URL** | Your own Cloudflare Tunnel. It stays the same. | Regular use, and Claude. |
| **This computer only** | `http://127.0.0.1:47820/…`, no tunnel | Programs on this computer, or your own reverse proxy. Browser AI services cannot reach it. |

<figure class="doc-figure">

![GPUtw MCP Manager, Browser AI tab](/screenshots/en/manager-web.png)

<figcaption>GPUtw MCP Manager, Browser AI tab</figcaption>
</figure>

## Temporary URL {#temporary-url}

1. Open GPUtw MCP Manager, go to the **Browser AI** tab and choose **Temporary URL**.
2. Choose the key and click **Start**. The first time, the manager offers to download Cloudflare's `cloudflared`.
3. Wait until the status says that the URL works, usually within half a minute. An AI tool that is given the URL too early can remember the failure for a while.
4. Click **Copy URL** and [add it to your AI tool](#add-the-url).

::: danger You must replace the URL every time
Every start creates a new URL, and the old one stops working. That includes a start after **Stop**, after restarting the computer and after updating this app. Update the URL in your AI tool each time. If you do not want that, use a fixed URL.
:::

Since November 2026, many Claude connectors with a `trycloudflare.com` URL fail to connect; Anthropic is [tracking the problem](https://github.com/anthropics/claude-ai-mcp/issues/1214). Use a fixed URL with Claude. Cloudflare gives no uptime guarantee for free tunnels.

## Fixed URL {#fixed-url}

You need a Cloudflare account and a domain that uses Cloudflare.

1. In the Cloudflare dashboard, create a tunnel of the type **Cloudflared**, and copy its token or the install command that contains it. Do not run that command.
2. Add a public hostname to the tunnel, such as `mcp.example.com`, with the service `http://127.0.0.1:47820`. If you change the local port in the manager, change it here too.
3. In the manager, choose **Fixed URL**, enter the hostname and click **Set…** to paste the token. It is stored in Windows Credential Manager.
4. Click **Start**, wait until the status says that the URL works, and [add it to your AI tool](#add-the-url).

<figure class="doc-figure">

![The settings for a fixed URL](/screenshots/en/manager-web-fixed.png)

<figcaption>The settings for a fixed URL</figcaption>
</figure>

Cloudflare must let the AI service through. If it is blocked, check **Security > Settings > Bot traffic** for the domain, and do not put a Cloudflare Access login in front of the hostname.

### Protocol {#protocol}

| Protocol | Connection to Cloudflare |
| --- | --- |
| `auto` | QUIC first, then HTTP/2. The default. |
| `quic` | Only QUIC, over UDP port 7844. |
| `http2` | Only HTTP/2, over TCP port 7844. Try it on networks that block UDP. |

### Local port {#local-port}

If port 47820 is in use, a temporary URL uses another free port by itself. The other choices keep the port, because it is part of the URL or of the service in Cloudflare; the manager then suggests a free one.

## Add the URL to an AI tool {#add-the-url}

Menus and plan limits change, so your screen may differ.

- **Claude**: open [Connectors](https://claude.ai/customize/connectors), choose **Add custom connector**, paste the URL and choose **No sign-in**. The URL of a connector cannot be edited: after a change, remove the connector and add it again.
- **ChatGPT**: open [Plugins](https://chatgpt.com/plugins), add a custom MCP server, paste the URL and choose **No authentication**. Whether this is available depends on your plan and workspace.
- **Other services**: choose Streamable HTTP and no authentication.

Then ask the AI to call `list-gpus`.

## What the URL offers {#what-the-url-offers}

All official tools except two: `upload-to-vault`, which can read any of your files on this computer, and `exec-in-instance`, a root shell in your containers. Tools that a later GPUtw release adds stay hidden until they have been checked.

Web access uses only named keys, never the `GPUTW_API_KEY` user variable. Without a default key, only the public catalog works.

An answer that takes longer than 50 seconds is reported as still running, because AI services stop waiting. The work continues at GPUtw; ask the AI to check its status.

### Custom images {#custom-images}

With `customImage`, an AI can run any container image, with any command, in your GPUtw account. Web access refuses it unless you allow it under **Custom images**, or with `gputw-mcp-cli web set --custom-images`:

| Choice | Command line | The AI may |
| --- | --- | --- |
| **Not allowed** (default) | `disabled` | Not use custom images. |
| **Allowed for new instances only** | `create-only` | Create instances from a custom image. |
| **Allowed for new instances and to replace the image of existing ones** | `create-and-switch` | Also replace the image of an existing instance. That erases everything outside `/vault`. |

The choice is saved and applies from the next start, to everyone who has the URL. Set it back to **Not allowed** when you no longer need it. Up to version 0.6.1, creating instances from a custom image was always allowed; after the update you must allow it here.

Passwords for private registries (`registryAuth`) are always refused, because they would pass through the AI service. Deploy private images from an AI tool on your computer, which this setting does not affect.

The setting covers `customImage` only. A GPUtw template can also be chosen by the name of its image, and whether GPUtw accepts only its own templates there has not been confirmed. It is no replacement for a key with few permissions.

## Stop, or replace a leaked URL {#stop-or-replace}

Web access keeps running after the manager window closes. **Stop**, **Stop GPUtw MCP** in the [notification area](./notification-area), signing out of Windows and updating the app all end it. It does not start by itself.

If someone else may have the URL, click **Renew URL secret…**. Every earlier URL stops working at once.

## If it does not work {#troubleshooting}

| Problem | What to do |
| --- | --- |
| The URL does not lead here yet | For a fixed URL, compare the service in Cloudflare with the one shown in the manager. |
| Could not connect to Cloudflare Tunnel | Try the protocol `http2`, or another network. |
| Cloudflare refused the tunnel token | Copy the token again. It changes when it is rotated in Cloudflare. |
| Another program uses the local port | Choose the free port that the message suggests. With a fixed URL, change the service in Cloudflare too. |

**Open log** shows the messages of web access and cloudflared, with the secret of the URL removed. The [command line](../reference/cli#web-access) offers the same functions.
