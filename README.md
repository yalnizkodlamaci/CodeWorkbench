# Code Workbench

[Türkçe](README.tr.md)

A Windows desktop app that looks for memory, async, algorithm and storage problems in your code, watches the RAM and CPU of a running program, and load tests your API.

[**Download for Windows**](https://github.com/yalnizkodlamaci/CodeWorkbench/releases/latest/download/CodeWorkbench-Setup.exe) · [Website](https://yalnizkodlamaci.com/code-workbench.html)

![Memory scan of a sample C# project](docs/ekran.webp)

> **The interface is in Turkish.** So are the rule texts and most names in the code. The reports it writes for AI agents and its MCP tools are in English.

The installer is not code signed, so Windows SmartScreen may warn you the first time.

**Want to help?** [Here is where to start](#help-build-it).

## What it does

- **66 rules** for C#/.NET, JavaScript, TypeScript, Node, Rust and Python: `async void`, `.Result` deadlocks, `new HttpClient()` per call, queries inside loops, unbounded caches, nested loops, JSON files that can be left half written, missing timeouts and more.
- **Two levels of confidence.** *Kesin* (certain) is a plain mistake. *Radar* depends on what the code is for, so it asks you to look. The app recognises the role of a file, and skips vendor, minified and generated files.
- **Each finding explains itself:** the line, what happens underneath in CPU, RAM or the operating system, a bad and a good version of the code, and when the rule does not apply.
- **Live RAM and CPU** of a running Windows process: private memory, handles and threads over time, with a hint whether it is a leak or a normal garbage collection pattern.
- **API load test** with several weighted endpoints: requests per second, p50, p95, p99, 429 and 5xx answers, the server's memory, and a before and after comparison.
- **Code DNA** reads up to four of your own projects and writes a short `STYLE-DNA.md` or `AGENTS.md`, so an AI agent follows your style without copying your old mistakes.
- **Decisions are remembered.** Mark a finding as intentional with a reason and it is saved to `.codeworkbench.json` in your project.

## With AI agents

`code-workbench.exe mcp` starts a local MCP server over stdio. Claude Code, Cursor and similar tools can use it.

```json
{
  "mcpServers": {
    "code-workbench": {
      "command": "C:\\Users\\<you>\\AppData\\Local\\Code Workbench\\code-workbench.exe",
      "args": ["mcp"]
    }
  }
}
```

| Tool | What it returns |
|---|---|
| `codeworkbench_scan_dossier` | Findings with the questions that would prove each one wrong |
| `codeworkbench_xray` | One page about the project: size, languages, file roles, hotspots, disk, network and database borders |
| `codeworkbench_inspect_code` | The lines around a finding |
| `codeworkbench_record_decision` | Saves a reasoned decision to `.codeworkbench.json` |
| `codeworkbench_extract_style_dna` | The style summary of your reference projects |

## Command line

```
code-workbench.exe tara C:\project --en-az orta --ai-dossier dossier.md --json report.json --sarif report.sarif
```

`--en-az` is the lowest level that counts: `kritik` (critical), `yuksek` (high), `orta` (medium), `dusuk` (low). `--hazir` checks only files staged with `git add`. Exit codes: 0 clean, 1 findings, 2 could not run.

## Build it yourself

You need Windows 10 or 11, a current stable [Rust](https://rustup.rs) with the MSVC build tools, and the WebView2 runtime, which Windows 11 already has. Node is only needed for the helper scripts.

```
git clone https://github.com/yalnizkodlamaci/CodeWorkbench
cd CodeWorkbench
cargo test
cargo build --release
```

The program is then at `target\release\code-workbench.exe`.

`cekirdek/` is the Rust core, `arayuz/` the window and shared components in plain JavaScript, and every folder under `moduller/` is one screen with its rules.

## Help build it

One person brought it this far, and there is plenty left to do. You don't have to write code: install it, try it, and [open an issue](https://github.com/yalnizkodlamaci/CodeWorkbench/issues) when something breaks or a finding is wrong.

Good places to start:

- **Add a rule.** Define it with `kural!` in the `arka.rs` of its module and describe it in `cekirdek/bilgi_bankasi.rs`. The tests fail if the description is missing.
- **Report a false alarm.** Send the rule name and the line that triggered it.
- **Translate the interface to English.** The texts are in `moduller/*/modul.js` and `arayuz/`. Every rule already has an English title in `cekirdek/bilgi_bankasi.rs`.

Fork the repository, make your change, check that `cargo test` passes and send a pull request. For something big, open an issue first so nobody does the same work twice.

## Privacy

Your code stays on your computer. No usage data or error reports are sent; the log is a local file, `%APPDATA%\CodeWorkbench\gunluk.txt`. The app goes online in two cases: it reads the latest release from this repository when it starts, and it calls the addresses you enter for a load test or uptime check. It asks before the first request to an address that is not your own computer.

## Limits

- The rules read text, they do not run your code. Radar findings can be wrong, that is why they are kept apart.
- Live measurement works for processes on the same Windows computer.

## License

[GPL-3.0-or-later](LICENSE), © 2026 Metehan Öztürk
