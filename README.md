# SemiDLP

Open-source endpoint Data Loss Prevention. Windows first, Linux later.

> **Status: design stage.** Nothing here blocks data yet. Do not use it to protect real data.

SemiDLP labels sensitive data, follows the label as files are copied, renamed or compressed, and blocks exits that have not been approved. Ordinary data should pass without the user noticing. Agents are managed from a self-hosted server and keep enforcing when offline.

| Mode | Needs | What it can do |
|---|---|---|
| **Lite** | No driver | Locks exits with built-in Windows controls; inspects content in Firefox, print and export. Uploads through Chrome and Edge are not inspected |
| **Full** | SemiDLP kernel driver | Also tracks labels per process and file, and blocks before data leaves |

New Windows kernel drivers need Microsoft's WHCP signature. Until SemiDLP has one, Full mode is for test machines, or for organisations that sign the driver themselves on Windows 11 24H2 or later.

No DLP can stop someone photographing a screen. Known gaps are listed next to each channel.

## Documentation (Vietnamese)

- [Kiến trúc](docs/ARCHITECTURE.md)
- [Ma trận kênh rò rỉ](docs/CHANNELS.md)
- [Định dạng rule](docs/POLICY.md)
- [Threat model](docs/THREAT-MODEL.md)
- [Quyền riêng tư](docs/PRIVACY.md)
- [Lộ trình](docs/ROADMAP.md)

## Development

```
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all --check
```

Never load the driver on a machine you care about. Use a virtual machine with a snapshot.

## License

[Apache-2.0](LICENSE)
