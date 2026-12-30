# Floor daemon
**Floord** is a lightweight background daemon written in Rust that automatically manages and organizes incoming files.

## File Organization

**Floord** automatically organizes incoming files based on their file extensions, sorting them into the appropriate system directories according to their file type.

It uses the operating system's standard directories whenever available:

- **Documents**: .pdf, .docx, .txt, .odt, etc.
- **Music**: .mp3, .wav, .flac, .ogg, etc.
- **Videos**: .mp4, .mkv, .avi, .mov, etc.
- **Pictures**: .jpg, .jpeg, .png, .gif, .webp, etc.

**Unknown files**: If a file has an unsupported or unrecognized extension, Floord automatically creates an Unknown folder inside the designated organization directory (if it doesn't already exist) and moves the file there.

## File Cleanup

**Floord** can help keep your default folders clean by identifying files that haven't been accessed or modified for a specified period of time.

You can configure which directories Floord should scan, as well as specify paths to exclude from the cleaning process.

Depending on your configuration, Floord can group outdated files for easier management or automatically delete them.

## How do I use *floord*?

**Floord** can be used in two ways: as a standalone command-line application or as a background daemon (or scheduled task)
You can install this binary by the releases page or intalling it with ```cargo```:  
```bash
cargo install --git https://github.com/polete-bermejo/floord.git
```

> [!NOTE]
> Run the following command to see all available options:
> ```bash
> floord --help
> ```

You can also fetch a config file in *TOML* format using the parameters specified in the help output.  
Use the [config template](config_template.toml) as reference.

### Ignoring organizer entries

To leave entries in the organizer's inbox, add an ignore table to your TOML config after the `[organizer]` settings:

```toml
[organizer.ignore]
extension = ["tmp", "part"]
directories = true
```

`extension` lists final extensions without a leading dot; ASCII letter case is ignored. The example skips entries ending in `.tmp` or `.part`. `directories = true` skips directories directly in the inbox. Both options are optional: by default no extensions are ignored and directories are not skipped.

These settings apply to the organizer, not the cleanup service.


# Installation

> [!WARNING]
> Organized files are stored in the user's default system folders!
> This means that files are saved according to the locations configured by the operating system, not necessarily to hardcoded paths.
> 
> For example, on Linux, the default Documents folder might be /home/user/Documents. On Windows, it could be redirected to OneDrive/Documents or another custom location.
> 
> The same applies to other system folders, such as Pictures, Music, Videos, Desktop and Downloads.
> 
> Make sure to check your system's default folder locations before installing Floord.
> 
> On Windows, these locations are managed through the Windows Known Folders system (e.g. FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Music, etc.).

> [!NOTE]
> By default, *floord* does **not** delete any files.  
> However, you can enable file deletion by manually editing the configuration file specified at the end of the installation script.

### Linux
Execute:
```bash
curl -fsSL https://raw.githubusercontent.com/polete-bermejo/floord/main/installers/install.sh | sh
```

### Windows
Execute:
```powershell
irm https://raw.githubusercontent.com/polete-bermejo/floord/main/installers/install.ps1 | iex
```

# Uninstall
This stops and removes the startup task or daemon, the Floord process, the binary and the configuration folder.

## Linux
Execute:
```bash
curl -fsSL https://raw.githubusercontent.com/polete-bermejo/floord/main/uninstallers/uninstall.sh | sh
```

## Windows
Execute:
```powershell
irm https://raw.githubusercontent.com/polete-bermejo/floord/main/uninstallers/uninstall.ps1 | iex
```

## Service Guide
To see the available commands and options, run:
```bash
floord --help
```
