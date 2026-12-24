# Quick start

GPUtw MCP for Windows is a portable launcher for the official GPUtw MCP server. When an MCP client connects, the Rust launcher starts the server and gives you one notification-area icon to see its status, stop it and check for updates. The package includes the official server and the Node.js runtime it uses, so there is nothing else to install.

This page is for Windows. For the other systems, see [Linux and macOS](./linux-macos).

## Install {#install}

1. Download `GPUtw-MCP-windows-x64-setup.exe` from the latest release on GitHub. The **Download** menu at the top of this site links to it.
2. Run it. It installs to `%LOCALAPPDATA%\Programs\GPUtw-MCP` for your Windows account only, without administrator rights, and adds **GPUtw MCP Manager** to the Start menu.
3. On the last page, leave **Open GPUtw MCP Manager** checked. The manager walks you through adding a key and connecting your AI tool.

::: tip If Windows shows "Windows protected your PC"
The installer is not code-signed, so SmartScreen may warn about it. Compare its SHA-256 with the one in the release notes. If they match, choose **More info**, then **Run anyway**.

```powershell
Get-FileHash .\GPUtw-MCP-windows-x64-setup.exe
```
:::

### Portable ZIP {#portable-zip}

To use GPUtw MCP without installing it, download `GPUtw-MCP-windows-x64.zip` instead. Extract it and keep the entire `GPUtw-MCP` folder together. Put it somewhere only you can write to (see [Security notes](./security)).

::: warning Not from a temporary folder
If you run the launcher straight from the ZIP or from a temporary folder, GPUtw MCP Manager shows a warning and does not let you copy registration commands. Extract the whole folder to a permanent location first.
:::

### Update {#update}

GPUtw MCP notifies you when a new version is out. Click the notification, choose **Update to …** in the notification-area menu, or choose **Update…** in GPUtw MCP Manager. After you confirm, GPUtw MCP downloads the installer, checks its signature and runs it. GPUtw MCP Manager opens again when the update is finished.

You can also download the installer of the new version and run it yourself, for example if you use the portable ZIP or a version without the **Update…** button.

The installer replaces the program in the same folder, so your AI tools stay registered, and your keys are kept. If GPUtw MCP is in use, the installer asks before it stops the local connections; restart your AI tools afterwards. Cloud GPU instances keep running.

If you used the portable ZIP before, register the installed launcher with your AI tools again, because its path is different.

### Uninstall {#uninstall}

Open **Settings** > **Apps** > **Installed apps** in Windows and uninstall **GPUtw MCP for Windows**. Some things stay behind:

- Your named keys and the Skill copies in your projects. To delete the keys too, remove them in GPUtw MCP Manager first.
- The registration in your AI tools. Remove it with `codex mcp remove gputw`, `claude mcp remove --scope user gputw` or `agy mcp remove gputw`.
- The launcher's own data in `%LOCALAPPDATA%\GPUtw-MCP`: key names and dates, the list of Skill projects and cached status. You can delete this folder once the keys are removed.

## Register with your AI tool {#register-with-your-ai-tool}

GPUtw MCP Manager shows the registration command under **Connect to AI tool…**. To register by hand, open PowerShell and go to the program folder. For the portable ZIP, go to the folder you extracted instead.

```powershell
cd "$env:LOCALAPPDATA\Programs\GPUtw-MCP"
```

Then register the launcher with the AI tool you use.

Codex:

```powershell
codex mcp add gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
```

Claude Code:

```powershell
claude mcp add --scope user gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
```

Antigravity CLI (`agy`):

```powershell
agy mcp add gputw '--' (Join-Path $PWD 'gputw-mcp.exe') --stdio
```

To check the registration, run `codex mcp get gputw`, `claude mcp get gputw` or `agy mcp list`.

Claude Code does not replace an existing registration. To change the path or the key, run `claude mcp remove --scope user gputw` first, then register again. `--scope user` makes the server available in every folder.

Restart the AI tool and ask it to query the public GPU catalog with `list-gpus`.

For another stdio MCP client, use the absolute path to `gputw-mcp.exe` as the command and `--stdio` as its argument.

## Open GPUtw MCP Manager {#open-gputw-mcp-manager}

Open **GPUtw MCP Manager** from the Start menu, or double-click `gputw-mcp.exe`. Its **Keys** tab holds your API keys and the connections that are using them; its **Skill** tab installs the GPUtw Skill into projects; its **Browser AI** tab gives browser AI assistants a URL.

<figure class="doc-figure">

![GPUtw MCP Manager, Keys tab](/screenshots/en/manager-keys.png)

<figcaption>GPUtw MCP Manager, Keys tab</figcaption>
</figure>

The manager walks you through the first steps:

1. **Add a key**: click **Add key…** and paste a key you created on GPUtw.
2. **Connect to an AI tool**: click **Connect to AI tool…** and run the registration command in PowerShell.
3. **Try it**: reopen the AI tool and ask it to list your GPUtw instances.

Public catalog queries work without a key. Account tools need one: see [API keys](./api-keys).

## Next steps {#next-steps}

- [API keys](./api-keys): named keys, the default key and which key a connection uses.
- [GPUtw Skill](./skill): teach your AI assistant how to use GPUtw.
- [Browser AI](./web-access): a URL for claude.ai, ChatGPT and others.
- [Notification area](./notification-area): what the icon and its menu show.
