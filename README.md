# Ponteiro

[Português](README.pt-BR.md) · [Releases](https://github.com/akilinos/ponteiro/releases) · [Contribute](CONTRIBUTING.md) · [MIT](LICENSE)

Give a mouse button a different job in each Linux app. For example, keep Back in your browser and use the same side button for Undo in an editor. Ponteiro pairs a Rust desktop editor with a local input service. The interface is in Brazilian Portuguese.

![Mapping a mouse button in Ponteiro](docs/mapeamento.png)

[Profiles](docs/perfis.png) · [Macro editor](docs/macros.png)

## Try the preview

Use a Linux desktop with a recent stable Rust toolchain, a C linker and pkg-config. On Debian or Ubuntu install build-essential, pkg-config, libwayland-dev and libxkbcommon-dev. For a prebuilt archive, extract it and run the last two commands from its directory.

```sh
git clone https://github.com/akilinos/ponteiro.git
cd ponteiro
./install.sh
~/.local/bin/ponteiro
```

1. Open **Perfis** and choose a profile. In **Mapeamento**, choose a side button and record a shortcut. Keep your primary click unchanged. **Macros** lets you combine actions and delays.
2. Check device access below. Keep a terminal available and run `~/.local/bin/ponteirod` in the foreground. It grabs the first detected mouse. Try your shortcut in a disposable document. Press Ctrl+C in the terminal to release the device.
3. Alternatively, use **Ajustes → Iniciar serviço** and **Parar serviço**. Run only one service instance. Stop it before uninstalling with `./install.sh --uninstall`. Settings are preserved.

## Access and limitations

The editor can be explored without starting the service. Remapping requires access to the mouse event device under `/dev/input` and to `/dev/uinput`. Use device-specific permissions from your distribution. Broad input access can expose keystrokes. Never run the editor or service as root. Installation changes no device permissions.

Treat profiles like scripts. Actions can execute shell commands as your user. Keep `~/.config/ponteiro/config.json` private (or the equivalent under XDG_CONFIG_HOME).

Automatic profile switching uses xprop on X11. On Wayland use manual selection when the compositor restricts focus detection. This preview has automated tests but hardware and desktop compatibility still need field testing. Screenshots show example settings.
